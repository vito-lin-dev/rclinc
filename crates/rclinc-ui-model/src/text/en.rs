//! English.

use super::{Text, Trouble};

pub(super) fn text(text: Text) -> &'static str {
    match text {
        // Everywhere
        Text::Back => "Back",
        Text::Cancel => "Cancel",
        Text::Next => "Next",
        Text::TryAgain => "Try again",
        Text::Dismiss => "OK",
        Text::Details => "Technical details",
        Text::Working => "One moment…",
        Text::ThisComputer => "This computer",
        Text::Download => "Go to the download page",
        Text::Seconds => "{count} s",
        Text::MinuteOne => "1 minute",
        Text::Minutes => "{count} minutes",
        Text::Hours => "{hours} h {minutes} min",
        // The parts of the main window
        Text::TabRecent => "Recent",
        Text::TabDevices => "Devices",
        Text::TabCheck => "Check",
        Text::TabSettings => "Settings",
        // First setup
        Text::WelcomeTitle => "Welcome to rclinc",
        Text::WelcomeWhat => {
            "Copy a text or an image on one computer and paste it on another. rclinc shares what you copy between your own computers."
        }
        Text::WelcomePrivacy => {
            "What you copy only goes to your own devices, and it is encrypted on the way. No account is needed. By default, public servers help devices in different networks find each other. They can see the ID and IP address of your devices, but not what you copy."
        }
        Text::WelcomeUpdates => {
            "Once a day, rclinc looks on github.com whether there is a new version. You can turn this off in the settings."
        }
        Text::WelcomeQuestions => "Your system may ask something",
        Text::QuestionsMac => {
            "macOS may ask whether rclinc may find devices on your local network, and whether it may accept incoming network connections. Choose \"Allow\" both times. Otherwise your devices may not find each other."
        }
        Text::QuestionsWindows => {
            "Windows may ask: \"Do you want to allow public and private networks to access this app?\" Choose \"Show more\", select only \"Private networks\", then choose \"Allow\". Otherwise your devices may not find each other. If Windows treats your network at home or at work as public, change it to private in the network settings of Windows."
        }
        Text::QuestionsLinux => {
            "If this computer uses a firewall, it may have to let rclinc through before your devices find each other."
        }
        Text::QuestionsAndroid => {
            "Android may ask whether rclinc may find devices nearby and show notifications. rclinc explains the reason before each question. Without permission, your devices can still connect over the internet."
        }
        Text::WelcomeBegin => "Set up rclinc",
        Text::NameTitle => "Name this computer",
        Text::NameLabel => "Name of this computer",
        Text::NameHint => "Your other devices show this name. It cannot be changed later.",
        Text::KindTitle => "Is this your first device?",
        Text::KindHint => {
            "If you have set up rclinc on another computer already, connect this one to it."
        }
        Text::KindFirst => "Yes, this is the first one",
        Text::KindJoin => "No, connect to my other devices",
        Text::KindLater => "You can change this later under \"Devices\".",
        Text::JoinTitle => "Connect to your devices",
        Text::JoinHow => {
            "On a computer where rclinc is set up already, open \"Devices\" and choose \"Add a device\". Then enter the six digits shown there."
        }
        Text::CodeLabel => "Pairing code",
        Text::JoinOther => "The other computer is in another network",
        Text::JoinOtherHow => {
            "The other computer shows a long ID below the pairing code. Enter it here. The easiest way is to send it to yourself in a message."
        }
        Text::IdLabel => "ID of the other computer",
        Text::JoinStart => "Connect",
        Text::JoinRunning => "Connecting to your devices. This can take up to a minute.",
        Text::LoginTitle => "Start by itself",
        Text::LoginWhat => {
            "rclinc can start whenever you log in to this computer. Then your devices stay connected without you having to think of it."
        }
        Text::LoginSwitch => "Start when I log in",
        Text::ExtensionTitle => "One more step for GNOME",
        Text::ExtensionWhat => {
            "On this desktop, rclinc can only notice what you copy with the help of an extension for GNOME, which comes with the installer."
        }
        Text::DoneTitle => "Everything is set up",
        Text::DoneMac => {
            "The icon of rclinc is in the menu bar at the top of the screen. There you can open this window, pause, or quit."
        }
        Text::DoneWindows => {
            "The icon of rclinc is at the right end of the taskbar, perhaps behind the arrow. There you can open this window, pause, or quit."
        }
        Text::DoneLinux => {
            "If your desktop shows icons of running apps, you find that of rclinc there. If not, open rclinc from the list of apps again whenever you need this window."
        }
        Text::DoneAndroid => {
            "As long as rclinc is open, what you copy on your other devices can be pasted here. Android does not let any app notice what you copy, so sending from here always takes a tap."
        }
        Text::DoneStart => "Start using rclinc",
        // Adding a device
        Text::AddTitle => "Add a device",
        Text::AddHow => {
            "Open rclinc on the new computer, choose \"No, connect to my other devices\", and enter this code:"
        }
        Text::AddExpires => "The code is valid for another {time}. It works only once.",
        Text::AddOther => "The new computer is in another network",
        Text::AddOtherHow => {
            "On the new computer, also turn on \"The other computer is in another network\", and enter this ID there:"
        }
        Text::AddDone => "{name} is one of your devices now.",
        Text::AddAnother => "Add another device",
        Text::AddNewCode => "Get a new code",
        Text::AddLater => "Do this later",
        Text::AddFinish => "Done",
        Text::AddSetUp => {
            "If rclinc is set up on that computer already, open \"Devices\" there and choose \"Connect this computer to my other devices\"."
        }
        // The same with a QR code
        Text::AddScan => "A phone or a tablet can scan this instead:",
        Text::ScanLabel => "QR code for connecting another device",
        Text::ScanHow => {
            "On a device where rclinc is set up already, open \"Devices\" and choose \"Add a device\". Then scan the QR code shown there."
        }
        Text::ScanStart => "Scan the QR code",
        Text::ScanAgain => "Scan again",
        Text::AcceptTitle => "Connect to this device?",
        Text::AcceptWhat => {
            "Make sure that you have scanned the QR code on the screen of your own device. This code has to be shown there as well:"
        }
        Text::AcceptWarning => {
            "If you connect to the device of somebody else, you hand over what you copy."
        }
        Text::AcceptLeaves => "This device then leaves the ones it is connected to now.",
        // Connecting to other devices than before
        Text::MoveStart => "Connect this computer to my other devices",
        Text::MoveTitle => "Connect to my other devices",
        Text::MoveWhat => {
            "Only this computer moves. It gets a new ID, and its recent copies are cleared. Its name and the settings stay."
        }
        Text::MoveRemoved => {
            "The ID this computer had has been removed and cannot be used again. It gets a new one, and its recent copies are cleared. Its name and the settings stay."
        }
        Text::MoveOthers => {
            "These devices do not come along, and no longer share anything with this computer:"
        }
        Text::MoveHint => {
            "If it is the other computer that has no other devices, it is easier to do this there: choose \"Add a device\" here, and enter the code on that computer."
        }
        Text::MoveHow => {
            "On the computer you want to connect to, open \"Devices\" and choose \"Add a device\". Then enter the six digits shown there."
        }
        Text::MoveConfirm => "Leave and connect",
        Text::MoveRunning => {
            "Getting a new ID, then connecting to your other devices. This can take up to a minute."
        }
        Text::MoveLeft => {
            "This computer has left the devices it had, but is not connected to the others yet. Get a new code on the other computer and try again."
        }
        Text::MoveFirst => "Start with this computer",
        Text::MoveDone => "Connected to your other devices.",
        // The state in one sentence
        Text::StateStarting => "rclinc is starting",
        Text::StateReconnecting => "Connecting to the background service again",
        Text::StateSetUp => "rclinc is not set up yet",
        Text::StateJoining => "Connecting to your devices",
        Text::StateJoiningHint => {
            "The computer that showed the code has to stay turned on for this."
        }
        Text::StateOne => "Connected to 1 device",
        Text::StateMany => "Connected to {count} devices",
        Text::StateNobody => "No other device is online",
        Text::StateNobodyHint => {
            "Your devices connect by themselves as soon as another one is turned on."
        }
        Text::StateAlone => "This is your only device so far",
        Text::StateAloneHint => "Add another computer to share what you copy.",
        Text::StatePaused => "Paused until you resume",
        Text::StatePausedFor => "Paused, {time} left",
        Text::StatePausedHint => "What you copy is not shared, and nothing arrives.",
        Text::StateOnlySends => "This computer only sends. You can change that in the settings.",
        Text::StateOnlyReceives => {
            "This computer only receives. You can change that in the settings."
        }
        Text::PauseLabel => "Pause",
        Text::PauseFive => "5 minutes",
        Text::PauseHour => "1 hour",
        Text::PauseOpen => "Until I resume",
        Text::Resume => "Resume",
        // Recent copies
        Text::RecentTitle => "Recent copies",
        Text::RecentHint => "Choose one to copy it again.",
        Text::RecentEmpty => "What you copy from now on appears here.",
        Text::RecentNoMatch => "Nothing here matches your search.",
        Text::RecentSearch => "Search",
        Text::ClearAll => "Clear all",
        Text::ClearTitle => "Clear all recent copies?",
        Text::ClearWhat => "They are cleared on all your devices.",
        Text::ClearLater => {
            "Devices that are offline now clear them as soon as they are connected again."
        }
        Text::ClearNot => {
            "What is in the clipboard of each computer at the moment stays there. It can still be pasted."
        }
        Text::ClearFinal => "This cannot be undone.",
        Text::ClearDone => "All recent copies are cleared.",
        Text::EntryDetail => "{device}, {size}",
        Text::EntryAgain => "Copy again: {text}",
        Text::EntryHidden => "Hidden text",
        Text::EntryShow => "Show",
        Text::EntryImage => "Image, {width} × {height}",
        Text::EntryArriving => "On its way: {percent}%",
        Text::EntryElsewhere => "Click to get it",
        Text::EntryNowhere => "This image is no longer available",
        Text::SizeOne => "1 byte",
        Text::SizeBytes => "{count} bytes",
        Text::SizeKilobytes => "{count} KB",
        Text::SizeMegabytes => "{count} MB",
        Text::EntryCopied => "Copied. You can paste it now.",
        Text::EntryComing => "The image is on its way. You can paste it as soon as it is here.",
        Text::NotSharedOne => {
            "1 copy was not shared, because it was marked as confidential or is too large."
        }
        Text::NotSharedMany => {
            "{count} copies were not shared, because they were marked as confidential or are too large."
        }
        // Devices
        Text::DevicesTitle => "Your devices",
        Text::DeviceNear => "Connected directly, in the same network",
        Text::DeviceFar => "Connected directly, over the internet",
        Text::DeviceDirect => "Connected directly",
        Text::DeviceRelay => "Connected through a relay server",
        Text::DeviceOnline => "Connected",
        Text::DeviceOffline => "Not connected",
        Text::DeviceOtherVersion => {
            "This device uses a different version of rclinc. Update all your devices to the newest version."
        }
        Text::DeviceOtherProgram => {
            "If the version is the same, another program answers at the address that was set for this device."
        }
        Text::DeviceNoImages => "This device has an older version of rclinc and gets no images.",
        Text::DeviceImagesOff => "Images are turned off on this device.",
        Text::DeviceMore => "More about {name}",
        Text::DevicePhone => "Phone",
        Text::DeviceTablet => "Tablet",
        Text::DeviceVersion => "Version: {version}",
        Text::DeviceId => "ID: {id}",
        Text::DeviceFirst => "This was the first device.",
        Text::DeviceAddedBy => "Added by {device}",
        Text::DeviceAddedByRemoved => "Added by {device}, which has been removed since",
        Text::DeviceRemove => "Remove",
        Text::DeviceRemoveName => "Remove {name}",
        Text::RemoveTitle => "Remove this device?",
        Text::RemoveWhat => {
            "{device} will no longer get what you copy, on any of your devices. To use it again, it has to start over."
        }
        Text::RemoveFinal => "This cannot be undone.",
        Text::RemoveDone => "{name} has been removed.",
        // Security events
        Text::EventsTitle => "Recent security events",
        Text::EventsEmpty => "Nothing has happened since rclinc started.",
        Text::EventAdded => "{device} was added by {by}.",
        Text::EventAddedByRemoved => {
            "{device} was added by {by}, which has been removed. If you do not know this device, remove it."
        }
        Text::EventRemoved => "{device} was removed by {by}.",
        Text::EventThisAdded => "This computer is now one of your devices.",
        Text::EventThisRemoved => "This computer was removed by another device.",
        Text::EventStranger => {
            "{device} is not one of your devices. It tried to connect and was refused."
        }
        Text::EventPairingFailed => "Adding {device} failed. The pairing code is no longer valid.",
        Text::EventWrongCode => {
            "{device} entered a wrong pairing code. The code is no longer valid."
        }
        Text::EventJoinFailed => "Connecting to your devices through {device} failed.",
        Text::EventWrongDevice => {
            "Another device answers at the address that was set for {device}."
        }
        Text::EventOtherVersion => {
            "{device} uses a different version of rclinc. Update all your devices to the newest version."
        }
        Text::EventNewerVersion => {
            "{device} uses a newer version of rclinc. Update all your devices to the newest version."
        }
        Text::EventMisbehaved => "{device} sent something that makes no sense. It was ignored.",
        Text::EventExhausted => {
            "This computer cannot share anything any more. Start over on this computer."
        }
        Text::EventLargeImage => "The image is too large. It stays on this computer.",
        Text::EventNoImage => "No other device could send the image. You can try again.",
        Text::AgoNow => "just now",
        Text::AgoMinutes => "{count} min ago",
        Text::AgoHours => "{count} h ago",
        Text::AgoDays => "{count} d ago",
        // Notifications of the system
        Text::NoticeAdded => "New device",
        Text::NoticeAddedByRemoved => "Warning: a removed device added another one",
        Text::NoticeRemoved => "A device was removed",
        Text::NoticeThisRemoved => "This computer was removed",
        Text::NoticeThisRemovedBody => "Another device removed it. Nothing is shared any more.",
        Text::NoticePairingFailed => "A device could not be added",
        Text::NoticeOtherVersion => "A device uses a different version of rclinc",
        Text::NoticeUpdate => "There is a new version of rclinc",
        Text::NoticeUpdateBody => "Version {version} is available. Open rclinc to download it.",
        Text::NoticeMore => "More has happened",
        Text::NoticeMoreOne => "1 more event. You find it in rclinc under \"Check\".",
        Text::NoticeMoreMany => "{count} more events. You find them in rclinc under \"Check\".",
        Text::NoticeClosed => "rclinc is still running",
        Text::NoticeClosedBody => {
            "Only the window is closed. To open it again, use the icon of rclinc or start rclinc again."
        }
        // Finding out what is wrong
        Text::CheckTitle => "Is everything all right?",
        Text::CheckWhat => {
            "rclinc looks for the reason if something does not work. This changes nothing."
        }
        Text::CheckRun => "Check now",
        Text::CheckRunning => "Checking…",
        Text::CheckFine => "Everything is all right",
        Text::CheckOne => "1 thing needs your attention",
        Text::CheckMany => "{count} things need your attention",
        Text::CheckReport => "Report without names and addresses, to ask others for help",
        Text::CheckOwnCopy => "The background service of this app is in use.",
        Text::CheckOtherCopy => {
            "Another copy of rclinc on this computer is in use. This app works with it and does not install a second one."
        }
        Text::CheckVersionGood => "This app and the background service fit together.",
        Text::CheckVersionBad => {
            "This app and the background service are different versions. Restart the background service."
        }
        Text::CheckVersionCopy => {
            "This app and the copy of rclinc that was installed separately are different versions. Update that copy, or use the version in this app instead."
        }
        Text::CheckVersionManual => {
            "This app and the running rclinc are different versions, and that one was started in another way. End it, then start the background service here."
        }
        Text::CheckServiceGood => "The background service is running.",
        Text::CheckServiceManual => {
            "The background service is running, but does not start by itself. You can change that in the settings."
        }
        Text::CheckServiceBad => {
            "The background service is not running. Start it on the page \"Recent\"."
        }
        Text::CheckKeyGood => "The secret key of this computer is protected.",
        Text::CheckKeyBad => {
            "Something is wrong with the secret key of this computer. If that is not from a backup you just restored, start over on this computer."
        }
        Text::CheckControlGood => "Only you can control rclinc on this computer.",
        Text::CheckControlBad => {
            "Others may be able to control rclinc on this computer. Restart the computer."
        }
        Text::CheckSettingsGood => "The settings are fine.",
        Text::CheckSettingsBad => {
            "The settings have a mistake or are not in use yet. Restart the computer. If that does not help, look at the details."
        }
        Text::CheckClipboardGood => "rclinc can read and write what you copy.",
        Text::CheckClipboardBad => {
            "rclinc cannot use the clipboard properly. The details tell what is missing."
        }
        Text::CheckExtensionGood => "The extension for GNOME works.",
        Text::CheckExtensionBad => {
            "The extension for GNOME is missing, turned off, or another version. Install the one that belongs to this app, then log out and in again."
        }
        Text::CheckSyncGood => "Copies are sent and received.",
        Text::CheckSyncBad => {
            "Copies are not shared in both directions right now, because of a pause or the settings."
        }
        Text::CheckNetworkGood => "This computer is connected to a network.",
        Text::CheckNetworkBad => {
            "This computer has no network, or the relay server cannot be reached. Devices in the same network may still find each other."
        }
        Text::CheckLookupGood => "Your devices can find this computer from other networks.",
        Text::CheckLookupOff => "Finding this computer from other networks is turned off.",
        Text::CheckLookupUnknown => {
            "It is not known yet whether devices in other networks can find this computer. Check again in a moment."
        }
        Text::CheckLookupBad => {
            "Devices in other networks may not find this computer. If all your devices are in one network, turn on \"Only use the local network\" in the settings."
        }
        Text::CheckDeviceGood => "One of your devices is connected.",
        Text::CheckDeviceBad => {
            "One of your devices is not connected. Look whether it is turned on and rclinc is running there."
        }
        Text::CheckDeviceVersion => {
            "One of your devices uses a different version of rclinc. Update all your devices to the newest version."
        }
        Text::CheckFirewallGood => "The firewall is not in the way.",
        Text::CheckFirewallBad => {
            "A firewall may be in the way. If your devices do not find each other, allow rclinc in the settings of the firewall."
        }
        Text::CheckNearbyGood => "rclinc may talk to devices in the same network.",
        Text::CheckNearbyBad => "rclinc may not talk to devices in the same network.",
        Text::SettingsKeep => "Stay connected",
        Text::SettingsKeepHint => {
            "rclinc also receives copies while you use other apps. Android shows a notification all the time, and the battery lasts less long. After restarting this device, open rclinc once."
        }
        Text::SettingsSendOnOpen => "Send when opening rclinc",
        Text::SettingsSendOnOpenHint => {
            "What is in the clipboard goes to your other devices as soon as you open rclinc. Android then tells you that rclinc has read it."
        }
        Text::ClipNew => "You have copied something that your other devices do not have yet.",
        Text::ClipSend => "Send clipboard",
        Text::SentOne => "Sent to 1 device.",
        Text::SentMany => "Sent to {count} devices.",
        Text::SentLater => "No other device is connected right now.",
        Text::SentLaterBody => {
            "It is sent as soon as one is. If Android closes rclinc before that, you have to send it again."
        }
        Text::SendSetUp => "Connect this device to your other devices first.",
        Text::SendSetUpBody => "Nothing was sent. Once that is done, send it again.",
        Text::SendStart => "Set up rclinc",
        Text::SendAfterwards => {
            "What you wanted to send is still waiting for you: first connect this device to your other devices, and then send it again."
        }
        Text::SendNothing => "Nothing was sent.",
        Text::SendPrivate => {
            "The app where you copied this marked it as private, so rclinc does not send it."
        }
        Text::SendEmpty => "There is nothing to send.",
        Text::SettingsMetered => "Get images over mobile data",
        Text::SettingsMeteredHint => {
            "When this is off and the network may cost money, images wait until you tap them. Texts always come at once."
        }
        Text::SettingsLarge => "Images that are too large",
        Text::LargeAsk => "Ask",
        Text::LargeShrink => "Send a smaller copy",
        Text::LargeRefuse => "Do not send",
        Text::LargeTitle => "This image is too large",
        Text::LargeBody => {
            "rclinc can share images of up to 16 MB, and photos become larger when they are prepared for other devices. It can send a smaller copy. The image on this device stays as it is."
        }
        Text::LargeRemember => "Remember this",
        Text::SendImageTooLarge => {
            "The image is too large. In the settings of rclinc, you can choose to send a smaller copy."
        }
        Text::SendImagesOff => "Sharing images is turned off in the settings of rclinc.",
        Text::SendTooLarge => "It is too large for rclinc.",
        Text::SendOther => "rclinc can only send texts and images.",
        Text::SendPaused => "You have paused rclinc. Open it to go on.",
        Text::SendReceiveOnly => {
            "This device only receives. You can change that in the settings of rclinc."
        }
        Text::SendFailed => {
            "Something went wrong. Open rclinc and choose \"Check\" to find out more."
        }
        Text::KeepTitle => "rclinc stays connected",
        Text::KeepStop => "Stop",
        Text::ArrivedTitle => "Something new from another device",
        Text::ArrivedBody => {
            "Android does not let rclinc put it into the clipboard from here. Tap \"Copy\" to do that."
        }
        Text::ArrivedCopy => "Copy",
        Text::ArrivedDone => "Copied. You can paste it now.",
        Text::ArrivedGone => "There is nothing new to copy. Open rclinc to see recent copies.",
        Text::CheckBackgroundGood => {
            "Nothing keeps rclinc from working as you have set it while you use other apps."
        }
        Text::CheckBackgroundBad => {
            "Android may end the connection of rclinc while you use other apps. Open the system settings of rclinc, choose \"Battery\", and allow use in the background."
        }
        Text::CheckAsus => {
            "This is a phone from ASUS. So that rclinc stays connected, open the system settings, choose \"Battery\", then \"Auto-start Manager\", and allow rclinc. If \"Detect battery-draining apps\" is on there, it may also stop rclinc."
        }
        Text::CheckNoticesGood => "Android shows the notifications of rclinc.",
        Text::CheckNoticesBad => "Android does not show the notifications of rclinc.",
        Text::CheckCameraGood => "Nothing keeps rclinc from scanning QR codes.",
        Text::CheckCameraBad => {
            "The camera cannot scan QR codes. You can type the code and the ID instead."
        }
        Text::CheckSearchGood => "This device looks for your other devices in the same network.",
        Text::CheckSearchBad => {
            "This device does not look for others in the same network. They can still connect with a QR code or an ID."
        }
        Text::CheckClockGood => "This computer can go on sharing.",
        Text::CheckClockBad => {
            "This computer cannot share much longer. Start over on this computer."
        }
        Text::CheckOtherGood => "Another check found nothing.",
        Text::CheckOtherBad => "Another check found something. Look at the details.",
        // Settings
        Text::SettingsLanguage => "Language",
        Text::LanguageSystem => "Same as the system",
        Text::LanguageEnglish => "English",
        Text::LanguageChinese => "繁體中文",
        Text::SettingsLoginHint => {
            "Otherwise your devices are only connected while this app is open."
        }
        Text::SettingsLoginOther => {
            "The background service of the copy that was installed separately starts by itself in any case."
        }
        Text::SettingsLoginPlace => {
            "This app runs from a disk image or an AppImage, which may be gone after the next login. That is why the version in this app cannot be used instead."
        }
        Text::SettingsNotify => "Notifications",
        Text::SettingsNotifyHint => "Tells you when a device is added or removed.",
        Text::SettingsHide => "Hide what was copied",
        Text::SettingsHideHint => {
            "\"Recent copies\" then only shows where something comes from and how large it is, until you ask for it."
        }
        Text::SettingsImages => "Share images",
        Text::SettingsImagesHint => {
            "Images that you copy are shared as well, up to 16 MB each. Devices with an older version of rclinc get none."
        }
        Text::SettingsDirection => "What this computer shares",
        Text::DirectionBoth => "Send and receive",
        Text::DirectionSend => "Only send",
        Text::DirectionReceive => "Only receive",
        Text::SettingsLocal => "Only use the local network",
        Text::SettingsLocalHint => {
            "Turns off the public servers that help devices in different networks find each other. While this is on, devices in different networks cannot share anything."
        }
        Text::SettingsRestart => {
            "Changes of the last four settings restart the background service for a moment."
        }
        Text::StartOver => "Start over on this computer",
        Text::StartOverHint => {
            "Sets this computer up again as if rclinc were new here. If you only want to connect it to other devices, open \"Devices\" and choose \"Connect this computer to my other devices\"."
        }
        Text::StartOverTitle => "Start over on this computer?",
        Text::StartOverWhat => {
            "This computer gets a new ID and has to be connected to your devices again. Its recent copies are cleared. Your other devices and the settings stay as they are."
        }
        Text::StartOverOld => {
            "Your other devices will still list this computer as {device}. Remove it there."
        }
        Text::StartOverFinal => "This cannot be undone.",
        Text::SettingsUpdates => "Look for new versions automatically",
        Text::SettingsUpdatesHint => {
            "Contacts github.com at most once a day. GitHub sees the IP address of this computer. Nothing about you or your devices is sent."
        }
        Text::SettingsUpdatesLocal => {
            "Off, because \"Only use the local network\" is on. You can still look for a new version yourself with the button below."
        }
        Text::SettingsAbout => "Version",
        Text::SettingsVersion => "This is version {version}.",
        // New versions
        Text::ImageTitle => "Move rclinc to \"Applications\" first",
        Text::ImageHow => "Quit rclinc, drag it to \"Applications\", and open it from there.",
        Text::ImageWhy => {
            "From here it cannot start when you log in, and it may not be found any more after an update."
        }
        Text::UpdateNew => "Version {version} of rclinc is available",
        Text::UpdateHow => {
            "Quit rclinc before you install it. Your devices and settings stay as they are."
        }
        Text::UpdateSkip => "Not this version",
        Text::UpdateCheck => "Look for a new version now",
        Text::UpdateSearching => "Looking for a new version…",
        Text::UpdateNone => "This is the newest version. Last checked: {time}.",
        Text::UpdateUnknown => "It is not known yet whether there is a newer version.",
        Text::UpdateTooSoon => "rclinc looked less than a minute ago. Wait a moment.",
        // Icon and menu
        Text::TrayOpen => "Open rclinc",
        Text::TrayPauseFive => "Pause for 5 minutes",
        Text::TrayPauseHour => "Pause for 1 hour",
        Text::TrayPauseOpen => "Pause until I resume",
        Text::TrayQuit => "Quit",
        Text::QuitTitle => "Quit rclinc?",
        Text::QuitOwn => {
            "The background service ends as well. Nothing is shared until you open rclinc again."
        }
        Text::QuitService => {
            "Only this app ends. The background service keeps running, and your devices stay connected."
        }
        Text::QuitConfirm => "Quit",
        // Buttons that solve a problem
        Text::FixStart => "Start the background service",
        Text::FixCheck => "Find out why",
        Text::FixCode => "Enter another code",
        Text::FixOther => "Enter the ID",
        Text::FixSettings => "Open the settings",
        Text::FixRestart => "Restart the background service",
        Text::FixReplace => "Use the version in this app",
        Text::FixRemoveExtension => "Remove the old extension",
        Text::FixTurnOn => "Turn on",
        Text::Allow => "Allow",
        Text::OpenSystem => "Open the system settings",
        Text::FixLogOut => "Log out now",
        // Using this app instead of another copy
        Text::ReplaceTitle => "Use the version in this app?",
        Text::ReplaceWhat => {
            "The background service stops for a moment. Then the version in this app takes over, now and at every login."
        }
        Text::ReplaceKeeps => {
            "The ID of this computer, the settings and your devices stay as they are, and nothing has to be connected again. Only the recent copies are cleared."
        }
        Text::ReplaceOther => {
            "The copy that was installed separately is not deleted, but does not start at login any more. If you do not need it, you can remove it yourself."
        }
        Text::ReplaceWhere => "The other copy: {program}",
        Text::ReplaceDone => "The version in this app is in use now.",
        // The extension for GNOME
        Text::RemoveExtensionTitle => "Remove the old extension?",
        Text::RemoveExtensionWhat => "This folder will be deleted: {path}",
        Text::RemoveExtensionKeeps => {
            "Your devices, your settings and other extensions stay as they are. The new extension is already installed."
        }
        Text::RemoveExtensionThen => {
            "After that, you have to log out and log in again once, so that GNOME uses the new one."
        }
        Text::RemoveExtensionDone => "The old extension has been removed.",
        Text::AllowExtensionsTitle => "Let GNOME run extensions again?",
        Text::AllowExtensionsWhat => {
            "All extensions are turned off on this computer, and rclinc cannot work without its own. If you go on, other extensions that were turned on before will run again, too."
        }
        Text::ExtensionTurnedOn => "The extension is turned on.",
        Text::LogOutTitle => "Log out now?",
        Text::LogOutWhat => {
            "Logging out closes all open programs. Save your work before you go on."
        }
        Text::LogOutThen => {
            "The system will ask you once more, and only then log you out. After you log in again, rclinc uses the new extension. If anything is still missing then, this window tells you the next step."
        }
    }
}

