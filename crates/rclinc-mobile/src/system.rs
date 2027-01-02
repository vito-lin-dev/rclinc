//! What the system does for the app.

use std::{net::SocketAddr, sync::Arc};

use rclinc_node::{KeyGuard, KeyLost};
use rclinc_ui_model::{Permit, Phone};
use serde::Deserialize;
use zeroize::Zeroizing;

/// Carried out in Kotlin on a phone, and by a stand-in during tests. Every function may be
/// called from any thread and may take a moment. What fails says why, in words for the
/// technical details.
pub trait System: Send + Sync + 'static {
    /// Puts a text into the clipboard.
    fn write_text(&self, text: &str) -> Result<(), String>;
    /// Shows a notification. Neither part contains anything that was copied (S34).
    fn notify(&self, title: &str, body: &str) -> Result<(), String>;
    /// Shows the download page in the browser. The address is fixed (S24).
    fn open_downloads(&self) -> Result<(), String>;
    /// Writes a line to the log of the system. Never anything that was copied (S34).
    fn log(&self, line: &str);
    /// Makes the key of this device unreadable for everybody but this app (S32).
    fn seal(&self, key: &[u8]) -> Result<Vec<u8>, String>;
    /// Gets back what was sealed.
    fn unseal(&self, sealed: &[u8]) -> Result<Zeroizing<Vec<u8>>, Unreadable>;
    /// How things are at the moment.
    fn facts(&self) -> Facts;
    /// Lets the system ask the user.
    fn ask(&self, permit: Permit) -> Result<(), String>;
    /// Opens the camera to scan a QR code. What is in it comes later, through
    /// [`App::inputs`](crate::App::inputs). The window shows both texts, one on a button.
    fn scan(&self, hint: &str, cancel: &str) -> Result<(), String>;
    /// Shows what the system allows this app.
    fn open_settings(&self) -> Result<(), String>;
}

/// Why something sealed cannot be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unreadable {
    /// The system no longer has what it needs for that, and never will again.
    Lost(String),
    /// It has not worked this time.
    Failed(String),
}

/// How things are with the phone. Nothing here is for a report but what
/// [`check`](crate::check) takes from it.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Facts {
    /// The version of Android for people, such as "14".
    pub android: String,
    /// The same for programs.
    pub api: u32,
    /// Who makes the phone, and how it is called there. Not the name that the user has chosen.
    pub model: String,
    /// The version of the part that shows the page.
    pub webview: String,
    /// What keeps the key: "strongbox", "tee" or "software".
    pub key: String,
    /// The network in use, if there is one.
    pub network: Option<NetworkFacts>,
    /// How the camera was the last time: nothing if nobody has used it since the app started,
    /// "works", or what went wrong.
    pub camera: String,
    /// Whether the app gets what is sent to all devices in the local network.
    pub listens: bool,
    /// What the user has allowed.
    #[serde(flatten)]
    pub phone: Phone,
}

/// The network that the phone uses.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct NetworkFacts {
    /// "wifi", "cellular", "ethernet" or "other".
    pub kind: String,
    /// Whether the traffic goes through a VPN.
    pub vpn: bool,
    /// Whether the user may have to pay for the traffic.
    pub metered: bool,
    /// Who knows the addresses for names there.
    pub nameservers: Vec<SocketAddr>,
    /// The addresses of the phone. Only to notice that they have changed.
    pub addresses: Vec<String>,
}

/// Lets the system protect the key of the node.
pub(crate) struct Keystore(pub(crate) Arc<dyn System>);

impl std::fmt::Debug for Keystore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Keystore")
    }
}

impl KeyGuard for Keystore {
    fn seal(&self, key: &[u8]) -> anyhow::Result<Vec<u8>> {
        self.0.seal(key).map_err(anyhow::Error::msg)
    }

    fn unseal(&self, sealed: &[u8]) -> anyhow::Result<Zeroizing<Vec<u8>>> {
        self.0.unseal(sealed).map_err(|problem| match problem {
            Unreadable::Lost(reason) => KeyLost(reason).into(),
            Unreadable::Failed(reason) => anyhow::Error::msg(reason),
        })
    }
}
