//! What goes into the model and what comes out of it.

use std::collections::BTreeMap;

use rclinc_client::{Request, Response, Topic};
use rclinc_core::{DeviceId, Direction};
use rclinc_update::{Problem as NoAnswer, Version};
use serde::{Deserialize, Serialize};

use crate::{
    phone::{Outcome, Permit, Phone},
    service::Loss,
    settings::{Change, LargeImages, Settings},
    text::{Language, Trouble},
    updates::Updates,
};

/// What the user can do. The page gets these together with the buttons and sends them back
/// without looking into them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Action {
    /// Show another part of the main window.
    Go(Tab),
    /// Bring the window to the front.
    Open,
    /// Leave a question or a message without doing anything.
    Dismiss,

    /// Go to a step of the first setup.
    Setup(Step),
    /// Use the name that was typed.
    TakeName,
    /// This is the first device.
    Found,
    /// Whether the other device is in another network.
    OtherNetwork(bool),
    /// Join with the code that was typed.
    Join,
    /// Join with the same code again.
    JoinAgain,
    /// Whether to start at login, still to be confirmed.
    PlanLogin(bool),
    /// Carry that out.
    TakeLogin,
    /// The first setup is over.
    Finish,

    /// Get a pairing code.
    Add,
    /// Leave the page with the code.
    EndAdding,
    /// Explain what it means to connect this computer to other devices than before.
    AskMove,
    /// Leave the devices so far, and join others with the code that was typed.
    Move,
    /// Ask whether to remove a device.
    AskRemove(DeviceId),
    /// Remove the device that was asked about.
    Remove(DeviceId),

    /// Put a recent copy into the clipboard again, named by the beginning of its hash.
    Copy(String),
    /// Show the text or the picture of a recent copy.
    Reveal(String),
    /// Only show some recent copies.
    Search,
    /// Ask whether to clear all recent copies.
    AskClear,
    /// Clear them, on all devices.
    Clear,

    /// Share nothing for some minutes, or until further notice.
    Pause(Option<u32>),
    /// Share again.
    Resume,

    /// Start the background service.
    StartService,
    /// Start it again.
    RestartService,
    /// Ask whether the background service of this app should take the place of another copy.
    AskReplace,
    /// Do that.
    Replace,
    /// Look for the reason of a problem.
    Check,
    /// Ask whether to remove the old copy of the extension for GNOME.
    AskRemoveExtension,
    /// Remove it. Which one that is, nobody can say here.
    RemoveExtension,
    /// Turn on the extension for GNOME. Asks before if that affects others.
    EnableExtension,
    /// Ask whether to log out.
    AskLogOut,
    /// Let the system ask once more, and then log out.
    LogOut,

    /// Change the language, or follow the system.
    SetLanguage(Option<Language>),
    /// Start at login or not.
    SetLogin(bool),
    /// Hide recent copies.
    SetHide(bool),
    /// Show notifications.
    SetNotify(bool),
    /// Share images as well.
    SetImages(bool),
    /// Which way copies travel.
    SetDirection(Direction),
    /// Use no public servers.
    SetLocalOnly(bool),
    /// Look for new versions once a day.
    SetCheckUpdates(bool),
    /// Stay connected while the app is not in front.
    SetKeep(bool),
    /// Send what is in the clipboard when the app is opened.
    SetSendOnOpen(bool),
    /// Get images at once where the traffic may cost money, or only on request.
    SetFetchOnMetered(bool),
    /// Decide what happens with images that are too large.
    SetLargeImages(LargeImages),
    /// Look for a new version now.
    CheckUpdate,
    /// Say nothing more about the new version there is.
    SkipUpdate,
    /// Ask whether to start over.
    AskStartOver,
    /// Start over on this computer.
    StartOver,

    /// Show the page with the newest version in the browser.
    Download,

    /// Scan a QR code.
    Scan,
    /// Join the device whose QR code was scanned, after reading the question about that.
    Accept,
    /// Send what is in the clipboard.
    SendClipboard,
    /// Let the system of a phone ask the user about this.
    Allow(Permit),
    /// Show what a phone allows this app.
    OpenSystem,

    /// Ask whether to quit.
    AskQuit,
    /// End the interface.
    Quit,
}

/// The parts of the main window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tab {
    /// Recent copies, and how things are.
    Recent,
    /// The devices.
    Devices,
    /// What has happened, and what is wrong.
    Check,
    /// The settings.
    Settings,
}

/// The steps of the first setup.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Step {
    /// What this is about.
    Welcome,
    /// The name of this device.
    Name,
    /// The first device or not.
    Kind,
    /// Entering a code.
    Join,
    /// Whether to start at login.
    Login,
    /// What the extension for GNOME still needs.
    Extension,
    /// How to go on.
    Done,
}

