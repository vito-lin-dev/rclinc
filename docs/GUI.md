# The graphical interface

A window, an icon in the menu bar or taskbar, and notifications, in English and Traditional
Chinese. It contains the command line `rclinc`, so nothing else has to be installed.

**State:** new. It has been used on real computers with macOS and with Ubuntu.
**Windows support is experimental:** it has only been tried in a virtual machine, never on a
physical computer. Please [report problems](https://github.com/vito-lin-dev/rclinc/issues).
Every push builds the installers, installs them on machines of the CI and shows each page there
with made-up content. [VERIFY.md](VERIFY.md) (in Chinese) lists what has been tried by hand, and
what has not.

## Requirements

| System | Needs |
| --- | --- |
| macOS | 12 or later; one download for Apple silicon, one for Intel |
| Windows | 10 or 11. The installer downloads Microsoft's WebView2 if it is missing, which Windows 11 already has |
| Linux | WebKitGTK 4.1, so Ubuntu 22.04, Debian 12 or anything newer; x86-64 |

macOS 12 is the oldest version that the app claims to support. The CI only uses newer ones.

On GNOME with Wayland, copying also needs an extension for GNOME. The Debian package contains it, and
the app tells you what is left to do, see [the extension for GNOME](#the-extension-for-gnome). The
AppImage does not contain it.

## Installing

Download the file for your system from the
[Releases page](https://github.com/vito-lin-dev/rclinc/releases):

| System | File | Do this |
| --- | --- | --- |
| macOS | `rclinc-<version>-mac-apple-silicon.dmg`, `…-mac-intel.dmg` | [See below](#what-macos-says-about-an-app-that-is-not-signed) |
| Windows, **experimental** | `rclinc-<version>-windows-setup.exe` | Run it. It installs for you only and needs no administrator. [Windows warns](#what-windows-says-about-an-app-that-is-not-signed) |
| Debian, Ubuntu | `rclinc-<version>-linux.deb` | `sudo apt install ./rclinc-<version>-linux.deb` |
| Other Linux | `rclinc-<version>-linux.AppImage` | Make it executable and start it. It cannot start at login, because it runs from another place each time |

To update, do the same with the newer file. The Debian package only needs one thing more if it
has the same version number as the one that is installed, for example after a candidate:
`sudo apt install --reinstall ./rclinc-<version>-linux.deb`.

### What macOS says about an app that is not signed

The app has no certificate from Apple, so macOS refuses to open it at first. To install and
allow it ([Apple's guide](https://support.apple.com/en-us/102445)):

1. If you update rclinc, quit the one that is running first, with its icon in the menu bar.
   Otherwise you go on seeing the window of the old version.
2. Open the `.dmg`, drag rclinc to Applications, and eject the disk image. Do not start rclinc
   in the window of the disk image: from there, it cannot start at login.
3. Open rclinc from Applications. This warning appears. Choose **Done**, and **not Move to
   Trash**, which would delete the app:

   <img src="images/macos-not-opened.png" width="278" alt="The warning of macOS: “rclinc.app” Not Opened. Apple could not verify “rclinc.app” is free of malware that may harm your Mac or compromise your privacy. The blue button on top is Move to Trash, the one below it is Done.">

4. Open System Settings, Privacy & Security, and scroll down. Choose **Open Anyway** next to
   the message about rclinc, and confirm it once more.

Apple warns that such an app may contain malware. Only do this if you are certain where the
file comes from and that nobody has changed it.

**Until you have allowed it, do not run the `rclinc` inside the app from a terminal.** macOS ends
it right away and only says `Killed: 9`.

Without a certificate, every version looks like a new program to macOS. After an update it may
ask about the local network again, or no longer allow it: look at Privacy & Security, Local
Network.

### What Windows says about an app that is not signed

Windows shows "Windows protected your PC" and only goes on after "More info" and "Run anyway"
([Microsoft on this](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation)).
A company can forbid that. If Smart App Control is on, Windows 11 blocks the app and offers no
way around it; the same applies to every other program without a signature.

## Connecting a computer that is set up already

A computer belongs to one group of devices, and two groups cannot be merged. So if both of your
computers were set up as the first one, or if one of them belongs to other devices, one of
them has to move. Do this on the one that should:

1. On the computer you want to connect to, open "Devices" and choose "Add a device". It shows a
   code with six digits.
2. On this one, open "Devices" and choose "Connect this computer to my other devices".
3. Read what will change, enter the code, and choose "Leave and connect". Until then, nothing
   has changed.

![The page in Chinese and English: what changes, the devices that stay behind, a field for the code, and the buttons Cancel and Leave and connect](images/connect-other-devices.jpg)

- Only this computer moves. The devices it had do not come along, and no longer share anything
  with it. They still list it: remove the old entry on one of them.
- It gets a new ID, and its recent copies are cleared. Its name and the settings stay.
- If the other computer is the one without other devices, it is easier the other way round:
  choose "Add a device" here, and enter the code there.
- A computer that was removed from your devices can come back in this way as well.

This can take up to a minute. **If connecting fails, the computer has already left the devices
it had.** The page says so, and why it failed. Get a new code and try again, or choose
"Start with this computer" to use it as the first one of a new group. If you quit in
between, the first setup appears the next time, and you can go on there.

## The QR code

"Add a device" also shows a QR code below the six digits, for the app on a phone. It says the same as the
page: the ID of this computer, the code, and up to three addresses where the phone can find it. Nothing else has
to work for that, so it also helps where devices do not find each other. It goes away as soon as the code is
used or no longer valid.

The phone asks before it joins. Only let your own devices scan it: whoever joins gets what you copy.

## Images

What you copy as an image goes to your other computers like a text, for example a screenshot in the
clipboard. "Recent" shows a small picture with the size and where it comes from. Choose it to copy it
again.

| Below the picture | Meaning |
| --- | --- |
| The size of the file | It is on this computer |
| Click to get it | It is on another device, and is only fetched when you want it |
| On its way: 40% | It is being fetched. You can paste it when that is done |
| This image is no longer available | None of the connected devices has it any more |

- **Limits:** 16 MB as a PNG file, 50 million pixels, and 16384 pixels on one side. If an image is
  larger, the page says so, and the image stays on the computer where you copied it.
- **A text and an image at once:** the text counts. This is what most programs offer if you copy a
  paragraph with a picture in it.
- **Files** are not shared, not even picture files copied in the Finder, Explorer or Files.
- **Each computer keeps at most 64 MB of images**, only in memory. It lets go of the oldest first, and
  gets them again from another device if you choose them.
- **Images above 2 MB are not fetched through a relay by themselves,** because the public relays are
  meant for small amounts. Click the image to get it anyway.
- **Devices with 0.1 get no images.** "Devices" says so and leads to the download page. Texts go on
  as before, whichever computer you update first. Two new computers that are only connected through an
  old one do not get each other's images either.
- **GNOME:** log out and in again after an update. Until then GNOME uses the old extension. The one of
  0.1 only knows texts, and the app [says so](#the-extension-for-gnome). The one of 0.2.0 also shares
  images, and only lacks a correction of 0.2.1.
- **To turn it off,** use "Share images" in the settings. This computer then neither sends images nor
  gets any. The other devices are not affected.
- **"Hide what was copied"** also hides images, until you choose "Show".

## The extension for GNOME

On GNOME with Wayland, only an extension can notice what you copy. The first setup, the main page and
"Check" say if something is missing, and each case has its own button:

| The app says | Why | What the button does |
| --- | --- | --- |
| You need to log in again to use the new extension | GNOME looks for extensions only when you log in | **Log out now** says that this closes all programs, and then lets GNOME ask you with its own window. Save your work first |
| An old extension is used instead of the new one | Your home folder has a copy from an earlier version, and GNOME prefers that one. Logging in again does not help | **Remove the old extension** shows the folder that will be deleted, and asks. Your devices, settings and other extensions stay. Afterwards, log out and in again once |
| The extension for GNOME is not turned on | It is installed, but GNOME does not run it | **Turn on.** This works at once. If all extensions are turned off on this computer, the app asks first, because the others would run again as well |
| The right extension for GNOME is not installed | There is none, or only an old one, for example with the AppImage | **Download** leads to the installers |

rclinc only removes the copy in your home folder, and only if it is its own. If the folder is a link, is
somewhere else or contains other files, the app leaves it alone, explains that, and shows where it is.

After an update from a version with the old copy, there are two steps: remove it, then log in again.

## The background service

The window only shows what the background service does. That is `rclinc daemon`, the same as
for people who use the command line.

- **"Start when I log in" is on:** the system runs the service, like after
  `rclinc service install`, and opens the app without its window. Quitting the app leaves the
  service running.
- **It is off:** the app runs the service while it is open, and ends it when you quit.
- **You already use rclinc from the command line:** the app works with your service and does not
  set up a second one. "Check" says which copy is in use.
- **That copy is too old, or you no longer want it:** choose "Use the version in this app" in the
  settings or next to the message. The app first says what will happen. Then the service starts
  the `rclinc` of the app, now and at every login. The ID of the computer, the settings and
  your devices stay; only the recent copies are cleared. The other copy is not deleted. This
  is not possible while the app runs from the disk image or an AppImage, because the service would
  point to a place that does not stay. The same in a terminal, with the `rclinc` that the
  service shall use: `rclinc service install --replace`.

Settings are in `config.toml`, see [the README](../README.md#settings). The app changes single
lines and leaves your comments alone.

## The icon

On macOS it is in the menu bar, on Windows at the right end of the taskbar, perhaps behind
the arrow. Its menu can open the window, pause and resume, and quit.

On Linux, the desktop has to support icons of this kind (StatusNotifierItem or AppIndicator),
and the library `libayatana-appindicator3` has to be there; the Debian package asks for it.
**On GNOME, do not count on it:** it was there on the one computer where it was tried, Ubuntu with
GNOME 46, but we have found no official statement about when GNOME shows such icons. Without the
icon, start rclinc again to get the window back; everything in the menu is also in the window.

## Notifications

The app tells you when a device is added or removed, and about failed attempts, but never what
you copied. Turn this off in the settings. While the app is not running, the background
service does the same on macOS and Linux, but not on Windows.

## New versions

Once a day, while it is open, the app asks GitHub for the number of the newest released version. If
it is newer than yours, a note with a button for the download page appears above the recent
copies and in the settings, and you get one notification. The app never downloads or installs
anything itself. "Not this version" hides the note until there is an even newer one.

- **What is sent:** one request to `api.github.com` with the name and version of rclinc, nothing about
  you, your devices or your texts. GitHub sees your IP address, as with every page you open.
- **To turn it off,** turn off "Look for new versions automatically" in the settings. The first page
  of the setup says so, too. Then nothing is asked until you choose "Look for a new
  version now".
- With "Only use the local network", nothing is asked automatically either.
- Candidates for testing are not reported.
- The background service and the command line never ask by themselves.

**Before you go back to 0.1.0,** turn this on again, and "Share images" as well before you go back to
any 0.1. They do not know these settings and would not start, see [INSTALL.md](INSTALL.md#going-back-to-an-older-version).

## Devices with another version

0.2 works together with 0.1.0 and 0.1.1, so you can update one computer after the other. Texts
travel in both directions; only [images](#images) need 0.2 on both sides. The details of a device
show its version, except for 0.1, which does not tell it.

A later version may change how the devices talk to each other in a way that no longer fits. Then "Devices" and "Check" say that a device uses
another version, and whether it is known to be the newer one. Nothing is lost: the devices stay in
your group, and texts travel again when both have been updated.

## Clearing the recent copies

"Clear all" under "Recent" asks once more, and then removes the recent copies from **all** your
devices. A device that is switched off does the same as soon as it is connected again. What is in the
clipboard at that moment stays there, and what you have pasted somewhere is not touched. It cannot
be undone.

## Questions

**Pasting in a terminal does not work.** In most terminals on Linux, paste with Ctrl+Shift+V.
Ctrl+V means something else there. On a Mac it is Command+V as everywhere.

**I have updated the app, but it still looks like before.** The old one is still running. Quit it
with its icon or in the settings, and open rclinc again. From 0.1.1 on, a new version ends the
old one by itself; if that does not work, it says so.

**`apt` says that the newest version is already installed.** That happens if the file has the same
version number, as with candidates:

```bash
sudo apt install --reinstall ./rclinc-<version>-linux.deb
```

**The terminal only says `Killed: 9`.** macOS has not been told yet that you allow the app. Do not run
the `rclinc` inside the app before [you have](#what-macos-says-about-an-app-that-is-not-signed).

**The app says that it runs from the disk image.** Drag rclinc to Applications, eject the disk image
and open rclinc from Applications. From the other place it works, but cannot start at login.

## Removing it

1. On another device, remove this computer under "Devices", if you no longer want to use it.
2. Turn off "Start when I log in", and quit. The Windows uninstaller does this for you.
3. Delete the app from Applications, uninstall it in the Windows settings, or run
   `sudo apt remove rclinc`.

Keys, settings and the log stay in the data directory, see
[INSTALL.md](INSTALL.md#removing-everything). Only the Windows uninstaller can also remove
them, if you choose to delete the application data.

## Building it

You need [Rust](https://rustup.rs/) and what Tauri needs on
[your system](https://v2.tauri.app/start/prerequisites/). There is no Node.js and no build step
for the page.

```bash
cargo build --release -p rclinc-daemon
```

```bash
cargo build --release --manifest-path crates/rclinc-gui/Cargo.toml
```

The program is `crates/rclinc-gui/target/release/rclinc-gui`. Copy `rclinc` next to it (on
Windows also `rclinc-background`): it runs the one in its own directory.

To check the interface without touching your own rclinc:

```bash
scripts/check-gui.sh
```

This runs its tests and shows every page for a moment, with made-up content and a temporary
data directory.

To make the installers for the computer you are on:

```bash
cargo install tauri-cli --version 2.13.1 --locked
```

```bash
scripts/package-gui.sh aarch64-apple-darwin
```

They end up in `target/package`. In a directory that iCloud keeps, such as the desktop of many
Macs, signing fails; then set `CARGO_TARGET_DIR` to another one.
