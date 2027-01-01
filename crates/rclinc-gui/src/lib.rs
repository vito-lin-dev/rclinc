//! The graphical interface of rclinc.
//!
//! It shows what a running daemon says and passes on what the user wants. It never touches
//! the clipboard of the system itself and has no part in the synchronisation (D52, D54).
//!
//! What to show and what to do is decided in `rclinc-ui-model`. Here is only what needs a
//! window, a process or a connection.
#![forbid(unsafe_code)]

mod driver;
mod extension;
mod instance;
mod keeper;
mod screen;
mod self_test;
mod system;
mod tray;
mod window;

use std::{
    path::{Path, PathBuf},
    sync::Arc,
    thread,
    time::Duration,
};

use anyhow::Context;
use clap::Parser;
use rclinc_client::Client;
use rclinc_ui_model::{Action, Fields, Input, Language, blocked};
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

    /// Only for tests: take part in a self-test as this version, and wait for visitors instead
    /// of showing every screen. "none" does not tell its version, like those before 0.1.1,
    /// and "deaf" does not answer at all.
    #[arg(long, value_name = "VERSION", requires = "self_test", hide = true)]
    pretend: Option<String>,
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
    let version = arguments.pretend.as_deref();
    let version = match version.unwrap_or(rclinc_client::VERSION) {
        "none" => "",
        version => version,
    };
    let instance = match tauri::async_runtime::block_on(claim(&directory, version))? {
        Instance::First(instance) => instance,
        Instance::Second => return Ok(()),
        Instance::Blocked(problem) => {
            eprintln!("another version is still open: {problem:#}");
            return explain_block(arguments.self_test);
        }
    };
    if let Some(version) = arguments.pretend {
        return wait_for_visitors(instance, &directory, version == "deaf");
    }
    let screen = Arc::new(Screen::default());
    let (inputs, inbox) = channel();
    if arguments.self_test {
        let self_test = SelfTest::start(&screen)?;
        return run_self_test(self_test, screen, inputs, &directory);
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
    let is_open = !arguments.background;
    let surroundings = system::surroundings(&data_dir, &program, &directory, is_open);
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

/// Shows what a self-test wants to see, until the page has answered for everything.
fn run_self_test(
    self_test: SelfTest,
    screen: Arc<Screen>,
    inputs: Inputs,
    directory: &Path,
) -> anyhow::Result<()> {
    let watched = self_test.clone();
    thread::spawn(move || {
        thread::sleep(self_test::PATIENCE);
        let present = watched.present();
        eprintln!("self-test: the window did not show everything in time ({present})");
        std::process::exit(1);
    });
    let app = build(tauri::Builder::default(), screen, inputs, Some(self_test))?;
    show_quietly(&app, directory)?;
    std::process::exit(app.run_return(|_, _| {}));
}

/// Shows the window of a self-test.
fn show_quietly(app: &App, directory: &Path) -> anyhow::Result<()> {
    let window = window::create_restless(app, directory)?;
    #[cfg(target_os = "macos")]
    app.handle()
        .set_activation_policy(tauri::ActivationPolicy::Accessory)?;
    Ok(window.show()?)
}

/// Says why this one does not start, and ends when the user has read it.
fn explain_block(is_self_test: bool) -> anyhow::Result<()> {
    // The usual one belongs to the one that is still open.
    let directory = tempfile::tempdir()?;
    let screen = Arc::new(Screen::default());
    let (inputs, mut inbox) = channel();
    if is_self_test {
        let views = [Language::English, Language::Chinese];
        let views = views.map(|language| ("blocked".to_owned(), blocked(language)));
        let self_test = SelfTest::of(views.to_vec(), &screen);
        return run_self_test(self_test, screen, inputs, directory.path());
    }
    screen.show(blocked(system::language()), false);
    let app = build(tauri::Builder::default(), screen, inputs, None)?;
    window::create(&app, directory.path())?.show()?;
    let handle = app.handle().clone();
    tauri::async_runtime::spawn(async move {
        // There is only one button. Closing the window ends it as well.
        inbox.next().await;
        handle.exit(0);
    });
    let code = app.run_return(|_, _| {});
    // Leaving this to the end of the process would not remove it.
    drop(directory);
    std::process::exit(code)
}

/// The part of a self-test that needs two processes. This one does what the interface does
/// when somebody starts another one, and says so.
fn wait_for_visitors(
    instance: instance::First,
    directory: &Path,
    is_deaf: bool,
) -> anyhow::Result<()> {
    let screen = Arc::new(Screen::default());
    let (inputs, _inbox) = channel();
    let app = build(tauri::Builder::default(), screen, inputs, None)?;
    show_quietly(&app, directory)?;
    let handle = app.handle().clone();
    tauri::async_runtime::spawn(async move {
        println!("self-test: waiting");
        if is_deaf {
            std::future::pending::<()>().await;
        }
        while let Ok(wish) = instance.next_visit().await {
            println!("self-test: asked to {wish:?}");
            if wish == Wish::Quit {
                handle.exit(0);
            }
        }
    });
    std::process::exit(app.run_return(|_, _| {}));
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
        .invoke_handler(tauri::generate_handler![next_view, picture, act, report]);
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

/// The thumbnail with this name, a PNG file. Only one that is on the page at the moment, and never
/// the image itself, which does not even come into this process (S29).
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