/// What happened, why, and what to do about it.
pub(super) fn trouble(trouble: Trouble) -> [&'static str; 3] {
    match trouble {
        Trouble::ServiceStopped => [
            "The background service is not running",
            "It has ended or was never started. Nothing is shared without it.",
            "Start it again.",
        ],
        Trouble::ServiceFailed => [
            "The background service does not start",
            "The technical details may tell the reason.",
            "Try again. If that does not help, restart the computer.",
        ],
        Trouble::KeyLost => [
            "The secret key of this device is lost",
            "The system keeps what protects it, and no longer has that. Nobody can bring it back.",
            "Start over on this device, then connect it to your other devices again.",
        ],
        Trouble::LocalNetworkOpen => [
            "rclinc may not talk to devices in your network yet",
            "The system asks you before an app may do that. Until then, your devices only reach each other over the internet.",
            "Choose \"Allow\", and agree when the system asks. It speaks of nearby devices.",
        ],
        Trouble::LocalNetworkRefused => [
            "rclinc may not talk to devices in your network",
            "This was not allowed, so your devices only reach each other over the internet.",
            "Open the system settings of rclinc, choose \"Permissions\" and \"Nearby devices\", and allow it.",
        ],
        Trouble::NotificationsOpen => [
            "rclinc may not show notifications yet",
            "The system asks you before an app may do that. rclinc works without them, but you do not see whether it is connected.",
            "Choose \"Allow\", and agree when the system asks.",
        ],
        Trouble::NotificationsRefused => [
            "rclinc may not show notifications",
            "This was not allowed. rclinc works without them, but you do not see whether it is connected.",
            "Open the system settings of rclinc, choose \"Notifications\", and allow them.",
        ],
        Trouble::CameraOpen => [
            "rclinc may not use the camera",
            "The camera is only used to scan a QR code, and that was not allowed.",
            "Choose \"Scan again\" and agree when the system asks, or enter the six digits instead.",
        ],
        Trouble::CameraRefused => [
            "rclinc may not use the camera",
            "The camera is only used to scan a QR code. That was not allowed, and the system does not ask again.",
            "Open the system settings of rclinc, choose \"Permissions\" and \"Camera\", and allow it. Or enter the six digits instead.",
        ],
        Trouble::CameraFailed => [
            "The camera cannot be used",
            "Another app may be using it, or this device has none.",
            "Close other apps with a camera and try again, or enter the six digits instead.",
        ],
        Trouble::ScanForeign => [
            "This QR code is not from rclinc",
            "It belongs to something else. Nothing was done with it.",
            "On your other device, open \"Devices\" in rclinc, choose \"Add a device\", and scan the QR code shown there.",
        ],
        Trouble::ScanNewer => [
            "This QR code is from a newer version of rclinc",
            "This version does not know how to read it.",
            "Update rclinc on this device, or enter the six digits instead.",
        ],
        Trouble::ScanDamaged => [
            "This QR code cannot be used",
            "It looks like one of rclinc, but something in it is missing or wrong.",
            "Get a new code on the other device and scan that, or enter the six digits instead.",
        ],
        Trouble::ScanOwn => [
            "This is the QR code of this device",
            "A device cannot connect to itself.",
            "Scan the QR code on your other device.",
        ],
        Trouble::ServiceOlder => [
            "The background service is too old for this app",
            "This app was updated, but the background service still runs the version from before.",
            "Restart the background service.",
        ],
        Trouble::ServiceOlderCopy => [
            "The background service is too old for this app",
            "Another copy of rclinc, which was installed separately, starts at login and is older than this app. Restarting brings the same one back.",
            "Use the version in this app instead, or update the other copy.",
        ],
        Trouble::ServiceOlderPlace => [
            "The background service is too old for this app",
            "Another copy of rclinc, which was installed separately, starts at login and is older than this app. This app cannot take its place, because it runs from a disk image or an AppImage, which may be gone after the next login.",
            "On a Mac, move this app to the \"Applications\" folder and open it from there. On Linux, install the package instead of using the AppImage. Or update the other copy.",
        ],
        Trouble::ServiceOlderManual => [
            "The background service is too old for this app",
            "An older rclinc is running that was started in another way, not by this app and not at login.",
            "End it where it was started. After that, this app starts its own version.",
        ],
        Trouble::ReplaceFailed => [
            "The version in this app could not take over",
            "The old background service did not end, or the system did not accept the change.",
            "Try again. The technical details tell what the system said.",
        ],
        Trouble::ServiceNewer => [
            "This app is too old for the background service",
            "Another copy of rclinc on this computer is newer.",
            "Update this app.",
        ],
        Trouble::ServiceForeign => [
            "The background service cannot be restarted from here",
            "It was started by hand, not by this app.",
            "End it where it was started. Then start it here.",
        ],
        Trouble::WrongPlace => [
            "rclinc cannot start by itself from here",
            "This app runs from a place that may be gone after the next login, such as a disk image.",
            "On a Mac, move it to the \"Applications\" folder and open it from there. On Linux, install the package instead of using the AppImage.",
        ],
        Trouble::LoginFailed => [
            "Starting by itself could not be changed",
            "The system did not accept the change.",
            "Try again. The technical details tell what the system said.",
        ],
        Trouble::Removed => [
            "This computer has been removed",
            "Another of your devices removed it, so nothing is shared any more.",
            "If you want to use it again, connect it to your other devices, or start over on this computer.",
        ],
        Trouble::Clipboard => [
            "rclinc cannot use the clipboard properly",
            "The system or the desktop does not let it, or something is missing.",
            "Find out what is missing.",
        ],
        Trouble::Exhausted => [
            "This computer cannot share anything any more",
            "An internal counter has reached its end, which does not happen by itself.",
            "Start over on this computer.",
        ],
        Trouble::NobodyFound => [
            "No other device was found",
            "There is no other device with rclinc in this network, or a firewall hides it.",
            "Look whether rclinc is open on the other computer. If it is in another network, enter its ID.",
        ],
        Trouble::NobodyReachable => [
            "The other device was found, but does not answer",
            "A firewall on one of the two computers may be in the way.",
            "Allow rclinc in the settings of the firewall on both computers, then try again.",
        ],
        Trouble::NobodyOpen => [
            "The other device does not expect a code",
            "A code works only once and only for five minutes.",
            "Choose \"Add a device\" there again and enter the new code.",
        ],
        Trouble::SearchOff => [
            "rclinc cannot look for the other device",
            "Searching in the local network is turned off in the settings file.",
            "Enter the ID of the other computer.",
        ],
        Trouble::Unreachable => [
            "The computer with this ID does not answer",
            "It may be turned off or offline, or the ID is not right.",
            "Compare the ID and look whether the other computer is connected to the internet. Then try again.",
        ],
        Trouble::WrongDevice => [
            "Another device answered",
            "The address leads to a device with another ID.",
            "Compare the ID, wait a minute, and try again.",
        ],
        Trouble::WrongCode => [
            "The pairing code was wrong",
            "The digits do not match those on the other computer. For your safety, the code is no longer valid.",
            "Get a new code on the other computer and enter it here.",
        ],
        Trouble::Interrupted => [
            "The connection broke off",
            "The other computer was disconnected before both were done.",
            "Get a new code on the other computer and try again.",
        ],
        Trouble::Refused => [
            "The other devices do not accept this computer",
            "It was removed from them before.",
            "Start over on this computer, then connect it again.",
        ],
        Trouble::JoinImpossible => [
            "This computer cannot be connected now",
            "It may belong to other devices already, or another attempt is still running.",
            "Wait a minute and try again.",
        ],
        Trouble::NameInvalid => [
            "This name cannot be used",
            "A name must not be empty or longer than about 20 to 60 characters.",
            "Enter another name.",
        ],
        Trouble::CodeInvalid => [
            "This is no pairing code",
            "A pairing code has exactly six digits.",
            "Look at the other computer again and enter all six digits.",
        ],
        Trouble::IdInvalid => [
            "This is no ID",
            "An ID has 64 characters, only digits and the letters a to f.",
            "Copy the whole ID from the other computer.",
        ],
        Trouble::CodeExpired => [
            "The code is no longer valid",
            "Nobody entered it within five minutes.",
            "Get a new code and enter it on the new computer.",
        ],
        Trouble::AddFailed => [
            "The device was not added",
            "The code was wrong, or the connection broke off. For your safety, the code is no longer valid.",
            "Get a new code and enter it on the new computer.",
        ],
        Trouble::EntryGone => [
            "This cannot be copied again",
            "It is no longer among the recent copies.",
            "Choose another one.",
        ],
        Trouble::ImageGone => [
            "The image could not be fetched",
            "None of the devices that are connected now could send it.",
            "Try again, or turn on the computer where it was copied.",
        ],
        Trouble::OldExtension => [
            "Images cannot be shared from this computer yet",
            "The GNOME extension in use is from an older version of rclinc. Texts are shared as usual.",
            "Log out and log in again. If this does not go away, install the extension that comes with this version.",
        ],
        Trouble::ExtensionLogin => [
            "You need to log in again to use the new extension",
            "The new extension for GNOME is installed, but GNOME only loads it when you log in. Until then, images are not shared, and some texts may be missed.",
            "Save your work, log out, and log in again.",
        ],
        Trouble::ExtensionCovered => [
            "An old extension is used instead of the new one",
            "Your home folder still contains an extension for GNOME from an earlier version of rclinc, and GNOME prefers it to the new one. Logging in again is not enough to change that.",
            "Remove the old extension. Your devices and settings stay as they are.",
        ],
        Trouble::ExtensionKept => [
            "An old extension is used instead of the new one",
            "rclinc does not remove it, because its folder is a link, is not in your home folder, or contains something else. The technical details show where it is.",
            "Move that folder somewhere else with the Files app, which shows hidden folders after you press Ctrl+H. Then run the check again.",
        ],
        Trouble::ExtensionOff => [
            "The extension for GNOME is not turned on",
            "On this desktop, rclinc needs it to notice what you copy.",
            "Turn it on. You do not have to log in again for this.",
        ],
        Trouble::ExtensionMissing => [
            "The right extension for GNOME is not installed",
            "On this desktop, rclinc needs it to notice what you copy. The installer for Ubuntu and Debian contains it, but the AppImage does not.",
            "On Ubuntu or Debian, download the installer and open it. Then log out and log in again.",
        ],
        Trouble::ExtensionFails => [
            "The extension for GNOME does not work",
            "It is turned on, but GNOME does not run it. Perhaps it does not fit your version of GNOME.",
            "Log out and log in again, then run the check. If that does not help, the report there helps others to help you.",
        ],
        Trouble::ExtensionNotRemoved => [
            "The old extension could not be removed",
            "The system did not allow it, or something has changed in the meantime.",
            "Try again. The technical details tell what the system said.",
        ],
        Trouble::ExtensionNotTurnedOn => [
            "The extension could not be turned on",
            "GNOME did not accept this, or has a problem with the extension.",
            "Log out and log in again, then try again.",
        ],
        Trouble::LogoutFailed => [
            "Logging out did not start",
            "The system did not answer, or does not allow it on this computer.",
            "Save your work. Then open the menu at the top right of the screen and log out there.",
        ],
        Trouble::RequestFailed => [
            "This did not work",
            "The background service refused it. The technical details tell the reason.",
            "Try again.",
        ],
        Trouble::CheckFailed => [
            "The check could not be completed",
            "The program that does it did not answer properly.",
            "Try again. If that does not help, install rclinc again.",
        ],
        Trouble::SettingsUnreadable => [
            "The settings cannot be read",
            "The settings file has a mistake. The technical details tell where.",
            "Correct the file, or delete it to use the normal settings.",
        ],
        Trouble::SettingsNotSaved => [
            "The settings could not be saved",
            "The system did not let rclinc change the settings file.",
            "Try again. The technical details tell what the system said.",
        ],
        Trouble::StartOverFailed => [
            "Starting over did not work",
            "Not everything could be deleted.",
            "Try again. The technical details tell what is left.",
        ],
        Trouble::NoBrowser => [
            "The browser did not open",
            "The system could not show the download page.",
            "Open github.com/vito-lin-dev/rclinc/releases/latest in your browser yourself.",
        ],
        Trouble::StillOpen => [
            "Another version of rclinc is still open",
            "It was asked to end so that this one can start, but it is still running.",
            "Quit it with its icon or restart the computer. Then open rclinc again.",
        ],
        Trouble::UpdateOffline => [
            "GitHub cannot be reached",
            "There seems to be no connection to the internet, or something blocks it.",
            "Try again later, or open the download page.",
        ],
        Trouble::UpdateSlow => [
            "GitHub does not answer",
            "The connection is very slow, or GitHub has a problem.",
            "Try again later, or open the download page.",
        ],
        Trouble::UpdateLimit => [
            "GitHub does not answer at the moment",
            "There were too many requests from your network in the last hour.",
            "Try again in an hour, or open the download page.",
        ],
        Trouble::UpdateNone => [
            "There is no version to compare with",
            "GitHub knows of no released version of rclinc.",
            "Try again later, or open the download page.",
        ],
        Trouble::UpdateStrange => [
            "It is not clear whether there is a new version",
            "The answer of GitHub was not as expected.",
            "Try again later, or open the download page.",
        ],
    }
}
