//! Shows made-up screens in the real window and checks what the page says is on them.

use std::{
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use rclinc_core::DeviceName;
use rclinc_ui_model::{Action, Block, Button, Details, Language, Line, Platform, View, samples};
use serde_json::Value;

use crate::screen::{Report, Screen};

/// The window has to show everything within this time. Usually that is a second or two, but
/// machines of the CI with Windows have needed 17.
pub const PATIENCE: Duration = Duration::from_secs(60);

/// Appears in all made-up clipboard text, so that a test can look for it on the disk.
pub const MARKER: &str = "RCLINC_TEST_MARKER_";

/// Text that would do something if the page took it for HTML. The first one is short enough
/// for the name of a device.
const HOSTILE: [&str; 5] = [
    "<img src=x onerror=RCLINC_SCRIPT_RAN=1>",
    "<script>window.RCLINC_SCRIPT_RAN = 1</script>",
    "<img src=x onerror=\"window.RCLINC_SCRIPT_RAN = 1\">",
    "<b onclick='window.RCLINC_SCRIPT_RAN = 1'>bold</b> &amp; &lt;i&gt;",
    "javascript:window.RCLINC_SCRIPT_RAN=1//\"'`${1}",
];

/// All elements the page needs.
const ELEMENTS: [&str; 18] = [
    "button", "canvas", "details", "div", "fieldset", "h1", "h2", "input", "label", "legend", "li",
    "nav", "p", "section", "span", "summary", "textarea", "ul",
];

/// The screens that are still to be shown.
#[derive(Clone)]
pub struct SelfTest(Arc<Mutex<Progress>>);

struct Progress {
    left: std::vec::IntoIter<(String, View)>,
    name: String,
    current: View,
    count: usize,
}

impl SelfTest {
    /// Shows the first screen of all there are on these kinds of systems.
    pub fn start(platforms: &[Platform], screen: &Screen) -> anyhow::Result<Self> {
        Ok(Self::of(views(platforms)?, screen))
    }

    /// The same with other views than all.
    pub fn of(views: Vec<(String, View)>, screen: &Screen) -> Self {
        let mut left = views.into_iter();
        let (name, current) = left.next().unwrap_or_default();
        screen.show(current.clone(), true);
        Self(Arc::new(Mutex::new(Progress {
            left,
            name,
            current,
            count: 1,
        })))
    }

    /// Which screen the page has not answered for yet.
    pub fn present(&self) -> String {
        let progress = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        format!("{}, number {}", progress.name, progress.count)
    }

    /// Compares the present screen with what the page says and shows the next one. Returns
    /// how many there were after the last one.
    pub fn check(&self, report: &Report, screen: &Screen) -> Option<Result<usize, String>> {
        let mut progress = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if report.revision != screen.revision() {
            return None;
        }
        if let Err(problem) = compare(&progress.current, report) {
            return Some(Err(format!("{}: {problem}", progress.name)));
        }
        let Some((name, next)) = progress.left.next() else {
            return Some(Ok(progress.count));
        };
        (progress.name, progress.current) = (name, next.clone());
        progress.count += 1;
        screen.show(next, true);
        None
    }
}

/// Fails if the page does not show exactly this view.
pub fn compare(view: &View, report: &Report) -> Result<(), String> {
    if report.marked {
        return Err("a script in a text has run".to_owned());
    }
    if !report.problems.is_empty() {
        return Err(format!("the page has problems: {:?}", report.problems));
    }
    if !report.cut.is_empty() {
        return Err(format!("the window is too narrow for {:?}", report.cut));
    }
    let mut names = report.names.iter();
    if let Some(name) = names.find(|name| !ELEMENTS.contains(&name.as_str())) {
        return Err(format!("there is an unexpected element <{name}>"));
    }
    if report.language != view.language {
        return Err(format!("the language is {:?}", report.language));
    }
    let expected = Expected::of(view);
    same("text", &expected.texts, &report.texts)?;
    same("actions", &expected.actions, &report.actions)
}

fn same<T: PartialEq + std::fmt::Debug>(
    what: &str,
    expected: &[T],
    shown: &[T],
) -> Result<(), String> {
    let longest = expected.len().max(shown.len());
    let different = (0..longest).find(|index| expected.get(*index) != shown.get(*index));
    different.map_or(Ok(()), |index| {
        let (expected, shown) = (expected.get(index), shown.get(index));
        Err(format!(
            "{what} {index} should be {expected:?}, but is {shown:?}"
        ))
    })
}

/// What should be on the page, from top to bottom.
#[derive(Default)]
struct Expected {
    texts: Vec<String>,
    actions: Vec<Value>,
}

impl Expected {
    fn of(view: &View) -> Self {
        let mut expected = Self::default();
        expected.buttons(&view.tabs);
        view.blocks.iter().for_each(|block| expected.block(block));
        expected
    }

    fn text(&mut self, line: &Line) {
        // Empty text cannot be told from none.
        if !line.as_str().is_empty() {
            self.texts.push(line.as_str().to_owned());
        }
    }

    fn state(&mut self, state: &str) {
        self.texts.push(format!("({state})"));
    }

    fn action(&mut self, action: &Action) {
        let action = serde_json::to_value(action);
        self.actions.push(action.unwrap_or_default());
    }

    fn button(&mut self, button: &Button) {
        button.name.iter().for_each(|name| self.text(name));
        if button.selected {
            self.state("selected");
        }
        self.action(&button.action);
        self.text(&button.label);
    }

    fn buttons(&mut self, buttons: &[Button]) {
        buttons.iter().for_each(|button| self.button(button));
    }

    fn details(&mut self, details: &Details) {
        self.text(&details.label);
        details.lines.iter().for_each(|line| self.text(line));
    }

    fn block(&mut self, block: &Block) {
        match block {
            Block::Title { text }
            | Block::Heading { text }
            | Block::Text { text }
            | Block::Hint { text }
            | Block::Message { text }
            | Block::Working { text } => self.text(text),
            Block::State { text, hint, .. } => {
                self.text(text);
                hint.iter().for_each(|hint| self.text(hint));
            }
            Block::Notice {
                title,
                lines,
                buttons,
            } => {
                self.text(title);
                lines.iter().for_each(|line| self.text(line));
                self.buttons(buttons);
            }
            Block::Problem {
                what,
                why,
                fix,
                buttons,
                details,
            } => {
                [what, why, fix].iter().for_each(|text| self.text(text));
                self.buttons(buttons);
                details.iter().for_each(|details| self.details(details));
            }
            Block::Buttons { buttons } => self.buttons(buttons),
            Block::Field {
                label,
                value,
                submit,
                change,
                ..
            } => {
                self.text(label);
                self.text(value);
                submit.iter().for_each(|action| self.action(action));
                change.iter().for_each(|action| self.action(action));
            }
            Block::Switch {
                label,
                hint,
                on,
                fixed,
                action,
            } => {
                self.state(if *on { "on" } else { "off" });
                if *fixed {
                    self.state("fixed");
                }
                self.action(action);
                self.text(label);
                hint.iter().for_each(|hint| self.text(hint));
            }
            Block::Choice { label, options } => {
                self.text(label);
                self.buttons(options);
            }
            Block::List { label, items } => {
                self.text(label);
                for item in items {
                    if let Some(open) = &item.open {
                        self.text(open.name.as_ref().unwrap_or(&open.label));
                        self.action(&open.action);
                    }
                    if item.picture.is_some() {
                        let (width, height, colour) = samples::PICTURE;
                        self.state(&format!("picture {width}x{height} {colour}"));
                    }
                    self.text(&item.title);
                    item.lines.iter().for_each(|line| self.text(line));
                    self.buttons(&item.buttons);
                    let details = item.details.iter();
                    details.for_each(|details| self.details(details));
                }
            }
            Block::Code { label, text } | Block::Report { label, text } => {
                self.text(label);
                self.text(text);
            }
            Block::Scan { label, squares } => {
                self.text(label);
                self.state(&format!("{} squares {}", squares.size, squares.dark));
            }
            Block::Details { details } => self.details(details),
        }
    }
}

/// Every page in every state, in both languages.
fn views(platforms: &[Platform]) -> anyhow::Result<Vec<(String, View)>> {
    let languages = [Language::English, Language::Chinese];
    let kinds = platforms
        .iter()
        .flat_map(|platform| languages.map(|language| (*platform, language)));
    let mut views = Vec::new();
    for (platform, language) in kinds {
        let samples = samples::Samples {
            language,
            platform,
            name: DeviceName::new(HOSTILE[0])?,
            texts: HOSTILE.map(|text| format!("{MARKER}{text}")).to_vec(),
            reason: HOSTILE[2].to_owned(),
        };
        for (name, model) in samples.all() {
            let name = format!("{name} ({platform:?}, {})", language.code());
            views.push((name, model.view(samples::NOW)));
        }
    }
    Ok(views)
}
