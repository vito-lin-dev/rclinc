//! The clipboard of the phone. No app may notice what is copied in others (D87), so this only
//! writes what comes from other devices, and that not always at once:
//!
//! - In front, everything is written, like on a computer.
//! - In the background, only a phone that stays connected (D88) writes. Some phones may ignore
//!   that without saying so. This notices it the next time the app is in front, and then shows a
//!   notification with a button instead.
//! - Otherwise, the last text waits until the app is in front.

use std::{
    fs, mem,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
};

use rclinc_clipboard::{
    BackendStatus, ClipboardBackend, ClipboardChange, CopiedImage, Done, Health, OnChange,
    WriteError,
};
use rclinc_core::{ClipText, Image, ImageData, Sensitivity};
use rclinc_node::DataSaver;
use rclinc_ui_model::{Clip, arrival};
use serde::{Deserialize, Serialize};

use crate::{System, system::Glance, words::Words};

/// Somebody who has just copied something and then opens the app wants to send it. What arrives in
/// these first moments does not take its place.
const ARRIVING: u64 = 15_000;

/// How old that may be. All times here are in milliseconds.
const JUST_COPIED: u64 = 120_000;

/// What is known about writing while the app is not in front.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Behind {
    /// Nothing yet.
    #[default]
    Unknown,
    /// It was there when the app came back to the front.
    Works,
    /// Something older was there instead.
    Ignored,
}

/// What a phone has learned about that. Another version of Android may behave in another way.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct Lesson {
    android: String,
    behind: Behind,
}

/// Something from another device.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Copy {
    Text(ClipText),
    Image(Image),
}

/// The board between the node, the page and the system.
pub(crate) struct Board {
    system: Arc<dyn System>,
    words: Words,
    /// Where the lesson is kept.
    file: PathBuf,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    /// Whether the phone stays connected while the app is not in front.
    keeps: bool,
    /// Why the last write has failed.
    problem: Option<String>,
    /// What could not be written yet.
    waiting: Option<Waiting>,
    /// That was written because the app came to the front, and the user has been told to press a
    /// button for it.
    handed_over: bool,
    /// What was written while the app was not in front, until somebody has looked.
    unproven: Option<Written>,
    /// When the app has come to the front, as long as it is there.
    since: Option<u64>,
    /// When something was copied that has been sent since.
    sent: Option<u64>,
    lesson: Lesson,
    /// Tells the node what was copied here. There is a new one whenever it starts.
    node: Option<Node>,
    /// Whether the traffic may cost money now.
    is_metered: bool,
    /// Whether the user wants images nevertheless.
    pays: bool,
    /// Makes the marks different from each other.
    count: u64,
}

struct Node {
    report: OnChange,
    saver: DataSaver,
}

struct Waiting {
    copy: Copy,
    at: u64,
    /// Whether the user has been told about it.
    told: bool,
}

struct Written {
    mark: String,
    copy: Copy,
    at: u64,
}

impl State {
    /// Tells the node whether images have to wait for the user.
    fn limit(&self) {
        if let Some(node) = &self.node {
            node.saver.set(self.saves_data());
        }
    }

    fn saves_data(&self) -> bool {
        self.is_metered && !self.pays
    }
}

