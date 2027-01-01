//! The extension for GNOME: what the model wants to know and do about it.
//!
//! No function takes a path or a name. Which copy is removed and which extension is turned on
//! is decided in `rclinc-clipboard` (S22).

use rclinc_clipboard::extension::{self, Condition};
use rclinc_ui_model::{Extension, Failure, Input, Trouble};

/// How things are at the moment.
pub(crate) async fn look() -> Input {
    Input::Extension(extension::look().await.ok().map(describe))
}

/// Removes the old copy in the home directory.
pub(crate) async fn remove_old() -> Input {
    let result = tokio::task::spawn_blocking(extension::remove_old).await;
    let result = result.unwrap_or_else(|error| Err(error.to_string()));
    Input::ExtensionRemoved(result.map_err(|reason| failure(Trouble::ExtensionNotRemoved, reason)))
}

/// Turns it on and waits until it works.
pub(crate) async fn enable() -> Input {
    let result = extension::enable().await;
    Input::ExtensionEnabled(result.map_err(|reason| failure(Trouble::ExtensionNotTurnedOn, reason)))
}

/// Lets the system ask whether to log out.
pub(crate) async fn log_out() -> Input {
    let result = extension::log_out().await;
    Input::LogoutAsked(result.map_err(|reason| failure(Trouble::LogoutFailed, reason)))
}

fn failure(trouble: Trouble, details: String) -> Failure {
    Failure { trouble, details }
}

fn describe(condition: Condition) -> Extension {
    let show = |path: std::path::PathBuf| path.display().to_string();
    match condition {
        Condition::Works => Extension::Works,
        Condition::NeedsLogin { path } => Extension::NeedsLogin { path: show(path) },
        Condition::Covered { path, obstacle } => Extension::Covered {
            path: show(path),
            obstacle: obstacle.map(|obstacle| obstacle.to_string()),
        },
        Condition::Off { path, all } => Extension::Off {
            path: show(path),
            all,
        },
        Condition::Missing { old } => Extension::Missing { old: old.map(show) },
        Condition::Fails { path, reason } => Extension::Fails {
            path: show(path),
            reason,
        },
    }
}

#[cfg(test)]
mod tests {
    use rclinc_clipboard::extension::Obstacle;

    use super::*;

    /// A copy that must not be removed must never look like one that may.
    #[test]
    fn an_obstacle_is_passed_on() {
        for obstacle in [None, Some(Obstacle::Link), Some(Obstacle::Foreign)] {
            let found = describe(Condition::Covered {
                path: "/home/someone/rclinc@localhost".into(),
                obstacle,
            });
            let Extension::Covered {
                path,
                obstacle: told,
            } = found
            else {
                panic!("{found:?}");
            };
            assert_eq!(path, "/home/someone/rclinc@localhost");
            assert_eq!(told.is_some(), obstacle.is_some());
        }
    }
}
