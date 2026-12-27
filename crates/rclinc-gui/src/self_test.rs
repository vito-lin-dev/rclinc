//! Shows made-up screens in the real window and checks what the page says is on them.

use std::{
    sync::{Mutex, PoisonError},
    time::Duration,
};

use crate::screen::{Report, Screen, View};

/// The window has to show everything within this time.
pub(crate) const PATIENCE: Duration = Duration::from_secs(25);

/// Appears in all made-up clipboard text, so that a test can look for it on the disk.
pub const MARKER: &str = "RCLINC_TEST_MARKER_";

/// Text that would do something if the page took it for HTML.
const HOSTILE: [&str; 4] = [
    "<script>window.RCLINC_SCRIPT_RAN = 1</script>",
    "<img src=x onerror=\"window.RCLINC_SCRIPT_RAN = 1\">",
    "<b onclick='window.RCLINC_SCRIPT_RAN = 1'>bold</b> &amp; &lt;i&gt;",
    "javascript:window.RCLINC_SCRIPT_RAN=1//\"'`${1}",
];

/// The screens that are still to be shown.
pub struct SelfTest(Mutex<Progress>);

struct Progress {
    left: std::vec::IntoIter<View>,
    current: View,
    count: usize,
}

impl SelfTest {
    /// Shows the first screen.
    pub fn start(screen: &Screen) -> Self {
        let mut left = views().into_iter();
        let current = left.next().unwrap_or_default();
        screen.show(current.clone(), true);
        Self(Mutex::new(Progress {
            left,
            current,
            count: 1,
        }))
    }

    /// Compares the present screen with what the page says and shows the next one. Returns
    /// how many there were after the last one.
    pub(crate) fn check(&self, report: &Report, screen: &Screen) -> Option<Result<usize, String>> {
        let mut progress = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if report.revision != screen.revision() {
            return None;
        }
        let problem = if report.marked {
            Some("a script in a text has run".to_owned())
        } else if !report.problems.is_empty() {
            Some(format!("the page has problems: {:?}", report.problems))
        } else if report.lines != progress.current.lines {
            let expected = &progress.current.lines;
            Some(format!(
                "expected {expected:?}, but it shows {:?}",
                report.lines
            ))
        } else {
            report
                .names
                .iter()
                .find(|name| *name != "p")
                .map(|name| format!("there is an unexpected element <{name}>"))
        };
        if let Some(problem) = problem {
            return Some(Err(format!("screen {}: {problem}", progress.count)));
        }
        let Some(next) = progress.left.next() else {
            return Some(Ok(progress.count));
        };
        progress.current = next.clone();
        progress.count += 1;
        screen.show(next, true);
        None
    }
}

fn views() -> Vec<View> {
    let hostile = HOSTILE.iter().map(|text| format!("{MARKER}{text}"));
    vec![
        View {
            language: "en".to_owned(),
            lines: vec!["rclinc".to_owned()],
        },
        View {
            language: "zh-Hant".to_owned(),
            lines: hostile.collect(),
        },
    ]
}
