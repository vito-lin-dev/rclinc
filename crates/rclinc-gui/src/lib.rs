//! The graphical interface of rclinc.
//!
//! It shows what a running daemon says and passes on what the user wants. It never touches
//! the clipboard of the system itself and has no part in the synchronisation (D52, D54).
//!
//! What to show and what to do is decided in `rclinc-ui-model`. Here is only what needs a
//! window, a process or a connection.
#![forbid(unsafe_code)]

mod driver;
mod instance;
mod keeper;
mod screen;
mod self_test;
mod system;
mod tray;
mod window;

use std::{path::PathBuf, sync::Arc, thread, time::Duration};

use anyhow::Context;
use clap::Parser;
use rclinc_client::Client;
use rclinc_ui_model::{Action, Fields, Input};
use rclinc_update::Checker;
use tauri::{App, AppHandle, RunEvent, Runtime, WindowEvent};

pub use driver::{Driver, Inbox, Inputs, Stage, channel, knows_closing, updates};
pub use instance::{Instance, Wish, claim, quit};
pub use keeper::{Keeper, OpenAtLogin};
pub use screen::{Report, Screen};
use self_test::SelfTest;
pub use system::open_at_login;
pub use tray::{choose, name};
pub use window::WINDOW;

/// Everything of the graphical interface is in this directory below the data directory.
const DIRECTORY: &str = "gui";

/// The graphical interface of rclinc.
#[derive(Debug, Parser)]
#[command(name = "rclinc-gui", version = rclinc_client::VERSION)]
struct Arguments {
    /// Directory for key, state and settings instead of the default one.
    #[arg(long, value_name = "DIR")]
    data_dir: Option<PathBuf>,

    /// Start without the window. The icon in the menu bar or taskbar opens it.
    #[arg(long)]
    background: bool,

    /// End the one that is open, if there is one, and wait until it has. For installers.
    #[arg(long, conflicts_with_all = ["background", "self_test"])]
    quit: bool,

    /// Show every screen with made-up content, check what can be read on it, and end. Needs
    /// `--data-dir`, starts no service and shows no icon.
    #[arg(long, requires = "data_dir", conflicts_with = "background")]
    self_test: bool,
}

/// Runs until the user quits.
pub fn main() -> anyhow::Result<()> {
    let arguments = Arguments::parse();
    let is_special = arguments.data_dir.is_some();
    let default = directories::ProjectDirs::from("", "", "rclinc");
    let default = default.map(|directories| directories.data_local_dir().to_owned());
    let data_dir = arguments.data_dir.or(default);
    let data_dir = data_dir.context("cannot determine the data directory; use --data-dir")?;
    let directory = data_dir.join(DIRECTORY);

    if arguments.quit {
        return tauri::async_runtime::block_on(quit(&directory));
    }
    let instance = tauri::async_runtime::block_on(claim(&directory))?;
    let Instance::First(instance) = instance else {
        return Ok(());
    };
    let screen = Arc::new(Screen::default());
    let (inputs, inbox) = channel();
    if arguments.self_test {
        let self_test = SelfTest::start(&screen)?;
        let watched = self_test.clone();
        thread::spawn(move || {
            thread::sleep(self_test::PATIENCE);
            let present = watched.present();
            eprintln!("self-test: the window did not show everything in time ({present})");
            std::process::exit(1);
        });
        let app = build(tauri::Builder::default(), screen, inputs, Some(self_test))?;
        let window = window::create(&app, &directory)?;
        #[cfg(target_os = "macos")]
        app.handle()
            .set_activation_policy(tauri::ActivationPolicy::Accessory)?;
        window.show()?;
        std::process::exit(app.run_return(|_, _| {}));
    }

    let app = build(
        tauri::Builder::default(),
        Arc::clone(&screen),
        inputs.clone(),
        None,
    )?;
    let window = window::create(&app, &directory)?;
    if !arguments.background {
        window.show()?;
    }
    let program = system::program()?;
    let surroundings = system::surroundings(&data_dir, &program, &directory);
    let keeper = Keeper::new(&data_dir, is_special, program, open_at_login);
    let keeper = Arc::new(keeper);
    let stage = Arc::new(window::Real::new(app.handle(), screen));
    tauri::async_runtime::spawn(Driver::run(
        surroundings,
        Client::new(&data_dir),
        Arc::clone(&keeper),
        stage,
        Checker::default(),
        (inputs.clone(), inbox),
    ));
    let visits = inputs.clone();
    tauri::async_runtime::spawn(async move {
        while let Ok(wish) = instance.next_visit().await {
            visits.send(match wish {
                Wish::Open => Input::Visited,
                Wish::Quit => Input::Act(Action::Quit, Fields::new()),
            });
        }
    });
    let code = app.run_return(move |_, event| match event {
        RunEvent::WindowEvent {
            event: WindowEvent::CloseRequested { api, .. },
            ..
        } => {
            // The window is only hidden, so that the icon can show it again.
            api.prevent_close();
            inputs.send(Input::Closed);
        }
        // A click on the icon in the Dock.
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { .. } => inputs.send(Input::Visited),
        // However it came to that. The background service must not stay behind if it was
        // started here.
        RunEvent::Exit => tauri::async_runtime::block_on(keeper.end()),
        _ => {}
    });
    // Gives up the directory only now.
    std::process::exit(code)
}

/// Everything but the window, for any runtime, so that tests can use one without windows.
pub fn build<R: Runtime>(
    builder: tauri::Builder<R>,
    screen: Arc<Screen>,
    inputs: Inputs,
    self_test: Option<SelfTest>,
) -> anyhow::Result<App<R>> {
    let builder = builder
        .manage(screen)
        .manage(inputs)
        .manage(self_test)
        .invoke_handler(tauri::generate_handler![next_view, act, report]);
    Ok(builder.build(tauri::generate_context!())?)
}

/// What the page asks again and again. It gets an answer as soon as there is something other
/// to show than `seen`, or after a while without one.
#[tauri::command]
async fn next_view(
    seen: u64,
    screen: tauri::State<'_, Arc<Screen>>,
) -> Result<Option<screen::Shown>, ()> {
    // Not longer, because a system may give up a request that takes too long.
    let next = tokio::time::timeout(Duration::from_secs(20), screen.next(seen));
    Ok(next.await.ok())
}

/// The user did something on the page.
#[tauri::command]
fn act(action: Action, fields: Fields, inputs: tauri::State<'_, Inputs>) {
    inputs.send(Input::Act(action, fields));
}

/// What can be read on the page. Only a self-test asks for it.
#[tauri::command]
fn report<R: Runtime>(
    report: Report,
    app: AppHandle<R>,
    screen: tauri::State<'_, Arc<Screen>>,
    self_test: tauri::State<'_, Option<SelfTest>>,
) {
    let result = self_test
        .as_ref()
        .and_then(|test| test.check(&report, &screen));
    match result {
        None => {}
        Some(Ok(count)) => {
            println!("self-test: {count} screens are fine");
            app.exit(0);
        }
        Some(Err(problem)) => {
            eprintln!("self-test: {problem}");
            app.exit(1);
        }
    }
}
