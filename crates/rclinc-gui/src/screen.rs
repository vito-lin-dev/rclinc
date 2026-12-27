//! What the page shows.

use serde::{Deserialize, Serialize};
use tokio::sync::watch;

/// Something to show. All of its text is shown as it is.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct View {
    /// The language of the text, for assistive technology.
    pub language: String,
    /// One paragraph each.
    pub lines: Vec<String>,
}

/// A view on its way to the page.
#[derive(Debug, Clone, Default, Serialize)]
pub(crate) struct Shown {
    /// Goes up with every view.
    revision: u64,
    view: View,
    /// Whether the page should tell what can be read on it.
    report: bool,
}

/// What a self-test wants to know from the page.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Report {
    /// Which view it is about.
    pub revision: u64,
    /// The text of each paragraph.
    pub lines: Vec<String>,
    /// The names of all elements.
    pub names: Vec<String>,
    /// Whether a script in a text has run.
    pub marked: bool,
    /// Errors and violations of the security policy.
    pub problems: Vec<String>,
}

/// Holds the present view and wakes up the page when it changes.
#[derive(Debug, Default)]
pub struct Screen(watch::Sender<Shown>);

impl Screen {
    /// Shows something else.
    pub fn show(&self, view: View, report: bool) {
        self.0.send_if_modified(|shown| {
            let changed = shown.revision == 0 || shown.view != view;
            if changed {
                *shown = Shown {
                    revision: shown.revision + 1,
                    view,
                    report,
                };
            }
            changed
        });
    }

    /// Waits until there is something newer than the revision `seen`.
    pub(crate) async fn next(&self, seen: u64) -> Shown {
        let mut shown = self.0.subscribe();
        if shown.wait_for(|shown| shown.revision > seen).await.is_err() {
            // The program is ending.
            std::future::pending::<()>().await;
        }
        shown.borrow().clone()
    }

    pub(crate) fn revision(&self) -> u64 {
        self.0.borrow().revision
    }
}
