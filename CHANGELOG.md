# Changelog

## About versions

rclinc follows [semantic versioning](https://semver.org/). Before `1.0`, the protocols and
the format of the `state` file may change with the second number, for example from `0.1`
to `0.2`, but not with the third.

- Devices can only talk to each other if they share the protocols, which
  `rclinc --version` shows.
- 0.2 and 0.1 work together: 0.2 also speaks the protocol of 0.1. Devices of both can be in one
  group and share texts as before. Images only travel between devices with 0.2.
- 0.3 and 0.2 work together in every way: the protocols and the `state` file are the same. With 0.1,
  0.3 shares texts, like 0.2.
- A newer version converts the `state` file of any older one and keeps the old file as
  `state.format-<number>.backup` next to it. An older version refuses to start with a
  newer file and leaves it as it is.

## 0.3.0 (not released yet)

It works together with 0.2 and 0.1: the protocols and the `state` file stay the same.

**An app for Android,** for phones and tablets with Android 10 or later. So far, it has only run in emulators,
never on a real device. [docs/ANDROID.md](docs/ANDROID.md) has everything about it.

- It shares texts and images with your other devices, directly and encrypted, like on computers.
- Scan the QR code on a computer to connect the phone, or enter the six digits.
- Send with the share menu, the menu of a selected text, a tile in the quick settings, or the button in the app. Android
  lets no app notice what you copy elsewhere, so this does not happen by itself.
- What was copied elsewhere is in the clipboard when you open the app. With "Stay connected", which is off at first, also
  while you use other apps, if the phone allows that.
- Photos that become too large can be sent as a smaller copy. Over mobile data, images wait until you tap them.
- The secret key is encrypted by the system, nothing that you copy is written to the storage, and screenshots of the app
  stay black.
- "Check" looks at the network, the clipboard in the background, the camera and more, and makes a report without names,
  addresses and copied content.

On computers:

- "Add a device" also shows a QR code.
- "Devices" says which ones are phones and tablets.

## 0.2.1 (2027-01-02)

It works together with 0.2.0 and 0.1: the protocols and the `state` file are the same.

**GNOME with Wayland.** After the update to 0.2.0, some computers said that images could not be
shared, also after logging in again. An old extension for GNOME in the home directory, copied there
by hand for an earlier version, was used instead of the new one.

- The app now tells apart what is wrong and has a button for it: "Log out now" if GNOME has not loaded
  the new extension yet, "Remove the old extension" if an old copy is in the way, and "Turn on" if it is
  not turned on. Each of them says first what will happen.
- The first setup also turns the extension on. No terminal is needed for any of this.
- "Check" has one entry for it instead of two.
- `rclinc doctor` says which case it is, and where that copy is.

Also corrected:

- After two images had arrived one after the other, copying the first one again had no effect the first
  time.
- On GNOME, the same could happen with a text that had arrived just when a program was closed. This
  correction is in the extension, so it counts after the next login.

Changed:

- `rclinc --version` also names the protocol for images, `rclinc/sync/2`.

## 0.2.0 (2026-12-31)

**Images.** Copy an image or take a screenshot on one computer, and paste it on another.

- They work like texts: encrypted end to end, only kept in memory, and among the last 10 copies,
  with a small picture in the app. `rclinc history`, `copy` and `pick` know them as well.
- Up to 16 MB, 50 million pixels and 16384 pixels on one side. If there is a text as well, the text
  counts. Files are still not shared.
- "Share images" in the settings turns this off; without the app, it is `images = false` below
  `[sync]` in `config.toml`.
- What a program marks as sensitive is not shared, just like with texts. Pausing, only sending and
  only receiving count for images, too.

**Updating.** You can update one device after the other. 0.2 and 0.1 can be in one group, and texts
travel as before, but a device with 0.1 gets no images. "Devices" shows which ones are older. The
`state` file stays the same.

- **On GNOME with Wayland, log out and in again after the update.** Until then, only texts are
  shared, and "Check" says why.
- **Before you go back to 0.1,** turn "Share images" on again if you had turned it off. See
  `docs/INSTALL.md`.

Also:

- "Hide copied texts" is now "Hide what was copied" and hides images as well. The setting stays.
- `peers` and "Devices" show the version of devices that have 0.2.
- `status`, `peers` and `history` have new fields in their JSON. An entry of the history can have an
  `image` instead of a `text`, see `docs/JSON.md`.
- Fixed: on GNOME, a text could be reported a second time after the program with it had ended.

## 0.1.1 (2026-12-30)

It works together with 0.1.0: the protocols and the `state` file are the same.

**0.1.0 does not tell you about this version,** so please install it yourself on each of your
devices, one after the other. They stay paired and keep their settings.

- The app asks GitHub once a day whether there is a new version, and tells you. It does not download
  or install anything. **This is a new connection to the outside**, which the settings can turn
  off. `rclinc check-update` asks once.
- If a device cannot be reached because it uses another version of rclinc, "Devices", "Check",
  `peers`, `status` and `doctor` say so. A device that is known to use a newer one is told apart.
- "Clear all" in the app clears the recent copies on all devices.
- Opening a new version of the app while an older one is running ends the older one, instead of
  showing its window. If that does not work, the app says what to do.
- The app says so if it was opened from the disk image, or from where macOS runs a downloaded
  app, because it cannot start at login from there.
- If two devices connected to each other at the same moment, one of them could report a wrong
  "unexpected message" and connect again a second later. 0.1.1 no longer causes this. A device
  with 0.1.0 still can.
- **Before you go back to 0.1.0,** turn "Look for new versions automatically" on again. See
  `docs/INSTALL.md`.

## 0.1.0 (2026-12-28)

The first version with a number.

- **A graphical interface** in English and Traditional Chinese: first setup, recent copies,
  devices, a check that says what to do, settings, an icon with a menu, and notifications, also
  on Windows. The installers for macOS, Windows and Linux contain the command line as well.
- A computer that is set up already can be connected to other devices, under "Devices" in the
  app: it leaves its devices and gets a new ID, but keeps its name and settings.
- If the background service comes from another copy of rclinc, the app can use its own
  version instead, and keeps the identity, settings and devices. `service status` and
  `doctor` show which program starts at login.
- `rclinc --version`, `doctor` and the settings of the app name the commit, because all
  builds before the release have the same version.
- Share the text clipboard between Linux, macOS and Windows, directly and end-to-end
  encrypted, with a common history of the last 10 texts in memory.
- Skip what password managers mark as sensitive.
- Pair devices with a one-time code or by their ids; revoke them for good.
- Find devices on the local network, through iroh's public services, through relays of
  your own, or at addresses given by hand.
- `doctor` finds out what keeps it from working, also for bug reports (`--redact`).
- A failed pairing tells whether no device was found, none could be reached or none was
  waiting, and the search tries again for 30 seconds. `pair start` counts down and also shows
  the command for other networks.
- `pair join --name` chooses the name of the new device.
- `reset` gives a device a new identity, for example to join again after it was revoked. A
  daemon refuses to start if key and state do not belong together, and changes nothing.
- The log of a daemon started by a service is limited to 5 MiB and one older file. Messages
  of libraries that repeat within a minute become one line.
- `status`, `peers` and `doctor` show the address a connection leads to, and warn if a
  firewall blocks the public DNS service or the relays.
- Line breaks of Windows are converted to those of the other systems, and back.
- `copy` texts from the history again, `pause`, one-way synchronisation, `--json`.

For those who built rclinc from source before:

- The `state` file is converted when the program starts, instead of with the next change,
  and the old file is kept. To go back to an older build, see `docs/INSTALL.md`.
- Restart the daemon after the update. The program does not understand the answers of an
  older one.
- `rclinc --version` also shows the versions of both protocols.
- On Windows, a running daemon made other programs fail to copy, for example `Set-Clipboard`,
  and counted a sensitive text twice. Both are corrected.
