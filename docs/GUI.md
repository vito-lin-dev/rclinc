# The graphical interface

A window, an icon in the menu bar or taskbar, and notifications, in English and Traditional
Chinese. It contains the command line `rclinc`, so nothing else has to be installed.

**State:** new, and not released yet. Every push builds the installers, installs them on
machines of the CI and shows each page there with made-up content. [VERIFY.md](VERIFY.md)
(in Chinese) lists what has been tried by hand, and what has not.

## Requirements

| System | Needs |
| --- | --- |
| macOS | 12 or later; one download for Apple silicon, one for Intel |
| Windows | 10 or 11. The installer downloads Microsoft's WebView2 if it is missing, which Windows 11 already has |
| Linux | WebKitGTK 4.1, so Ubuntu 22.04, Debian 12 or anything newer; x86-64 |

macOS 12 is the oldest version that the app claims to support. The CI only uses newer ones.

On GNOME with Wayland, copying also needs the [extension](../gnome-extension/README.md). The
Debian package contains it; log out and in again after installing, then turn it on:

```bash
gnome-extensions enable rclinc@localhost
```

If you had copied the extension to `~/.local/share/gnome-shell/extensions` before, remove that
one, because GNOME prefers it. The AppImage does not contain the extension.

## Installing

| File | Do this |
| --- | --- |
| `rclinc-<version>-mac-apple-silicon.dmg`, `…-mac-intel.dmg` | Open it and drag rclinc to Applications. **Do not start it from the disk image**: then it cannot start at login |
| `rclinc-<version>-windows-setup.exe` | Run it. It installs for you only and needs no administrator |
| `rclinc-<version>-linux.deb` | `sudo apt install ./rclinc-<version>-linux.deb` |
| `rclinc-<version>-linux.AppImage` | Make it executable and start it. It cannot start at login, because it runs from another place each time |

Until the first release, the files are attached to each successful run of the CI on
[GitHub](https://github.com/vito-lin-dev/rclinc/actions), under "Artifacts", as
`rclinc-installer-…`. You have to be logged in to GitHub to download them.

### What macOS says about an app that is not signed

The app has no certificate from Apple, so macOS refuses to open it at first. To allow it
([Apple's guide](https://support.apple.com/en-us/102445)):

1. Try to open rclinc once, and close the message.
2. Open System Settings, Privacy & Security, and scroll down.
3. Click Open Anyway. The message appears again; now it can be opened.

Apple warns that such an app may contain malware. Only do this if you are certain where the
file comes from and that nobody has changed it.

Without a certificate, every version looks like a new program to macOS. After an update it may
ask about the local network again, or no longer allow it: look at Privacy & Security, Local
Network.

### What Windows says about an app that is not signed

Windows shows "Windows protected your PC" and only goes on after "More info" and "Run anyway"
([Microsoft on this](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation)).
A company can forbid that. If Smart App Control is on, Windows 11 blocks the app and offers no
way around it; the same applies to every other program without a signature.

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
