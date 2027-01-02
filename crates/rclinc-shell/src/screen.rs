//! What the page shows.

use rclinc_core::ImageData;
use rclinc_ui_model::View;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::sync::watch;

/// A view on its way to the page.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Shown {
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
    /// The language of the page.
    pub language: String,
    /// All text from top to bottom, including names for assistive technology.
    pub texts: Vec<String>,
    /// What the elements do, from top to bottom.
    pub actions: Vec<Value>,
    /// The names of all elements.
    pub names: Vec<String>,
    /// Whether a script in a text has run.
    pub marked: bool,
    /// Errors and violations of the security policy.
    pub problems: Vec<String>,
    /// What does not fit into the window from left to right.
    pub cut: Vec<String>,
}

/// Holds the present view and wakes up the page when it changes.
#[derive(Debug, Default)]
pub struct Screen(watch::Sender<Shown>);

impl Screen {
    /// Shows something else. With `report`, the page tells what can be read on it.
    pub fn show(&self, view: View, report: bool) {
        self.0.send_if_modified(|shown| {
            // A report about the same view would not come.
            let changed = shown.revision == 0 || report || shown.view != view;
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
    pub async fn next(&self, seen: u64) -> Shown {
        let mut shown = self.0.subscribe();
        if shown.wait_for(|shown| shown.revision > seen).await.is_err() {
            // The program is ending.
            std::future::pending::<()>().await;
        }
        shown.borrow().clone()
    }

    /// The thumbnail with this name, if it is in the present view.
    pub fn picture(&self, id: &str) -> Option<ImageData> {
        self.0.borrow().view.picture(id).cloned()
    }

    /// The present view and its revision, for a test.
    pub fn present(&self) -> (u64, View) {
        let shown = self.0.borrow();
        (shown.revision, shown.view.clone())
    }

    pub(crate) fn revision(&self) -> u64 {
        self.0.borrow().revision
    }
}