/// What is in the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Page {
    /// The main window.
    Tab(Tab),
    /// The first setup.
    Setup(Step),
    /// A pairing code for another device.
    Adding,
    /// Connecting this computer to other devices than before.
    Moving,
    /// Whether to join the device whose QR code was scanned.
    Accepting,
    /// Whether to remove a device.
    Removing(DeviceId),
    /// Whether to clear all recent copies.
    Clearing,
    /// Whether to start over.
    StartingOver,
    /// Whether to use the background service of this app instead of another copy.
    Replacing,
    /// Whether to remove the old copy of the extension for GNOME.
    RemovingExtension,
    /// Whether GNOME may run extensions again, all of them.
    AllowingExtensions,
    /// Whether to log out.
    LoggingOut,
    /// That closing the window does not end the program.
    Closing,
    /// Whether to end the program.
    Quitting,
}

/// What was typed, by the id of the field.
pub type Fields = BTreeMap<String, String>;

/// Something has happened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    /// The user did something.
    Act(Action, Fields),
    /// The user closed the window.
    Closed,
    /// Another one was started, and the user wants to see this one.
    Visited,
    /// There is a connection, and the background service will tell when something changes.
    Connected {
        /// How many events there were before that.
        events: u64,
        /// How it is run.
        seen: Seen,
    },
    /// There is no connection (any more).
    NoConnection(Loss, Seen),
    /// Something has changed.
    Changed(Topic),
    /// The answer to a request.
    Answered(Purpose, Result<Response, String>),
    /// Whether the background service could be started.
    Started(Result<(), Failure>),
    /// Whether starting at login could be changed.
    LoginChanged(Result<(), Failure>),
    /// Whether the background service of this app has taken the place of another copy.
    Replaced(Result<(), Failure>),
    /// The settings after a change, or why there was none.
    Saved(Change, Result<Settings, String>),
    /// What the check has found.
    Checked(Result<CheckReport, String>),
    /// Whether starting over has worked.
    StartedOver(Result<(), String>),
    /// How things are with the extension for GNOME. `None` if that could not be found out.
    Extension(Option<Extension>),
    /// Whether the old copy of it could be removed.
    ExtensionRemoved(Result<(), Failure>),
    /// Whether it could be turned on.
    ExtensionEnabled(Result<(), Failure>),
    /// Whether the system has shown its question about logging out.
    LogoutAsked(Result<(), Failure>),
    /// The newest version, if GitHub names one that makes sense.
    Newest(Result<Option<Version>, NoAnswer>),
    /// How things are with the phone. Comes whenever that may have changed.
    Phone(Phone),
    /// What the user has scanned. It can be anything.
    Scanned(String),
    /// The camera could not be used, and why.
    NotScanned(String),
    /// What has become of something that the user wanted to send.
    Sent(Outcome),
    /// The browser could not be opened, and why.
    NoBrowser(String),
    /// A notification could not be shown.
    NoteFailed {
        /// The first event it was about.
        event: u64,
    },
    /// Some time has passed.
    Tick,
}

/// How the background service is run.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Seen {
    /// Whether it is set up to start at login, if that is known.
    pub installed: Option<bool>,
    /// Which program starts at login, if that is known. For the one of this app, the same as
    /// [`Surroundings::program`].
    pub program: Option<String>,
    /// Whether the interface has started the one that is running.
    pub own: bool,
}

/// How things are with the extension that the clipboard needs on GNOME with Wayland. The paths
/// are only for the user to read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Extension {
    /// The right one is in use.
    Works,
    /// The right one is installed, but GNOME only notices that at the next login.
    NeedsLogin {
        /// Where it is.
        path: String,
    },
    /// An old copy in the home directory is used instead of the new one.
    Covered {
        /// The old copy.
        path: String,
        /// Why it is not removed, if that is so.
        obstacle: Option<String>,
    },
    /// The right one is there, but turned off.
    Off {
        /// Where it is.
        path: String,
        /// Whether all extensions of the user are turned off.
        all: bool,
    },
    /// There is none, or only one that is too old.
    Missing {
        /// The one that is too old.
        old: Option<String>,
    },
    /// It is turned on, but does not work.
    Fails {
        /// Where it is.
        path: String,
        /// What GNOME says.
        reason: String,
    },
}

/// Something did not work.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    /// What to tell the user.
    pub trouble: Trouble,
    /// What the system said.
    pub details: String,
}

/// What `rclinc doctor` says.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CheckReport {
    /// All findings.
    pub checks: Vec<Check>,
    /// The same without names and addresses.
    pub redacted: String,
}

/// A finding of `rclinc doctor`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Check {
    /// What was looked at.
    pub check: String,
    /// "ok", "warn" or "fail".
    pub level: String,
    /// What was found.
    pub text: String,
    /// What to do about it.
    pub advice: Option<String>,
}

