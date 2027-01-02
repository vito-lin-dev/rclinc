//! User settings from `config.toml`.

use std::net::SocketAddr;

use anyhow::{Context, bail};
use rclinc_clipboard::{
    BackendKind, BackendOptions,
    notify::{self, Notifier},
};
use rclinc_core::Direction;
use rclinc_net::{NetConfig, RelayChoice, RelayUrl};
use serde::Deserialize;

/// All settings. Everything has a default, unknown names are errors.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// `[clipboard]`
    pub clipboard: ClipboardConfig,
    /// `[discovery]`
    pub discovery: DiscoveryConfig,
    /// `[gui]`
    pub gui: GuiConfig,
    /// `[mobile]`
    pub mobile: MobileConfig,
    /// `[network]`
    pub network: NetworkConfig,
    /// `[notify]`
    pub notify: NotifyConfig,
    /// `[relay]`
    pub relay: RelayConfig,
    /// `[sync]`
    pub sync: SyncConfig,
    /// `[windows]`
    pub windows: WindowsConfig,
}

/// Settings of the local clipboard.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ClipboardConfig {
    /// Which backend to use; chosen by platform and desktop if absent.
    pub backend: BackendChoice,
}

/// Selection of a clipboard backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(from = "BackendName")]
pub struct BackendChoice(pub Option<BackendKind>);

/// How the choice is written in the file.
#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
enum BackendName {
    Auto,
    None,
    X11,
    DataControl,
    Gnome,
    Windows,
    Macos,
}

impl From<BackendName> for BackendChoice {
    fn from(name: BackendName) -> Self {
        Self(match name {
            BackendName::Auto => None,
            BackendName::None => Some(BackendKind::None),
            BackendName::X11 => Some(BackendKind::X11),
            BackendName::DataControl => Some(BackendKind::DataControl),
            BackendName::Gnome => Some(BackendKind::Gnome),
            BackendName::Windows => Some(BackendKind::Windows),
            BackendName::Macos => Some(BackendKind::Macos),
        })
    }
}

/// How devices find each other.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DiscoveryConfig {
    /// Look for devices on the local network, which also works offline.
    pub mdns: bool,
    /// Publish and look up addresses through iroh's public DNS service.
    pub dns: bool,
}

impl Default for DiscoveryConfig {
    fn default() -> Self {
        Self {
            mdns: true,
            dns: true,
        }
    }
}

/// Settings of the graphical interface. The daemon only checks them.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct GuiConfig {
    /// The language, if it should not be that of the system.
    pub language: Option<GuiLanguage>,
    /// Show texts of the history only on request.
    pub hide_previews: bool,
    /// What `relay.urls` was before the interface turned relays off.
    pub own_relays: Vec<String>,
    /// Look for new versions once a day.
    pub check_updates: bool,
}

impl Default for GuiConfig {
    fn default() -> Self {
        Self {
            language: None,
            hide_previews: false,
            own_relays: Vec::new(),
            check_updates: true,
        }
    }
}

/// What a phone does with images that are too large.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum LargeImages {
    /// The user is asked each time.
    #[default]
    Ask,
    /// A smaller copy is sent.
    Shrink,
    /// Nothing is sent.
    Refuse,
}

/// Settings that only mean something on a phone. Everywhere else they are only checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MobileConfig {
    /// Stay connected while the app is not in front.
    pub keep_connected: bool,
    /// Send what is in the clipboard when the app is opened.
    pub send_on_open: bool,
    /// Get images at once where the traffic may cost money.
    pub fetch_on_metered: bool,
    /// What happens with images that are larger than rclinc shares.
    pub large_images: LargeImages,
}

/// A language of the graphical interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum GuiLanguage {
    /// English.
    #[serde(rename = "en")]
    English,
    /// Traditional Chinese.
    #[serde(rename = "zh-TW")]
    TraditionalChinese,
}

/// Where to listen.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NetworkConfig {
    /// Listen only on this address, for example with a fixed port that a
    /// firewall lets through. By default all interfaces and a random port.
    pub bind: Option<SocketAddr>,
}

/// Notifications on the desktop.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NotifyConfig {
    /// Whether to tell the user about changes to the group.
    pub enabled: bool,
}

impl Default for NotifyConfig {
    fn default() -> Self {
        Self { enabled: true }
    }
}

/// What to use when no direct connection is possible.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RelayConfig {
    /// Which relays to use.
    pub mode: RelayMode,
    /// Addresses of the relays in custom mode.
    pub urls: Vec<String>,
}

/// Which relays to use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RelayMode {
    /// The public relays run by number 0.
    #[default]
    Default,
    /// None.
    Disabled,
    /// The ones listed in `urls`.
    Custom,
}

