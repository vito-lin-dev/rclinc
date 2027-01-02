//! The window and everything else the user can see.

use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    path::Path,
    sync::{Arc, Mutex, PoisonError},
};

use anyhow::Context;
use rclinc_ui_model::{Tray, View};
use tauri::{
    App, AppHandle, Manager, Runtime, WebviewWindow, WebviewWindowBuilder, tray::TrayIcon,
    utils::config::BackgroundThrottlingPolicy,
};

use rclinc_shell::{Screen, Stage};

use crate::{system, tray};

/// The only window. The page may only call our commands from there.
pub const WINDOW: &str = "main";

/// Creates the window as `tauri.conf.json` describes it, still hidden.
pub(crate) fn create<R: Runtime>(
    app: &App<R>,
    directory: &Path,
) -> anyhow::Result<WebviewWindow<R>> {
    Ok(builder(app, directory)?.build()?)
}

/// The same for a self-test. macOS stops a page that is covered by other windows until
/// somebody can see it again, and a test cannot wait for that.
pub(crate) fn create_restless<R: Runtime>(
    app: &App<R>,
    directory: &Path,
) -> anyhow::Result<WebviewWindow<R>> {
    let builder = builder(app, directory)?;
    let builder = builder.background_throttling(BackgroundThrottlingPolicy::Disabled);
    Ok(builder.build()?)
}

fn builder<'a, R: Runtime>(
    app: &'a App<R>,
    directory: &Path,
) -> anyhow::Result<WebviewWindowBuilder<'a, R, App<R>>> {
    let windows = &app.config().app.windows;
    let config = windows.iter().find(|config| config.label == WINDOW);
    let config = config.context("the window is not configured")?;
    let builder = WebviewWindowBuilder::from_config(app, config)?
        // Only Windows needs one, also for a window that keeps nothing.
        .data_directory(directory.join("webview"))
        .on_navigation(|url| {
            // Our own page: "tauri://localhost", on Windows "http://tauri.localhost".
            url.scheme() == "tauri" || url.host_str() == Some("tauri.localhost")
        });
    Ok(builder)
}

/// The real window and the real icon.
pub(crate) struct Real<R: Runtime> {
    app: AppHandle<R>,
    screen: Arc<Screen>,
    icon: Option<TrayIcon<R>>,
    /// What the icon looks like.
    tray: Mutex<Option<Tray>>,
}

impl<R: Runtime> Real<R> {
    /// Creates the icon. Has to be called on the main thread.
    pub(crate) fn new(app: &AppHandle<R>, screen: Arc<Screen>) -> Self {
        // On Linux, creating it panics if a library is missing. The window works without.
        let icon = catch_unwind(AssertUnwindSafe(|| tray::create(app)));
        Self {
            app: app.clone(),
            screen,
            icon: icon.ok().and_then(Result::ok),
            tray: Mutex::default(),
        }
    }
}

impl<R: Runtime> Stage for Real<R> {
    fn show(&self, view: View) {
        self.screen.show(view, false);
    }

    fn show_tray(&self, tray: Tray) {
        let mut shown = self.tray.lock().unwrap_or_else(PoisonError::into_inner);
        if shown.as_ref() == Some(&tray) {
            return;
        }
        if let Some(icon) = &self.icon {
            let _ = tray::update(icon, &tray);
        }
        *shown = Some(tray);
    }

    fn open(&self) {
        if let Some(window) = self.app.get_webview_window(WINDOW) {
            let _ = window.show();
            let _ = window.unminimize();
            let _ = window.set_focus();
        }
    }

    fn hide(&self) {
        if let Some(window) = self.app.get_webview_window(WINDOW) {
            let _ = window.hide();
        }
    }

    fn notify(&self, title: &str, body: &str) -> Result<(), String> {
        system::notify(title, body)
    }

    fn open_downloads(&self) -> Result<(), String> {
        system::open_downloads()
    }

    fn quit(&self) {
        self.app.exit(0);
    }
}
