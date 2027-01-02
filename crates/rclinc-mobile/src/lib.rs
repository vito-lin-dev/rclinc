//! The app of rclinc for phones and tablets.
//!
//! The node runs inside this process (D86), and the interface is the same as on computers. What
//! only the system can do is behind [`System`], which Kotlin implements. So everything else can
//! be tested on a computer.
#![forbid(unsafe_code)]

#[cfg(target_os = "android")]
mod android;
mod app;
mod check;
mod clipboard;
mod keeper;
mod log;
mod page;
pub mod scanner;
pub mod send;
mod system;
#[cfg(debug_assertions)]
pub mod trial;
mod words;

pub use app::{About, App};
pub use page::{Test, WINDOW, build};
pub use system::{Background, Facts, Glance, NetworkFacts, System, Unreadable};
