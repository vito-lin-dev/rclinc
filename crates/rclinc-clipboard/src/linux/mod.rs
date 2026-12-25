//! Linux clipboards that are reachable without help from the desktop.

pub(crate) mod data_control;
pub(crate) mod testing;
pub(crate) mod x11;

/// MIME type with which password managers mark their content.
const SENSITIVE_MIME: &str = "x-kde-passwordManagerHint";
