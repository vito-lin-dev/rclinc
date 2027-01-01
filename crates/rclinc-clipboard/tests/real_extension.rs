//! An update of the extension in a real GNOME Shell, with everything that can come in between.
//!
//! GNOME Shell only looks for extensions when it starts, so each test is one login of the same
//! user, and they only make sense in this order. `scripts/on-desktop.sh gnome-logins` starts a
//! new GNOME Shell for each of them, in a home directory that is made for this:
//!
//! ```text
//! scripts/on-desktop.sh gnome-logins cargo test -p rclinc-clipboard --test real_extension
//! ```
//!
//! Anywhere else, they do nothing. They install, turn on and remove extensions, which nobody
//! wants on a computer in use.
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used)] // test helpers; clippy only exempts #[test] functions

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
    sync::Arc,
    time::{Duration, Instant},
};

use rclinc_clipboard::{
    BackendOptions, BackendStatus, Extension, Health,
    extension::{self, Condition},
    open,
};

const PATIENCE: Duration = Duration::from_secs(20);

const UUID: &str = "rclinc@localhost";

/// The made-up user.
struct User {
    /// Extensions of the user, in the home directory.
    own: PathBuf,
    /// Extensions from packages.
    system: PathBuf,
    /// The extension of this repository, and that of 0.1.
    new: PathBuf,
    old: PathBuf,
}

impl User {
    /// `None` if this is not the home directory that the script has made.
    fn log_in() -> Option<Self> {
        let directory = |name| env::var_os(name).map(PathBuf::from);
        let home = directory("HOME").filter(|home| {
            directory("RCLINC_LOGINS_HOME").is_some_and(|made_for_this| made_for_this == *home)
        });
        let Some(home) = home else {
            eprintln!("skipped: this is not started by scripts/on-desktop.sh gnome-logins");
            return None;
        };
        assert!(extension::is_needed());
        Some(Self {
            own: home.join(".local/share/gnome-shell/extensions").join(UUID),
            system: home.join("system/gnome-shell/extensions").join(UUID),
            new: directory("RCLINC_NEW_EXTENSION").unwrap(),
            old: directory("RCLINC_OLD_EXTENSION").unwrap(),
        })
    }
}

fn install(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for file in ["extension.js", "metadata.json"] {
        fs::copy(from.join(file), to.join(file)).unwrap();
    }
}

/// Waits until things are like that. GNOME Shell takes a moment for its settings.
async fn expect(expected: Condition) {
    let end = Instant::now() + PATIENCE;
    loop {
        let found = extension::look().await;
        if found.as_ref() == Ok(&expected) {
            println!("{expected:?}");
            return;
        }
        assert!(Instant::now() < end, "{found:?} instead of {expected:?}");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

/// What the background service would get.
fn meet_the_extension() -> BackendStatus {
    let end = Instant::now() + PATIENCE;
    loop {
        let options = BackendOptions {
            images: true,
            ..BackendOptions::default()
        };
        let status = open(&options, &(Arc::new(|_| {}) as _)).status();
        // The name on the bus may still belong to the one before.
        if status.name == "gnome" {
            println!("{status:?}");
            return status;
        }
        assert!(Instant::now() < end, "{status:?}");
    }
}

/// GNOME Shell runs the old one, which knows no images.
fn expect_old() {
    let status = meet_the_extension();
    assert_eq!(status.extension, Some(Extension::Older));
    assert!(matches!(status.health, Health::Degraded(_)), "{status:?}");
}

fn expect_new() {
    let status = meet_the_extension();
    assert_eq!(status.extension, Some(Extension::Fits));
    assert_eq!(status.health, Health::Good);
}

fn run(program: &str, arguments: &[&str]) {
    let status = Command::new(program).args(arguments).status().unwrap();
    assert!(status.success(), "{program} {arguments:?}");
}

#[tokio::test]
#[ignore = "needs a GNOME Shell of its own"]
async fn login_1_without_any_extension() {
    let Some(user) = User::log_in() else { return };
    expect(Condition::Missing { old: None }).await;
    // A package brings it.
    install(&user.new, &user.system);
    let path = user.system;
    expect(Condition::NeedsLogin { path: path.clone() }).await;
    let reason = extension::enable().await.unwrap_err();
    assert!(reason.contains("next login"), "{reason}");
    expect(Condition::NeedsLogin { path }).await;
}

#[tokio::test]
#[ignore = "needs a GNOME Shell of its own"]
async fn login_2_it_is_there_but_turned_off() {
    let Some(user) = User::log_in() else { return };
    let path = user.system;
    expect(Condition::Off { path, all: false }).await;
    // No new login is needed for this.
    extension::enable().await.unwrap();
    expect(Condition::Works).await;
    expect_new();
    // As if the user had installed the old one by hand, long ago.
    install(&user.old, &user.own);
}

/// The problem that the update to 0.2.0 had: this is a new login, and it has not helped.
#[tokio::test]
#[ignore = "needs a GNOME Shell of its own"]
async fn login_3_an_old_copy_at_home_comes_first() {
    let Some(user) = User::log_in() else { return };
    let covered = Condition::Covered {
        path: user.own.clone(),
        obstacle: None,
    };
    expect(covered).await;
    expect_old();

    let neighbours = || fs::read_dir(user.own.parent().unwrap()).unwrap().count();
    let before = neighbours();
    extension::remove_old().unwrap();
    assert!(!user.own.exists());
    assert_eq!(neighbours(), before - 1);
    assert!(user.system.join("extension.js").exists());
    extension::remove_old().unwrap_err();

    // The running GNOME Shell goes on with what it has loaded.
    expect(Condition::NeedsLogin { path: user.system }).await;
    expect_old();
}

#[tokio::test]
#[ignore = "needs a GNOME Shell of its own"]
async fn login_4_the_new_one_is_used() {
    let Some(user) = User::log_in() else { return };
    // It is still turned on.
    expect(Condition::Works).await;
    expect_new();

    // The switch for all extensions.
    let switch = ["set", "org.gnome.shell", "disable-user-extensions", "true"];
    run("gsettings", &switch);
    let path = user.system.clone();
    expect(Condition::Off { path, all: true }).await;
    extension::enable().await.unwrap();
    expect(Condition::Works).await;
    expect_new();

    // For the next login: a computer that still has the old package.
    install(&user.old, &user.system);
    expect(Condition::Missing {
        old: Some(user.system),
    })
    .await;
}

#[tokio::test]
#[ignore = "needs a GNOME Shell of its own"]
async fn login_5_an_update_while_the_old_one_runs() {
    let Some(user) = User::log_in() else { return };
    expect(Condition::Missing {
        old: Some(user.system.clone()),
    })
    .await;
    expect_old();
    install(&user.new, &user.system);
    let path = user.system.clone();
    expect(Condition::NeedsLogin { path }).await;
    // Turning it off and on again does not load the new files, so only a new login helps.
    run("gnome-extensions", &["disable", UUID]);
    let (path, all) = (user.system.clone(), false);
    expect(Condition::Off { path, all }).await;
    extension::enable().await.unwrap();
    expect(Condition::NeedsLogin { path: user.system }).await;
    expect_old();
}

#[tokio::test]
#[ignore = "needs a GNOME Shell of its own"]
async fn login_6_after_the_update() {
    if User::log_in().is_none() {
        return;
    }
    expect(Condition::Works).await;
    expect_new();
    // Nobody can be logged out of a session that does not exist.
    extension::log_out().await.unwrap_err();
    expect(Condition::Works).await;
}
