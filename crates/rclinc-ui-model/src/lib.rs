//! What the graphical interface of rclinc shows and does, without a window, a network or a
//! clock.
//!
//! [`Model`] is told what the daemon says and what the user does. It answers with things to
//! do, and can be asked at any time what the window and the icon should look like. All text
//! for the user comes from here, in both languages.
#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod effect;
mod model;
mod notes;
mod phone;
mod qr;
pub mod samples;
mod screens;
mod service;
mod settings;
mod text;
mod updates;
mod view;

pub use effect::{
    Action, Check, CheckReport, Effect, Extension, Failure, Fields, Input, Owner, Page, Platform,
    Purpose, Seen, Step, Surroundings, Tab,
};
pub use model::Model;
pub use phone::{
    Clip, Grant, Outcome, Permit, Phone, Question, Receipt, about_large_image, arrival, copied,
    receipt,
};
pub use qr::Squares;
pub use screens::blocked;
pub use service::{Loss, Origin, Plan, Situation, decide};
pub use settings::{Change, LargeImages, Settings, SettingsError};
pub use text::{Language, Text, Trouble};
pub use updates::Updates;
pub use view::{
    Block, Button, Details, Icon, Item, Line, Mood, Notice, Picture, Style, Tray, TrayItem, View,
    WINDOW_TITLE,
};
