//! The window with the page and everything the page can call (S22).

use std::{sync::Arc, time::Duration};

use rclinc_shell::{Inputs, Report, Screen, SelfTest, Shown};
use rclinc_ui_model::{Action, Fields, Input};
use tauri::{App, AppHandle, Runtime};

/// The only window. The page may only call our commands from there.
pub const WINDOW: &str = "main";

/// Who wants to know what can be read on the page.
#[derive(Default)]
pub enum Test {
    /// Nobody.
    #[default]
    None,
    /// Whoever shows all screens there are.
    Screens(SelfTest),
    /// Whoever takes a picture of one screen with made-up content.
    #[cfg(debug_assertions)]
    Picture(SelfTest),
    /// Whoever uses the app like a person.
    #[cfg(debug_assertions)]
    Trial(Arc<crate::trial::Trial>),
}

/// Everything but the window, for any runtime, so that tests can use one without windows.
pub fn build<R: Runtime>(
    builder: tauri::Builder<R>,
    screen: Arc<Screen>,
    inputs: Inputs,
    test: Test,
) -> anyhow::Result<App<R>> {
    let builder = builder
        .manage(screen)
        .manage(inputs)
        .manage(test)
        .invoke_handler(tauri::generate_handler![next_view, picture, act, report]);
    Ok(builder.build(tauri::generate_context!())?)
}

/// What the page asks again and again. It gets an answer as soon as there is something other
/// to show than `seen`, or after a while without one.
#[tauri::command]
async fn next_view(seen: u64, screen: tauri::State<'_, Arc<Screen>>) -> Result<Option<Shown>, ()> {
    // Not longer, because a system may give up a request that takes too long.
    let next = tokio::time::timeout(Duration::from_secs(20), screen.next(seen));
    Ok(next.await.ok())
}

/// The thumbnail with this name, a PNG file. Only one that is on the page at the moment (S29).
#[tauri::command]
fn picture(id: &str, screen: tauri::State<'_, Arc<Screen>>) -> Result<tauri::ipc::Response, ()> {
    let picture = screen.picture(id).ok_or(())?;
    Ok(tauri::ipc::Response::new(picture.as_bytes().to_vec()))
}

/// The user did something on the page.
#[tauri::command]
fn act(action: Action, fields: Fields, inputs: tauri::State<'_, Inputs>) {
    inputs.send(Input::Act(action, fields));
}

/// What can be read on the page. Only a test asks for it.
#[tauri::command]
fn report<R: Runtime>(
    report: Report,
    app: AppHandle<R>,
    screen: tauri::State<'_, Arc<Screen>>,
    test: tauri::State<'_, Test>,
) {
    let result = match &*test {
        Test::None => None,
        Test::Screens(test) => test.check(&report, &screen),
        #[cfg(debug_assertions)]
        Test::Picture(test) => {
            // It stays until somebody has looked at it.
            if let Some(result) = test.check(&report, &screen) {
                finish(result.map(|_| "the screen is there".to_owned()));
            }
            None
        }
        #[cfg(debug_assertions)]
        Test::Trial(trial) => {
            trial.reported(&report, &screen);
            None
        }
    };
    if let Some(result) = result {
        let passed = result.is_ok();
        finish(result.map(|count| format!("{count} screens are fine")));
        app.exit(i32::from(!passed));
    }
}

/// Says how a test has gone, in the one line that `scripts/emulator.sh` waits for.
pub(crate) fn finish(result: Result<String, String>) {
    match result {
        // On Android, this goes to the log of the system as well.
        Ok(what) => println!("self-test: passed: {what}"),
        Err(why) => println!("self-test: failed: {why}"),
    }
}