/// What to synchronise.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SyncConfig {
    /// Which way texts and images travel.
    pub direction: Direction,
    /// Whether to synchronise images as well.
    pub images: bool,
}

impl Default for SyncConfig {
    fn default() -> Self {
        Self {
            direction: Direction::default(),
            images: true,
        }
    }
}

/// Settings that only matter on Windows.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WindowsConfig {
    /// Keep texts from other devices out of the Windows clipboard history.
    pub exclude_from_history: bool,
}

/// Checks the address of a relay. Without TLS, anybody on the way could see which
/// devices use it.
fn relay_url(text: &str) -> anyhow::Result<RelayUrl> {
    let url: RelayUrl = text
        .parse()
        .with_context(|| format!("bad address in relay.urls: {text:?}"))?;
    if url.scheme() != "https" {
        bail!("bad address in relay.urls: {text:?} does not start with https://");
    }
    Ok(url)
}

impl Config {
    /// Parses the content of a configuration file.
    pub fn parse(text: &str) -> Result<Self, toml::de::Error> {
        toml::from_str(text)
    }

    /// The part that concerns the network.
    pub fn network(&self) -> anyhow::Result<NetConfig> {
        let relay = match (self.relay.mode, self.relay.urls.as_slice()) {
            (RelayMode::Default, []) => RelayChoice::Default,
            (RelayMode::Disabled, []) => RelayChoice::Disabled,
            (RelayMode::Custom, []) => bail!("relay.mode is \"custom\" but relay.urls is empty"),
            (RelayMode::Custom, urls) => RelayChoice::Custom(
                urls.iter()
                    .map(|url| relay_url(url))
                    .collect::<anyhow::Result<_>>()?,
            ),
            (_, _) => bail!("relay.urls needs relay.mode = \"custom\""),
        };
        Ok(NetConfig {
            mdns: self.discovery.mdns,
            dns: self.discovery.dns,
            relay,
            bind: self.network.bind,
            ..NetConfig::default()
        })
    }

    /// How to notify the user.
    pub fn notifier(&self) -> Box<dyn Notifier> {
        if self.notify.enabled {
            notify::open()
        } else {
            notify::disabled()
        }
    }

