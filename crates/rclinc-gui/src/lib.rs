//! The graphical interface of rclinc.
//!
//! It shows what a running daemon says and passes on what the user wants. It never touches
//! the clipboard of the system itself and has no part in the synchronisation (D52, D54).
#![forbid(unsafe_code)]

mod instance;
mod screen;
mod self_test;

use std::{path::PathBuf, sync::Arc, thread, time::Duration};

use anyhow::Context;
use clap::Parser;
use tauri::{App, AppHandle, Manager, Runtime, WebviewWindow, WebviewWindowBuilder};

pub use instance::{Instance, claim};
pub use screen::{Report, Screen, View};
use self_test::SelfTest;

/// The only window. The page may only call our commands from there.
pub const WINDOW: &str = "main";

/// Everything of the graphical interface is in this directory below the data directory.
const DIRECTORY: &str = "gui";

/// The graphical interface of rclinc.
#[derive(Debug, Parser)]
#[command(name = "rclinc-gui", version)]
struct Arguments {
    /// Directory for key, state and settings instead of the default one.
    #[arg(long, value_name = "DIR")]
    data_dir: Option<PathBuf>,

    /// Show every screen with made-up content, check what can be read on it, and end. Needs
    /// `--data-dir`, starts no service and shows no icon.
    #[arg(long, requires = "data_dir")]
    self_test: bool,
}

/// Runs until the user quits.
pub fn main() -> anyhow::Result<()> {
    let arguments = Arguments::parse();
    let default = directories::ProjectDirs::from("", "", "rclinc");
    let default = default.map(|directories| directories.data_local_dir().to_owned());
    let data_dir = arguments.data_dir.or(default);
    let data_dir = data_dir.context("cannot determine the data directory; use --data-dir")?;
    let directory = data_dir.join(DIRECTORY);

    let instance = tauri::async_runtime::block_on(claim(&directory))?;
    let Instance::First(instance) = instance else {
        return Ok(());
    };
    let screen = Arc::new(Screen::default());
    let self_test = arguments.self_test.then(|| {
        thread::spawn(|| {
            thread::sleep(self_test::PATIENCE);
            eprintln!("self-test: the window did not show everything in time");
            std::process::exit(1);
        });
        SelfTest::start(&screen)
    });
    let is_test = self_test.is_some();
    let app = build(tauri::Builder::default(), screen, self_test)?;
    let window = open_window(&app, &directory)?;
    if is_test {
        #[cfg(target_os = "macos")]
        app.handle()
            .set_activation_policy(tauri::ActivationPolicy::Accessory)?;
    }
    window.show()?;
    let handle = app.handle().clone();
    tauri::async_runtime::spawn(async move {
        while instance.next_visit().await.is_ok() {
            show_window(&handle);
        }
    });
    let code = app.run_return(|_, _| {});
    // Gives up the directory only now.
    std::process::exit(code)
}

/// Everything but the window, for any runtime, so that tests can use one without windows.
pub fn build<R: Runtime>(
    builder: tauri::Builder<R>,
    screen: Arc<Screen>,
    self_test: Option<SelfTest>,
) -> anyhow::Result<App<R>> {
    let builder = builder
        .manage(screen)
        .manage(self_test)
        .invoke_handler(tauri::generate_handler![next_view, report]);
    Ok(builder.build(tauri::generate_context!())?)
}

/// Creates the window as `tauri.conf.json` describes it, still hidden.
fn open_window<R: Runtime>(
    app: &App<R>,
    directory: &std::path::Path,
) -> anyhow::Result<WebviewWindow<R>> {
    let windows = &app.config().app.windows;
    let config = windows.iter().find(|config| config.label == WINDOW);
    let config = config.context("the window is not configured")?;
    let window = WebviewWindowBuilder::from_config(app, config)?
        // Only Windows needs one, also for a window that keeps nothing.
        .data_directory(directory.join("webview"))
        .on_navigation(|url| {
            // Our own page: "tauri://localhost", on Windows "http://tauri.localhost".
            url.scheme() == "tauri" || url.host_str() == Some("tauri.localhost")
        });
    Ok(window.build()?)
}

fn show_window<R: Runtime>(app: &AppHandle<R>) {
    if let Some(window) = app.get_webview_window(WINDOW) {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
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
