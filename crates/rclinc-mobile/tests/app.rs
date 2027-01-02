//! The app without a window, with a stand-in for the phone.
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

use std::{
    fs,
    path::Path,
    sync::{Arc, Mutex},
    time::Duration,
};

use rclinc_client::{Client, ClientError};
use rclinc_mobile_lib::{About, App, System};
use rclinc_shell::Screen;
use rclinc_ui_model::{Action, Fields, Input, Step, View};
use rclinc_update::Checker;
use tokio::time::timeout;

/// Nothing leaves this computer, and nobody asks GitHub.
const SETTINGS: &str = "relay.mode = \"disabled\"\n\
                        [discovery]\nmdns = false\ndns = false\n\
                        [network]\nbind = \"127.0.0.1:0\"\n\
                        [gui]\ncheck_updates = false\n";

#[derive(Default)]
struct FakePhone {
    clipboard: Mutex<Vec<String>>,
    notices: Mutex<Vec<String>>,
}

impl System for FakePhone {
    fn write_text(&self, text: &str) -> Result<(), String> {
        self.clipboard.lock().unwrap().push(text.to_owned());
        Ok(())
    }

    fn notify(&self, title: &str, body: &str) -> Result<(), String> {
        self.notices
            .lock()
            .unwrap()
            .push(format!("{title}: {body}"));
        Ok(())
    }

    fn open_downloads(&self) -> Result<(), String> {
        Ok(())
    }

    fn log(&self, _line: &str) {}
}

fn start(directory: &Path) -> App {
    fs::write(directory.join("config.toml"), SETTINGS).unwrap();
    let about = About {
        data_dir: directory.to_owned(),
        device: "Zenfone".to_owned(),
        locale: "en-US".to_owned(),
        is_tablet: false,
    };
    let nobody = Checker::at("http://127.0.0.1:1/", Duration::from_secs(1));
    App::start(about, Arc::<FakePhone>::default(), nobody).unwrap()
}

async fn page(screen: &Screen, name: &str) -> View {
    let mut interval = tokio::time::interval(Duration::from_millis(20));
    let poll = async {
        loop {
            let (_, view) = screen.present();
            if view.page.contains(name) {
                return view;
            }
            interval.tick().await;
        }
    };
    let found = timeout(Duration::from_secs(30), poll).await;
    found.unwrap_or_else(|_| panic!("no {name}, but {:?}", screen.present().1))
}

async fn eventually(condition: impl AsyncFn() -> bool) {
    let mut interval = tokio::time::interval(Duration::from_millis(20));
    let poll = async {
        while !condition().await {
            interval.tick().await;
        }
    };
    timeout(Duration::from_secs(30), poll).await.unwrap();
}

fn press(app: &App, action: Action) {
    app.inputs.send(Input::Act(action, Fields::new()));
}

#[test]
fn a_new_phone_shows_the_first_page_and_runs_its_own_node() {
    let directory = tempfile::tempdir().unwrap();
    let app = start(directory.path());
    let runtime = tokio::runtime::Runtime::new().unwrap();
    runtime.block_on(async {
        page(&app.screen, "Welcome").await;
        press(&app, Action::Setup(Step::Name));
        page(&app.screen, "Name").await;
        let client = app.client();
        eventually(async || client.id().await.is_ok()).await;
        assert!(directory.path().join("identity.key").exists());
        // Only this process can ask it.
        let outside = Client::new(directory.path()).id().await;
        assert!(matches!(outside, Err(ClientError::NotRunning)));
    });
}