impl Board {
    pub(crate) fn new(system: Arc<dyn System>, words: Words, file: PathBuf) -> Self {
        // Without it, or if it is damaged, this learns it again.
        let text = fs::read_to_string(&file).unwrap_or_default();
        let lesson: Lesson = serde_json::from_str(&text).unwrap_or_default();
        let lesson = match lesson.android == system.facts().build {
            true => lesson,
            false => Lesson::default(),
        };
        let state = State {
            lesson,
            ..State::default()
        };
        Self {
            system,
            words,
            file,
            state: Mutex::new(state),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What it looks at, for the tests on a phone.
    #[cfg(debug_assertions)]
    pub(crate) fn system(&self) -> Arc<dyn System> {
        self.system.clone()
    }

    /// Whether the phone is to stay connected.
    pub(crate) fn set_keeps(&self, keeps: bool) {
        self.state().keeps = keeps;
    }

    /// The node has started.
    pub(crate) fn set_node(&self, report: OnChange, saver: DataSaver) {
        let mut state = self.state();
        state.node = Some(Node { report, saver });
        state.limit();
    }

    /// Whether the traffic may cost money now.
    pub(crate) fn set_metered(&self, is_metered: bool) {
        let mut state = self.state();
        state.is_metered = is_metered;
        state.limit();
    }

    /// Whether the user wants images at once even then.
    pub(crate) fn set_pays(&self, pays: bool) {
        let mut state = self.state();
        state.pays = pays;
        state.limit();
    }

    /// Whether images wait until the user asks for them.
    pub(crate) fn saves_data(&self) -> bool {
        self.state().saves_data()
    }

    /// Passes on an image that the user wants to send. One that has come from another device is
    /// known there and does not become a new item (S28). Returns whether it is a valid one.
    pub(crate) fn send_image(&self, png: Vec<u8>) -> bool {
        let Some(image) = CopiedImage::from_png(ImageData::new(png)) else {
            return false;
        };
        let state = self.state();
        if let Some(node) = &state.node {
            (node.report)(ClipboardChange {
                text: ClipText::new(String::new()),
                image: Some(image),
                sensitivity: Sensitivity::NotSensitive,
            });
        }
        state.node.is_some()
    }

    /// What is known about writing while the app is not in front.
    pub(crate) fn behind(&self) -> Behind {
        self.state().lesson.behind
    }

    /// Something has come from another device.
    fn arrived(&self, copy: &Copy) -> Result<(), String> {
        let glance = self.system.glance();
        let mut state = self.state();
        if glance.is_visible {
            if state
                .since
                .is_some_and(|since| is_in_the_way(&glance, since))
            {
                tracing::info!("what was just copied on this phone stays in the clipboard");
                return Ok(());
            }
            return self.write(&mut state, copy, &glance);
        }
        if state.keeps && state.lesson.behind != Behind::Ignored {
            self.write(&mut state, copy, &glance)?;
            return Ok(());
        }
        let told = state.keeps;
        state.handed_over = false;
        state.waiting = Some(Waiting {
            copy: copy.clone(),
            at: glance.now,
            told,
        });
        drop(state);
        if told {
            self.system.offer(&arrival(self.words.language()))?;
        }
        Ok(())
    }

    fn write(&self, state: &mut State, copy: &Copy, glance: &Glance) -> Result<(), String> {
        state.count += 1;
        let mark = format!("{}-{}", glance.now, state.count);
        self.forget(state);
        let result = match copy {
            Copy::Text(text) => self.system.write_text(text.as_str(), &mark),
            Copy::Image(image) => self.system.write_image(image.data().as_bytes(), &mark),
        };
        state.problem = result.clone().err();
        state.unproven = (result.is_ok() && !glance.is_visible).then(|| Written {
            mark,
            copy: copy.clone(),
            at: glance.now,
        });
        result
    }

    /// Nothing waits any more.
    fn forget(&self, state: &mut State) {
        if state.waiting.take().is_some_and(|waiting| waiting.told) {
            self.system.withdraw();
        }
    }

    /// The user has pressed the button for what could not be written. The app is in front for
    /// this moment. Returns whether there was something.
    pub(crate) fn write_waiting(&self) -> Result<bool, String> {
        let glance = self.system.glance();
        let mut state = self.state();
        let Some(waiting) = state.waiting.take() else {
            return Ok(mem::take(&mut state.handed_over));
        };
        self.system.withdraw();
        self.write(&mut state, &waiting.copy, &glance)
            .map(|()| true)
    }

    /// Something about the phone or its clipboard may be different. Returns what the page can
    /// offer to send.
    pub(crate) fn look(&self) -> Option<Clip> {
        let glance = self.system.glance();
        let mut state = self.state();
        match (glance.is_visible, state.since) {
            (true, None) => state.since = Some(glance.now),
            (false, Some(_)) => state.since = None,
            _ => {}
        }
        // Only an app that the user is typing into may look at the clipboard.
        if !glance.is_focused {
            return None;
        }
        let missed = self.learn(&mut state, &glance);
        // Whatever was copied on this phone after that is newer.
        let waiting = state.waiting.take();
        let told = waiting.as_ref().is_some_and(|it| it.told);
        if told {
            self.system.withdraw();
        }
        let waiting = waiting.map(|it| (it.copy, it.at));
        if let Some((copy, at)) = waiting.or(missed)
            && (glance.mark.is_some() || glance.copied.is_none_or(|copied| copied < at))
        {
            match self.write(&mut state, &copy, &glance) {
                Ok(()) => state.handed_over = told,
                Err(problem) => tracing::warn!("cannot write to the clipboard: {problem}"),
            }
            return None;
        }
        if glance.mark.is_some() || glance.copied.is_none() || glance.copied == state.sent {
            return None;
        }
        glance.clip
    }

    /// Finds out whether the last text that was written in the background has got there. Returns
    /// it if not.
    fn learn(&self, state: &mut State, glance: &Glance) -> Option<(Copy, u64)> {
        let written = state.unproven.take()?;
        let behind = if glance.mark.as_ref() == Some(&written.mark) {
            Behind::Works
        } else if glance.copied.is_some_and(|copied| copied < written.at) {
            Behind::Ignored
        } else {
            // The user has copied something else since, or the system has cleared it.
            return None;
        };
        tracing::info!(?behind, "writing to the clipboard from the background");
        let before = mem::replace(
            &mut state.lesson,
            Lesson {
                android: self.system.facts().build,
                behind,
            },
        );
        if before.behind != behind {
            let text = serde_json::to_string(&state.lesson).unwrap_or_default();
            if let Err(error) = fs::write(&self.file, text) {
                tracing::warn!("cannot remember that: {error}");
            }
        }
        (behind == Behind::Ignored).then_some((written.copy, written.at))
    }

    /// What is in the clipboard has been sent.
    pub(crate) fn sent(&self, copied: Option<u64>) {
        self.state().sent = copied;
    }
}

/// Whether the user has just copied something on this phone and opened the app for that.
fn is_in_the_way(glance: &Glance, since: u64) -> bool {
    let Some(copied) = glance.copied.filter(|_| glance.mark.is_none()) else {
        return false;
    };
    copied <= since
        && glance.now.saturating_sub(since) < ARRIVING
        && since.saturating_sub(copied) < JUST_COPIED
}

/// What the node writes to.
pub(crate) struct PhoneClipboard(pub(crate) Arc<Board>);

impl ClipboardBackend for PhoneClipboard {
    fn write(&self, text: &ClipText) -> Result<(), WriteError> {
        let copy = Copy::Text(text.clone());
        self.0.arrived(&copy).map_err(WriteError)
    }

    fn handles_images(&self) -> bool {
        true
    }

    fn write_image_then(&self, image: &Image, written: Done) -> Result<(), WriteError> {
        let copy = Copy::Image(image.clone());
        self.0.arrived(&copy).map_err(WriteError)?;
        // Nobody reports a copy but the user, and that is always later.
        written();
        Ok(())
    }

    fn settle(&self, done: Done) {
        // Nothing is ever under way.
        done();
    }

    fn status(&self) -> BackendStatus {
        let problem = self.0.state().problem.clone();
        BackendStatus {
            name: "android",
            health: problem.map_or(Health::Good, Health::Degraded),
            extension: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use rclinc_ui_model::{Language, Notice, Permit};
    use zeroize::Zeroizing;

    use super::*;
    use crate::{Facts, Unreadable};

    /// A phone whose clipboard may ignore writes from the background.
    #[derive(Default)]
    struct Fake {
        glance: Mutex<Glance>,
        text: Mutex<String>,
        offers: Mutex<Vec<Notice>>,
        ignores: std::sync::atomic::AtomicBool,
        withdrawn: AtomicU64,
    }

    impl Fake {
        fn change(&self, change: impl FnOnce(&mut Glance)) {
            change(&mut self.glance.lock().unwrap());
        }

        /// The user switches to another app, or back.
        fn show(&self, is_there: bool) {
            self.change(|it| (it.is_visible, it.is_focused) = (is_there, is_there));
        }

        fn wait(&self, time: u64) {
            self.change(|it| it.now += time);
        }

        /// The user copies something in another app.
        fn copy(&self) {
            *self.text.lock().unwrap() = "theirs".to_owned();
            self.change(|it| {
                (it.mark, it.copied, it.clip) = (None, Some(it.now), Some(Clip::Sendable));
            });
        }

        fn text(&self) -> String {
            self.text.lock().unwrap().clone()
        }
    }

    impl System for Fake {
        fn glance(&self) -> Glance {
            self.glance.lock().unwrap().clone()
        }

        fn write_text(&self, text: &str, mark: &str) -> Result<(), String> {
            let is_visible = self.glance.lock().unwrap().is_visible;
            if is_visible || !self.ignores.load(Ordering::Relaxed) {
                *self.text.lock().unwrap() = text.to_owned();
                self.change(|it| {
                    (it.mark, it.copied) = (Some(mark.to_owned()), Some(it.now));
                });
            }
            Ok(())
        }

        fn write_image(&self, png: &[u8], mark: &str) -> Result<(), String> {
            self.write_text(&format!("{} bytes", png.len()), mark)
        }

        fn open_sender(&self) -> Result<(), String> {
            Ok(())
        }

        fn offer(&self, notice: &Notice) -> Result<(), String> {
            self.offers.lock().unwrap().push(notice.clone());
            Ok(())
        }

        fn withdraw(&self) {
            self.withdrawn.fetch_add(1, Ordering::Relaxed);
        }

        fn facts(&self) -> Facts {
            Facts {
                build: "a phone".to_owned(),
                ..Facts::default()
            }
        }

        fn keep(&self, _: Option<&Notice>) -> Result<(), String> {
            Ok(())
        }
        fn read_clipboard(&self) -> Result<crate::send::Parcel, String> {
            Err("not here".to_owned())
        }
        fn notify(&self, _: &str, _: &str) -> Result<(), String> {
            Ok(())
        }
        fn open_downloads(&self) -> Result<(), String> {
            Ok(())
        }
        fn log(&self, _: &str) {}
        fn seal(&self, _: &[u8]) -> Result<Vec<u8>, String> {
            Err("not here".to_owned())
        }
        fn unseal(&self, _: &[u8]) -> Result<Zeroizing<Vec<u8>>, Unreadable> {
            Err(Unreadable::Failed("not here".to_owned()))
        }
        fn ask(&self, _: Permit) -> Result<(), String> {
            Ok(())
        }
        fn scan(&self, _: &str, _: &str) -> Result<(), String> {
            Ok(())
        }
        fn open_settings(&self) -> Result<(), String> {
            Ok(())
        }
    }

    struct Setting {
        phone: Arc<Fake>,
        board: Board,
        directory: tempfile::TempDir,
    }

    fn setting(keeps: bool) -> Setting {
        let directory = tempfile::tempdir().unwrap();
        let phone = Arc::<Fake>::default();
        phone.wait(1_000_000);
        let board = board(&phone, &directory);
        board.set_keeps(keeps);
        Setting {
            phone,
            board,
            directory,
        }
    }

    fn board(phone: &Arc<Fake>, directory: &tempfile::TempDir) -> Board {
        let words = Words::new(directory.path().to_owned(), Language::English);
        Board::new(phone.clone(), words, directory.path().join("lesson"))
    }

    fn arrive(setting: &Setting, text: &str) {
        setting.phone.wait(1_000);
        setting
            .board
            .arrived(&Copy::Text(ClipText::new(text.to_owned())))
            .unwrap();
        setting.phone.wait(1_000);
    }

    fn open(setting: &Setting) -> Option<Clip> {
        setting.phone.wait(1_000);
        setting.phone.show(true);
        setting.board.look()
    }

    #[test]
    fn in_front_everything_is_written_at_once() {
        let it = setting(false);
        open(&it);
        arrive(&it, "first");
        assert_eq!(it.phone.text(), "first");
        // It is ours, so there is nothing to send.
        assert_eq!(it.board.look(), None);
    }

    #[test]
    fn without_staying_connected_the_last_text_waits() {
        let it = setting(false);
        arrive(&it, "first");
        arrive(&it, "second");
        assert_eq!(it.phone.text(), "");
        assert!(it.phone.offers.lock().unwrap().is_empty());
        open(&it);
        assert_eq!(it.phone.text(), "second");
    }

    #[test]
    fn what_was_copied_on_the_phone_since_is_newer() {
        let it = setting(false);
        arrive(&it, "first");
        it.phone.copy();
        assert_eq!(open(&it), Some(Clip::Sendable));
        assert_eq!(it.phone.text(), "theirs");
        it.board.sent(it.phone.glance().copied);
        assert_eq!(it.board.look(), None, "sent already");
    }

    #[test]
    fn whoever_opens_the_app_to_send_something_can_do_that() {
        let it = setting(false);
        it.phone.copy();
        assert_eq!(open(&it), Some(Clip::Sendable));
        // The connection is there now, and brings what was copied elsewhere meanwhile.
        arrive(&it, "old");
        assert_eq!(it.phone.text(), "theirs");
        // Later, it is as on a computer.
        it.phone.wait(ARRIVING);
        arrive(&it, "new");
        assert_eq!(it.phone.text(), "new");
    }

    #[test]
    fn something_from_long_ago_is_not_in_the_way() {
        let it = setting(false);
        it.phone.copy();
        it.phone.wait(JUST_COPIED);
        open(&it);
        arrive(&it, "first");
        assert_eq!(it.phone.text(), "first");
    }

    #[test]
    fn a_phone_that_stays_connected_writes_from_the_background() {
        let it = setting(true);
        arrive(&it, "first");
        assert_eq!(it.phone.text(), "first");
        assert_eq!(it.board.behind(), Behind::Unknown);
        open(&it);
        assert_eq!(it.board.behind(), Behind::Works);
        assert!(it.phone.offers.lock().unwrap().is_empty());
    }

    /// Pressing the notification brings the app to the front for a moment, and then another look
    /// can be faster than the button.
    #[test]
    fn whoever_presses_the_notification_hears_that_it_is_there() {
        let it = setting(true);
        it.phone.copy();
        it.phone.ignores.store(true, Ordering::Relaxed);
        arrive(&it, "first");
        open(&it);
        it.phone.show(false);
        it.board.look();
        arrive(&it, "second");
        open(&it);
        assert_eq!(it.phone.text(), "second");
        assert_eq!(it.board.write_waiting(), Ok(true));
        assert_eq!(it.board.write_waiting(), Ok(false));
    }

    #[test]
    fn a_phone_that_ignores_that_gets_a_notification_from_then_on() {
        let it = setting(true);
        it.phone.copy();
        it.phone.ignores.store(true, Ordering::Relaxed);
        arrive(&it, "first");
        assert_eq!(it.phone.text(), "theirs");
        // The first time, nobody can know. Opening the app helps.
        open(&it);
        assert_eq!(it.phone.text(), "first");
        assert_eq!(it.board.behind(), Behind::Ignored);

        it.phone.show(false);
        it.board.look();
        arrive(&it, "second");
        let offers = it.phone.offers.lock().unwrap().clone();
        assert_eq!(offers, [arrival(Language::English)]);
        assert_eq!(it.phone.text(), "first");
        it.phone.show(true);
        assert_eq!(it.board.write_waiting(), Ok(true));
        assert_eq!(it.phone.text(), "second");
        assert_eq!(it.phone.withdrawn.load(Ordering::Relaxed), 1);
        assert_eq!(it.board.write_waiting(), Ok(false));

        // The next start of the app knows it, and nothing that was copied is in the file (S1).
        let again = board(&it.phone, &it.directory);
        assert_eq!(again.behind(), Behind::Ignored);
        let file = fs::read_to_string(it.directory.path().join("lesson")).unwrap();
        assert_eq!(file, r#"{"android":"a phone","behind":"ignored"}"#);
    }

    #[test]
    fn copying_something_else_proves_nothing() {
        let it = setting(true);
        it.phone.ignores.store(true, Ordering::Relaxed);
        arrive(&it, "first");
        it.phone.copy();
        assert_eq!(open(&it), Some(Clip::Sendable));
        assert_eq!(it.board.behind(), Behind::Unknown);
        assert_eq!(it.phone.text(), "theirs");
    }
}
