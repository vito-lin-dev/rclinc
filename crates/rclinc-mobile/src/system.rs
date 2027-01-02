//! What the system does for the app.

use std::{net::SocketAddr, sync::Arc};

use rclinc_node::{KeyGuard, KeyLost};
use rclinc_ui_model::{Clip, Notice, Permit, Phone};
use serde::Deserialize;
use zeroize::Zeroizing;

use crate::send::Parcel;

/// Carried out in Kotlin on a phone, and by a stand-in during tests. Every function may be
/// called from any thread and may take a moment. What fails says why, in words for the
/// technical details.
pub trait System: Send + Sync + 'static {
    /// Puts a text into the clipboard, with a mark that makes it known again. In the background,
    /// Android may ignore that and still say that all is well.
    fn write_text(&self, text: &str, mark: &str) -> Result<(), String>;
    /// Puts an image in the format PNG into the clipboard. Otherwise like
    /// [`System::write_text`].
    fn write_image(&self, png: &[u8], mark: &str) -> Result<(), String>;
    /// Opens the small window that sends the clipboard, like the tile does. Images need it: they
    /// may have to be converted, and then there may be a question.
    fn open_sender(&self) -> Result<(), String>;
    /// Looks at the app and the clipboard without reading it, so nobody is told.
    fn glance(&self) -> Glance;
    /// Reads the clipboard. Android tells the user.
    fn read_clipboard(&self) -> Result<Parcel, String>;
    /// Shows that something has arrived, with a button that puts it into the clipboard. Takes the
    /// place of the one before.
    fn offer(&self, notice: &Notice) -> Result<(), String>;
    /// Removes that notification.
    fn withdraw(&self);
    /// Keeps the app running and shows this all the time, or stops doing that. Android may not
    /// allow it before the app is in front again, and then it starts there.
    fn keep(&self, notice: Option<&Notice>) -> Result<(), String>;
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

/// How things are with the app and the clipboard at this moment. Times are in milliseconds.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Glance {
    /// The time of the phone.
    pub now: u64,
    /// Whether the user can see the app.
    pub is_visible: bool,
    /// Whether the user is using it. Only then, Android says something about the clipboard.
    pub is_focused: bool,
    /// Whether what is in the clipboard can be sent, if there is anything.
    pub clip: Option<Clip>,
    /// When that was copied.
    pub copied: Option<u64>,
    /// The mark, if rclinc has put it there.
    pub mark: Option<String>,
}

/// What Android lets the app do while it is not in front.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Background {
    /// Whether the app is kept running at the moment.
    pub kept: bool,
    /// Why not, if Android has refused it.
    pub problem: Option<String>,
    /// Whether the user has forbidden to work in the background.
    pub restricted: bool,
    /// Whether the app is excepted from saving power.
    pub unlimited: bool,
    /// How often Android thinks that the app is used.
    pub bucket: String,
}

/// How things are with the phone. Nothing here is for a report but what
/// [`check`](crate::check) takes from it.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default)]
pub struct Facts {
    /// The exact version of the system, only to notice that it is another one.
    pub build: String,
    /// What works in the background.
    pub background: Background,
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