/// Something to do. The model waits for no result, but is told about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    /// Try to connect, after a moment if `later`.
    Connect {
        /// Whether to wait a second before.
        later: bool,
    },
    /// Ask the background service something and return the answer with the purpose.
    Ask(Purpose, Request),
    /// Start the background service in one way or the other.
    Start(Owner),
    /// Start the running one again.
    Restart(Owner),
    /// Start at login, or not any more.
    SetLogin(bool),
    /// Start the background service of this app at login instead of another copy.
    Replace,
    /// Write a setting to `config.toml`.
    Save(Change),
    /// Run `rclinc doctor`.
    Check,
    /// Find out how things are with the extension for GNOME.
    LookAtExtension,
    /// Remove the old copy of it. This does not say which one, so nobody can choose another.
    RemoveExtension,
    /// Turn it on.
    EnableExtension,
    /// Let the system ask whether to log out.
    LogOut,
    /// Run `rclinc reset`.
    StartOver,
    /// Show a notification.
    Notify {
        /// Short and without anything that others can choose.
        title: String,
        /// The rest.
        body: String,
        /// The first event it is about.
        event: u64,
    },
    /// Let the background service show notifications from this event on.
    LetNotify {
        /// The first event that nobody has been told about.
        event: u64,
    },
    /// Bring the window to the front.
    ShowWindow,
    /// Hide the window.
    HideWindow,
    /// Ask GitHub for the newest version.
    FindUpdate,
    /// Keep what is known about new versions.
    RememberUpdates(Updates),
    /// Show the page with the newest version in the browser. The address is not part of this,
    /// so nobody can choose another one.
    OpenDownloads,
    /// Let the system of a phone ask the user about this.
    AskPermit(Permit),
    /// Let the user scan a QR code. The answer is [`Input::Scanned`], [`Input::NotScanned`] or
    /// nothing, if the user has changed their mind.
    Scan {
        /// What to do, shown above what the camera sees.
        hint: String,
        /// On the button that leads back.
        cancel: String,
    },
    /// Show what a phone allows this app.
    OpenSystem,
    /// Read what is in the clipboard and send it. The answer is [`Input::Sent`].
    SendClipboard,
    /// Do not explain again that closing the window does not end the program.
    RememberClosing,
    /// End the program, and the background service if the interface has started it.
    Quit,
}

/// Who keeps the background service running.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Owner {
    /// The interface. It ends together with it.
    Interface,
    /// The system, from login to logout.
    System,
    /// Somebody else, such as a terminal.
    #[default]
    Other,
}

/// Why something was asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Purpose {
    /// To know how things are.
    Refresh,
    /// To put a recent copy into the clipboard.
    Copy,
    /// To show a recent copy, named by the beginning of its hash.
    Reveal(String),
    /// To show what an image looks like, named in the same way.
    Thumbnail(String),
    /// To clear all recent copies.
    Clear,
    /// To pause or go on.
    Pause,
    /// To set up the first device.
    Found,
    /// To get a pairing code.
    Code,
    /// To draw the code for phones, which needs addresses of this device.
    Addresses,
    /// To know what has become of the code.
    CodeState,
    /// To make the code void.
    EndCode,
    /// To join the other devices.
    Join,
    /// To know why joining has failed.
    JoinProblem,
    /// To remove a device.
    Remove(DeviceId),
    /// To know which program the background service is.
    Program,
}

/// The kind of system, for the few texts that depend on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    /// macOS.
    Mac,
    /// Windows.
    Windows,
    /// Linux and similar systems.
    Linux,
    /// A phone or a tablet with Android.
    Android,
}

/// What does not change while the interface is running.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Surroundings {
    /// The kind of system.
    pub platform: Platform,
    /// The language of the system.
    pub language: Language,
    /// The name of the computer, as a proposal.
    pub computer: String,
    /// The version of the interface.
    pub version: String,
    /// Where the background service of this app is, if there is one.
    pub program: Option<String>,
    /// Whether that will still be there after the next login.
    pub lasting: bool,
    /// Whether the window is there from the beginning.
    pub is_open: bool,
    /// Whether the user has been told that closing the window does not end the program.
    pub knows_closing: bool,
    /// Whether rclinc has never run on this computer. The system may ask something when the
    /// background service starts for the first time, and the first page explains that before.
    pub is_new: bool,
    /// Whether the app was opened from a disk image, or from where macOS runs an app that
    /// nobody has moved since it was downloaded.
    pub in_image: bool,
    /// Whether the clipboard needs an extension: on GNOME with Wayland.
    pub needs_extension: bool,
    /// What was known about new versions when the interface ended the last time.
    pub updates: Updates,
}
