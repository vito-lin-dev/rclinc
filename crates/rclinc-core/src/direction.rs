//! Which texts travel between this device and the group.
//!
//! None of this has any influence on membership, revocations and clearing, nor on
//! passing on what other members sent.

use serde::{Deserialize, Serialize};

/// Which way texts travel, as set by the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Direction {
    /// To the group and from it.
    #[default]
    Both,
    /// Texts from others do not go to the clipboard here.
    SendOnly,
    /// Texts copied here stay here.
    ReceiveOnly,
}

/// Neither direction for a while.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pause {
    /// When it ends by itself, in milliseconds since 1970.
    pub until: Option<u64>,
}