    /// The part that concerns the clipboard backend.
    pub fn backend_options(&self) -> BackendOptions {
        BackendOptions {
            kind: self.clipboard.backend.0,
            exclude_from_windows_history: self.windows.exclude_from_history,
            images: self.sync.images,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_file_means_defaults() {
        assert_eq!(Config::parse("").unwrap(), Config::default());
    }

    #[test]
    fn clipboard_settings_reach_the_backend() {
        let options = |text: &str| Config::parse(text).unwrap().backend_options();
        assert_eq!(options("[clipboard]\nbackend = \"auto\""), options(""));
        assert_eq!(options("").kind, None);
        assert!(!options("").exclude_from_windows_history);
        for (name, kind) in [
            ("none", BackendKind::None),
            ("x11", BackendKind::X11),
            ("data-control", BackendKind::DataControl),
            ("gnome", BackendKind::Gnome),
            ("windows", BackendKind::Windows),
            ("macos", BackendKind::Macos),
        ] {
            let text = format!("[clipboard]\nbackend = \"{name}\"");
            assert_eq!(options(&text).kind, Some(kind));
        }
        assert!(options("[windows]\nexclude_from_history = true").exclude_from_windows_history);
    }

    #[test]
    fn notifications_are_on_unless_turned_off() {
        assert!(Config::parse("").unwrap().notify.enabled);
        let config = Config::parse("notify.enabled = false").unwrap();
        assert_eq!(config.notifier().status(), notify::NotifyStatus::Off);
        assert!(Config::parse("notify.enabled = 1").is_err());
    }

    #[test]
    fn the_settings_of_the_graphical_interface_are_accepted() {
        let gui = Config::parse("[gui]\nlanguage = \"zh-TW\"\nhide_previews = true");
        let gui = gui.unwrap().gui;
        assert_eq!(gui.language, Some(GuiLanguage::TraditionalChinese));
        assert!(gui.hide_previews && !Config::default().gui.hide_previews);
        assert!(gui.check_updates);
        let gui = Config::parse("[gui]\ncheck_updates = false").unwrap().gui;
        assert!(!gui.check_updates);
        assert!(Config::parse("[gui]\ncheck_updates = 1").is_err());
    }

    #[test]
    fn the_direction_has_three_values() {
        let direction = |text: &str| Config::parse(text).map(|config| config.sync.direction);
        assert_eq!(direction("").unwrap(), Direction::Both);
        for (name, expected) in [
            ("both", Direction::Both),
            ("send-only", Direction::SendOnly),
            ("receive-only", Direction::ReceiveOnly),
        ] {
            let text = format!("[sync]\ndirection = \"{name}\"");
            assert_eq!(direction(&text).unwrap(), expected);
        }
        assert!(direction("sync.direction = \"none\"").is_err());
        assert!(direction("sync.paused = true").is_err());
    }

    #[test]
    fn images_are_synchronised_unless_turned_off() {
        let config = Config::parse("sync.direction = \"send-only\"").unwrap();
        assert!(config.sync.images && config.backend_options().images);
        let config = Config::parse("[sync]\nimages = false").unwrap();
        assert!(!config.sync.images && !config.backend_options().images);
        assert_eq!(config.sync.direction, Direction::Both);
        assert!(Config::parse("sync.images = 1").is_err());
    }

    #[test]
    fn network_settings_reach_the_endpoint() {
        let network = |text: &str| Config::parse(text).unwrap().network();
        let defaults = network("").unwrap();
        assert!(defaults.mdns && defaults.dns);
        assert_eq!(defaults.relay, RelayChoice::Default);
        assert_eq!(defaults.bind, None);

        let offline = "[discovery]\ndns = false\n[relay]\nmode = \"disabled\"";
        let offline = network(offline).unwrap();
        assert!(offline.mdns && !offline.dns);
        assert_eq!(offline.relay, RelayChoice::Disabled);

        let no_mdns = network("[discovery]\nmdns = false").unwrap();
        assert!(!no_mdns.mdns && no_mdns.dns);

        let urls = "urls = [\"https://relay.example\"]";
        let custom = network(&format!("[relay]\nmode = \"custom\"\n{urls}")).unwrap();
        let expected = vec!["https://relay.example".parse().unwrap()];
        assert_eq!(custom.relay, RelayChoice::Custom(expected));

        let bound = network("[network]\nbind = \"127.0.0.1:7000\"").unwrap();
        assert_eq!(bound.bind, Some(([127, 0, 0, 1], 7000).into()));

        assert!(network(&format!("[relay]\n{urls}")).is_err());
        assert!(network("[relay]\nmode = \"custom\"").is_err());
    }

    /// What the interface writes has to let the daemon start.
    #[test]
    fn the_settings_of_the_interface_are_valid() {
        use rclinc_ui_model::{Change, Language, Settings};

        let relays = "[relay]\nmode = \"custom\"\nurls = [\"https://relay.example/\"]\n";
        for before in ["", "[relay]\nmode = \"default\"\nurls = []\n", relays] {
            let mut text = before.to_owned();
            let original = Config::parse(before).unwrap().network().unwrap();
            for change in [
                Change::Language(Some(Language::Chinese)),
                Change::Language(Some(Language::English)),
                Change::Language(None),
                Change::HidePreviews(true),
                Change::Notify(false),
                Change::Direction(Direction::SendOnly),
                Change::Direction(Direction::ReceiveOnly),
                Change::Direction(Direction::Both),
                Change::LocalOnly(true),
                // As if it was pressed twice.
                Change::LocalOnly(true),
            ] {
                text = Settings::change(&text, change).unwrap();
                Config::parse(&text).unwrap().network().unwrap();
            }
            let local = Config::parse(&text).unwrap().network().unwrap();
            assert_eq!((local.dns, local.relay), (false, RelayChoice::Disabled));
            text = Settings::change(&text, Change::LocalOnly(false)).unwrap();
            let network = Config::parse(&text).unwrap().network().unwrap();
            assert_eq!((network.dns, network.relay), (true, original.relay));
        }
    }

    #[test]
    fn unusable_relay_settings_say_what_is_wrong() {
        let problem = |lines: &str| {
            let config = Config::parse(&format!("[relay]\n{lines}")).unwrap();
            format!("{:#}", config.network().unwrap_err())
        };
        let custom = |urls: &str| problem(&format!("mode = \"custom\"\nurls = [{urls}]"));
        assert!(custom("").contains("relay.urls is empty"));
        for bad in [
            "::",
            "relay.example",
            "",
            "http://relay.example",
            "ftp://relay.example",
        ] {
            // One good address does not make up for a bad one.
            let error = custom(&format!("\"https://relay.example\", \"{bad}\""));
            assert!(error.contains(&format!("relay.urls: {bad:?}")), "{error}");
        }
        for mode in ["default", "disabled"] {
            let error = problem(&format!(
                "mode = \"{mode}\"\nurls = [\"https://a.example\"]"
            ));
            assert!(error.contains("needs relay.mode"), "{error}");
        }
    }

    #[test]
    fn mistakes_are_reported() {
        for mistake in [
            "[clipbord]",
            "[network]\nbind = \"localhost\"",
            "[clipboard]\nbackend = \"x12\"",
            "[windows]\nx = 1",
            "[gui]\nlanguage = \"fr\"",
        ] {
            assert!(Config::parse(mistake).is_err(), "{mistake}");
        }
    }
}
