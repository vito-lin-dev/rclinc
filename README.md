# rclinc

rclinc shares the clipboard, texts and images, between your own computers, phones and tablets:
copy on one, paste on another, whether or not they are on the same network. macOS, Windows, Linux and
Android can be mixed.

- What you copy goes directly to your own devices, encrypted end to end. There is no account
  and no server that sees what you copy.
- The last 10 texts and images are on all devices, to copy them again.
- They are only kept in memory. rclinc never writes them to disk.
- By design, what password managers mark as sensitive is skipped and stays on the device.
  **So far this has only been confirmed on macOS and GNOME**, see
  [below](#what-has-been-verified).

There is an app with a window, described here, and a [command line](#the-command-line) that can
do the same and more.

## Install the app

Download the file for your system from the
[Releases page](https://github.com/vito-lin-dev/rclinc/releases):

| System | File |
| --- | --- |
| macOS 12 or later | `rclinc-<version>-mac-apple-silicon.dmg` or `…-mac-intel.dmg`: open it, drag rclinc to Applications, and start it from there |
| Windows 10 or 11, **experimental** | `rclinc-<version>-windows-setup.exe`: run it. Only tried in a virtual machine, never on a physical computer. Please [report problems](https://github.com/vito-lin-dev/rclinc/issues) |
| Debian 12, Ubuntu 22.04 or later | `rclinc-<version>-linux.deb`: `sudo apt install ./rclinc-<version>-linux.deb` |
| Other Linux | `rclinc-<version>-linux.AppImage`: make it executable and start it |
| Android 10 or later, **new in 0.3.0** | `rclinc-<version>-android.apk`: open it on the phone, see [Android](#android). So far, it has only run in emulators |

**macOS and Windows will warn you**, because the app is not signed. On a Mac:

1. If you update rclinc, quit the one that is running first.
2. Open the `.dmg`, drag rclinc to Applications, and eject the disk image.
3. Open rclinc from Applications. In the warning, choose **Done, not Move to Trash**.
4. In System Settings, open Privacy & Security, scroll down, choose **Open Anyway**, and
   confirm it once more.

Only do this if you are certain where the file comes from: Apple warns that such an app may
contain malware. [docs/GUI.md](docs/GUI.md#what-macos-says-about-an-app-that-is-not-signed)
shows the warning and tells more,
[also about Windows](docs/GUI.md#what-windows-says-about-an-app-that-is-not-signed).

On GNOME, the app also helps you to turn on [its extension](docs/GUI.md#the-extension-for-gnome).

## First steps

1. **On your first computer,** open rclinc and choose "Set up rclinc". Give the computer a name,
   and answer that this is the first one. The app then shows a code with six digits.
2. **On the second computer,** open rclinc, give it a name, and choose "No, connect to my other
   devices". Enter the code. It is valid for five minutes and for one attempt.
3. Copy a text on one, and paste it on the other.

If your system asks whether rclinc may find devices in the local network or accept
connections, allow it. Otherwise your devices may not find each other.

If the two computers are in different networks, turn on "The other computer is in another
network" and also enter the long ID that is shown below the code.

To add another computer later, choose "Add a device" under "Devices".

**If both computers were set up as the first one,** or if one of them belongs to other devices,
open "Devices" on the one that should move and choose "Connect this computer to my other
devices". It gets a new ID and leaves the devices it had; its name and settings stay.
[docs/GUI.md](docs/GUI.md#connecting-a-computer-that-is-set-up-already) tells more.

## Android

The app for phones and tablets is new in 0.3.0. **It has only run in emulators so far, never on a real device.**

- **To connect a phone,** choose "Add a device" under "Devices" on a computer, and scan the QR code with rclinc on the
  phone. Or enter the six digits.
- **To send from the phone,** use the share menu, "Send to my devices" in the menu of a selected text, the tile "Send
  clipboard" in the quick settings, or the button in rclinc. Android lets no app notice what you copy elsewhere, so it
  cannot happen by itself.
- **To receive,** open rclinc. The newest copy is then in the clipboard. With "Stay connected" in the settings, it also
  arrives while you use other apps, if your phone allows that.

[docs/ANDROID.md](docs/ANDROID.md) has everything else: installing it, the permissions, the battery, and what does not work
and why.

## Everyday use

- **Copy and paste as always.** The app need not be open if "Start when I log in" is on.
- **Recent** lists the last texts and images. Choose one to copy it again.
- **Images** work the same way, for example a screenshot in the clipboard. Turn them off with
  "Share images" in the settings, see [Images](#images).
- **Devices** shows who is connected. Remove a device there if you sell or lose it.
- **Check** looks for the reason if something does not work, and says what to do. It also makes
  a report without names and addresses to ask others for help.
- **New versions:** once a day, the app asks GitHub whether there is one, and tells you. It never
  downloads or installs anything. Turn it off in the settings;
  [docs/GUI.md](docs/GUI.md#new-versions) says exactly what is sent.
- **Clear all,** under "Recent", clears the recent copies on all your devices.
- **Settings:** language, starting at login, notifications, hiding what was copied, images, only
  sending or only receiving, and only using the local network.
- **To pause,** use the window or the icon, for example before you copy something that should
  stay on this computer.

### Images

- Up to 16 MB as a PNG file, 50 million pixels and 16384 pixels on one side. Larger ones stay on the
  computer where they were copied.
- **If there is a text as well, the text counts,** for example after copying a paragraph with a
  picture in an office program.
- Copied files are not shared, not even picture files.
- **All devices need 0.2.0 or later.** You can update one after the other: texts go on working with
  0.1, but devices with 0.1 get no images, and images do not pass through them. "Devices" says which
  ones are older.
- **On GNOME with Wayland, log out and in again after the update,** so that GNOME loads the new
  extension. After an update from 0.1, only texts are shared until then. The app says so, and also if
  an old copy of the extension [is in the way](docs/GUI.md#the-extension-for-gnome).
- Each device keeps at most 64 MiB of images in memory. It fetches an older one from the others when
  you choose it. If nobody has it any more, "Recent" says so.
- Images above 2 MB are not fetched automatically through a relay. Choose them under "Recent".
- Only programs that offer PNG, or on macOS TIFF and on Windows a bitmap, can be copied from. An image
  that a program only offers as JPEG is not shared.

## What has been verified

| Feature | macOS | Linux (GNOME) | Linux (other desktops) | Windows | Android |
| --- | --- | --- | --- | --- | --- |
| Copying and pasting between devices | Real devices | Real devices | X11: real clipboard on CI | Virtual machine | Only in the emulator, sending by hand |
| Copying and pasting images | Real devices | Real devices | X11 and Sway: real clipboard on CI | Real clipboard on CI | Only in the emulator |
| Direct connection in the same local network | Real devices | Real devices | Only automated tests | Virtual machine | Only in the emulator, with a known address |
| Pairing with a code | Real devices | Real devices | Only automated tests | Virtual machine, with `--peer` | Only in the emulator, also with a QR code |
| Connecting across networks | Real devices, never through a relay | Real devices, never through a relay | Only automated tests | Only automated tests | Nobody has tried it |
| Skipping sensitive content | Real devices | Real devices | X11: real clipboard on CI | Virtual machine | Only in the emulator |
| Shared history, clearing it | Only automated tests | Only automated tests | Only automated tests | Only automated tests | Only automated tests |
| Revoking a device and pairing it again | Real devices | Real devices | Only automated tests | Only automated tests | Only automated tests |
| `pause` | Real devices | Real devices | Only automated tests | Only automated tests | Only automated tests |
| Addresses set by hand, `copy`, `sync.direction`, `--json` | Only automated tests | Only automated tests | Only automated tests | Only automated tests | – |
| Own relay | Only automated tests | Only automated tests | Only automated tests | Only automated tests | – |
| Control channel and private key closed to other users | Only automated tests | Only automated tests | Only automated tests | Virtual machine | Private key: only in the emulator |
| `service install`, starting at login | Real devices | Real devices | Real service on CI | Virtual machine | –, see "Stay connected" |
| `pick`, `doctor` | Real devices | Real devices | Only automated tests | Only automated tests | –, the page Check: only in the emulator |
| Desktop notifications | Real devices | Real devices | Real message bus on CI | Virtual machine, only from the graphical interface | Notifications: only in the emulator |
| `reset`, `pair join --name` | Test devices on one Mac | Only automated tests | Only automated tests | Only automated tests | Only automated tests |
| Starting the log over | Only automated tests | Only automated tests | Only automated tests | Only automated tests | Only automated tests |
| Updating the data of earlier versions | Only automated tests | Only automated tests | Only automated tests | Only automated tests | – |
| Telling about new versions, "Clear all", explaining other versions | Only automated tests | Only automated tests | Only automated tests | Only automated tests | Only automated tests |
| QR code for pairing, scanned with the camera | Only automated tests | Only automated tests | Only automated tests | Only automated tests | The code: only in the emulator. The camera: nobody has tried it |
| "Stay connected" | – | – | – | – | Only in the emulator |
| Graphical interface | Real devices | Real devices, one computer | Only automated tests | Virtual machine | Only in the emulator |
| Connecting a computer in use to other devices | Only automated tests | Only automated tests | Only automated tests | Only automated tests | Only automated tests |
| Installer from the Releases page | Real device, only Apple silicon | Real device, only the Debian package | Nobody has tried it | Nobody has tried it | Nobody has tried it |
| Command line from the Releases page | Nobody has tried it | Nobody has tried it | Nobody has tried it | Nobody has tried it | – |
| Homebrew formula | Only on CI, with Apple silicon | – | Nobody has tried it | – | – |

- **Real devices:** macOS 27 and GNOME 46 on Wayland, on 2026-12-25 and 2026-12-26, in the
  same local network, in one without internet access, and across two home networks. That was
  the version before the messages of `pair`, `doctor` and `status` were extended and the log
  got a limit. On 2026-12-27, both were updated to a version with these changes. They kept
  their group, and texts travelled between the new and the old version in both directions, and
  from Linux to the Mac with the new one on both.
- **Test devices on one Mac:** several daemons with directories of their own, without a
  clipboard, that found each other through mDNS. `reset` has not been tried there with a daemon
  started by a service.
- **Virtual machine:** Windows 11 for ARM64 in UTM on a Mac, on 2026-12-26 and 2026-12-27, which
  ran the x64 build by emulation. **This is not a physical Windows computer.** The clipboard
  sharing of UTM was off. The only other device was the Mac it runs on, with a stand-in for
  the clipboard there. Marked texts came from a test program, not from a password manager.
- **Windows has not been used on a physical computer yet.** One attempt, on a computer managed
  by a company, ended before pairing: its security software cut the connection to iroh's
  public DNS service.
- **The graphical interface on macOS and Linux:** on 2026-12-27, the owner tried the installers
  of `4bd71d7` on a Mac with Apple silicon and on Ubuntu with GNOME 46: installing and
  opening it, using the background service that was already there, the icon, recent copies,
  pausing and resuming, closing and opening the window, synchronising after quitting, the
  first setup, a wrong code, notifications, removing a device, "Check", and coming back
  after logging in again. **The icon was seen on this one computer with GNOME.** That does not
  mean that every GNOME shows it.
- **Installers from the Releases page:** on 2026-12-27, the owner tried those of the candidate
  `v0.1.0-rc.1`, built from `b04dcd7`. The checksums of all nine files were right. On Ubuntu
  with GNOME 46, the Debian package updated the one before, and the background service then
  ran `/usr/bin/rclinc`. On macOS 27.2.1 with Apple silicon, the app was blocked at first and
  worked after it had been allowed, and the background service ran the `rclinc` in it.
  That was before a computer in use could be connected to other devices.
- **The graphical interface on Windows:** on 2026-12-27, in the same virtual machine: the
  installer, the first setup in both ways, every page, the icon, notifications, starting at
  login and an update. The AI that helps to develop rclinc did this and looked at the screen;
  no person has yet. The other device was a second rclinc in that machine.
- **Only automated tests:** these use a stand-in for the clipboard, and devices that
  all run on one computer. Those for connections across networks use a relay inside
  the test. On real devices, every connection was direct, so nobody has seen texts travel
  through a public relay.
- **Real clipboard on CI:** the backends work with the real clipboard of macOS, Windows, a
  virtual screen with X11 (Xvfb), Sway and GNOME Shell 46, the last two without a screen. Another
  program copies marked and unmarked texts there, and reads what rclinc wrote. Images are made by
  the test. Nobody has used the backends for X11 and Sway on a desktop, with other devices or with
  a real password manager.
- **Images on real devices:** on 2027-01-01, the owner copied images with 0.2.0 on a Mac with Apple
  silicon and pasted them on Ubuntu with GNOME 46, and the other way round. Which programs these were
  was not written down, so it is not known which common programs can paste what rclinc writes, or in
  which formats they offer what they copy.
- **The buttons for the GNOME extension** are new in 0.2.1. On 2027-01-02, the owner turned the extension
  on with one on Ubuntu with GNOME 46. Nobody has used the other ones on a computer with a screen. The
  CI turns the extension on and removes an old copy in a real GNOME Shell 46.
- **Real service on CI:** the test sets up a real service on a virtual machine, sees that
  the system starts the daemon, and removes it again. Nobody has logged out and in there.
- **Real message bus on CI:** the test takes the place of the desktop and receives the
  notification.

[docs/VERIFY.md](docs/VERIFY.md) has the results in detail and leads through the
rest, and [docs/TEST-COVERAGE.md](docs/TEST-COVERAGE.md) lists which tests run on
which platform (both in Chinese).

## The command line

Everything below is about `rclinc` in a terminal. The app contains it. Settings, networks, the
firewall and security concern both.

## Install the command line

With a stable [Rust toolchain](https://rustup.rs/) and a C compiler:

```bash
cargo install --locked --git https://github.com/vito-lin-dev/rclinc.git rclinc-daemon
```

[docs/INSTALL.md](docs/INSTALL.md) describes this and the other ways for each system, and
how to update, go back and remove rclinc.

## Quick start

On the first device:

```bash
rclinc init --name laptop
rclinc daemon
```

The daemon runs in the foreground. It needs your graphical session to reach the
clipboard, so start it from there, not as a system service. On Linux, a daemon
started over SSH or from a text console connects to the other devices, but
`rclinc status` shows `clipboard  none` and nothing is copied or pasted.

On every other device, start the daemon too:

```bash
rclinc daemon
```

Then pair them. On a device that is already in the group:

```bash
rclinc pair start
```

It shows a six-digit code that is valid for five minutes and for one attempt.
If both devices are on the same local network, enter it on the new one and choose a name
for it:

```bash
rclinc pair join 123456 --name desktop
```

**A code alone only works within one local network.** Devices on different networks cannot
see each other. There, also name the member with its id, as in the second command that
`rclinc pair start` shows:

```bash
rclinc pair join 123456 --name desktop --peer <id of the member>
```

The name cannot be changed later. Without `--name`, the device is called `device-` and the
beginning of its id, which is hard to tell apart when you want to revoke one.

Where even that does not find it, [give its address as well](#networks-without-discovery).

### Pairing by hand

This way does not use a code. You carry the ids of both devices yourself.

1. On the new device, `rclinc id` shows its id.
2. On a member: `rclinc peers add <id of the new device> --name desktop`
3. On the new device: `rclinc join <id of the member>`

A new device is trusted by all members at once. `rclinc events` shows on every
device who joined and who let it in.

## Commands

| Command | Effect |
| --- | --- |
| `rclinc init [--name <name>]` | Found a new group with this device |
| `rclinc id [--addr]` | Show the id of this device, with `--addr` followed by each of its addresses |
| `rclinc daemon` | Run the daemon in the foreground |
| `rclinc status` | Backend and its health, members, how each is connected, counters |
| `rclinc peers` | List the members |
| `rclinc peers add <device> --name <name>` | Add a device by hand |
| `rclinc peers set-addr <id> <address>` | Say where a member is; `--clear` instead of the address forgets it |
| `rclinc pair start` | Show a pairing code and wait for the new device; Ctrl-C makes the code void |
| `rclinc pair join <code> [--name <name>] [--peer <device>]` | Enter a pairing code on the new device. Without `--peer`, both must be on the same local network |
| `rclinc join <device>` | Join the group of a member that added this device by hand |
| `rclinc history [--show]` | List the history; the texts only with `--show`. Images are described in one line |
| `rclinc copy <number>` | Put a text or an image from the history into the clipboard again; 1 is the newest |
| `rclinc pick` | Choose a text or an image from the history in a menu and copy it again; type to search |
| `rclinc copy --hash <prefix>` | The same, by the beginning of the hash that `history` shows |
| `rclinc pause [--for <time>]` | Stop sending and receiving, for a time such as `90s`, `30m` or `2h`, or until `resume` |
| `rclinc resume` | End the pause |
| `rclinc service install` | Start the daemon now and at every login; also `status`, `stop`, `restart` and `uninstall` |
| `rclinc reset` | Give this device a new identity, for example to join again after it was revoked |
| `rclinc doctor` | Check what may keep rclinc from working, and say what to do about it |
| `rclinc doctor --notify` | Show a notification, to see whether they reach you |
| `rclinc clear` | Clear the history on all devices |
| `rclinc revoke <id> [--cascade]` | Remove a member for good, with `--cascade` also everything it introduced |
| `rclinc events` | Recent joins, revocations and refused connections |
| `rclinc check-update` | Ask GitHub once whether there is a newer version |
| `rclinc push` | Send the text on standard input, as if it had been copied here |

`<device>` is an id, or an id with an address: `<id>@<ip>:<port>`. For IPv6, the
address is written `[<ip>]:<port>`.

`status` and `peers` show for each connected member whether data travels straight
to it (`direct`) or through a relay (`relay`), and how long the way there and back
takes. Most connections between networks start on a relay and turn direct after a
moment.

`push` sends everything up to the end of the input unchanged, for example
`rclinc push < notes.txt`. `rclinc push <text>` works too, but not for anything
private: the text stays in the history of your shell, and other programs and users
on the computer can see it in the list of processes.

`copy` treats an older text as if you had copied it once more: it becomes the newest
entry on all devices. The newest entry itself only goes to the clipboard of this
device. The command prints length and hash, not the text. If an image is not on this device,
it is fetched first, and the command waits for that. No command prints the bytes of an image.

`pick` uses the other screen of the terminal, so the texts are not among the lines you can
scroll back to. [docs/LAUNCHERS.md](docs/LAUNCHERS.md) shows how to choose in a window
instead. On a terminal, all commands show control characters in texts as symbols; in files
and pipes they stay as they are.

A pause goes on after a restart of the daemon. During it, the history still follows the
other devices, but nothing goes to the clipboard, and what you copy stays here: it is
not sent later either. When the pause ends, the clipboard stays as it is.
[`sync.direction`](#settings) does the same for one direction permanently. Revocations
and `clear` always take effect at once, whatever is set. `push` does not work while
nothing is sent, and `copy` then only writes to the clipboard here.

`doctor` changes nothing, and ends with exit code 1 if a check fails. Its output never
contains texts from the clipboard. With `--redact` it also hides ids, names, addresses and
your home directory, so you can put it into a public bug report. Look through it before you
do: it cannot recognise everything that is private to you. `status` and `peers` show
addresses, too, and have no such option.

If two devices cannot talk to each other because their versions of rclinc do not fit, `peers`,
`status` and `doctor` say so. 0.1.0, 0.1.1, 0.2.0 and 0.2.1 fit together; `peers` shows the version
of each device from 0.2.0 on.

`status`, `peers`, `history`, `events`, `doctor` and `check-update` print JSON with `--json`, for scripts. The
fields are described in [docs/JSON.md](docs/JSON.md); they are stable, unlike the text
for people.

All commands accept `--data-dir <dir>`.

### Log

The environment variable `RCLINC_LOG` controls the log, for example
`RCLINC_LOG=debug`. rclinc never logs texts.

The libraries rclinc uses do not know what is confidential, so whatever `RCLINC_LOG`
says, their messages are shown up to the level `info` only. To look into connection
problems, `RCLINC_LOG_DEPENDENCIES=debug` allows their `debug` messages in addition:

```bash
RCLINC_LOG=debug RCLINC_LOG_DEPENDENCIES=debug rclinc daemon
```

The daemon then starts with a warning: check such a log before you share it. There
is no other value, and no way to see `trace` messages of libraries.

## Settings

`config.toml` in the data directory. The file is optional, and so is every line
in it; these are the defaults:

```toml
[clipboard]
backend = "auto"   # auto, none, x11, data-control, gnome, windows, macos

[sync]
direction = "both"   # both, send-only, receive-only
# images = false       # only share texts; 0.1 does not know this line

[notify]
enabled = true     # tell you about changes to the group, on Linux and macOS

[windows]
exclude_from_history = false   # keep received texts out of Win+V

[gui]              # only for the graphical interface
# language = "zh-TW"      # en or zh-TW; by default that of the system
hide_previews = false   # show the history only on request
# check_updates = false   # do not ask GitHub for new versions; 0.1.0 does not know this line

[discovery]
mdns = true        # find devices on the local network
dns = true         # find devices anywhere through iroh's public DNS service

[relay]
mode = "default"   # default, disabled, custom
# urls = ["https://relay.example.com"]   # only with mode = "custom", https only

[network]
# bind = "0.0.0.0:7420"   # listen on one address with a fixed port
```

Restart the daemon after changes.

The default data directory is `~/.local/share/rclinc` on Linux,
`~/Library/Application Support/rclinc` on macOS and
`%LOCALAPPDATA%\rclinc\data` on Windows. It contains the private key
(`identity.key`), the member list and the settings. Anybody who gets the key can
act as this device.

## Networks without discovery

Some networks block mDNS, and you may not want to use public servers. Then tell the
devices where the others are. The addresses must stay the same, so give every device a
fixed IP in your router, and a fixed port in `config.toml`:

```toml
[network]
bind = "0.0.0.0:7420"

[discovery]
mdns = false
dns = false

[relay]
mode = "disabled"
```

1. On the member, `rclinc id --addr` prints a line for every address it has. Take the
   one the new device can reach.
2. On the new device: `rclinc pair join 123456 --peer <id>@192.168.1.20:7420`
3. For every other member, on one of the two devices:
   `rclinc peers set-addr <id> 192.168.1.30:7420`

One of two devices has to know the address of the other. Each device keeps its own
list; it is stored on disk and never sent to anyone. `rclinc peers` shows it.

An address only says where to look. The device there must still prove its key. If it is
somebody else, `rclinc events` shows a warning and nothing is sent. After such a mistake
it can take a little more than a minute until the right address works. Automatic
discovery, if it is on, continues next to the addresses.

`id --addr` only knows the addresses of the computer itself. Behind a router, others
need the router's public address and a port forwarded to this device.

## Your own relay

By default, devices that cannot reach each other directly use the public relays of
iroh. They only see encrypted data, but they learn ids and IP addresses, and their
traffic is limited. To use your own relays instead, on every device:

```toml
[relay]
mode = "custom"
urls = ["https://relay.example.com"]
```

**All members have to list the same relays.** A device looks for the others at the
relays in its own list, so with different lists they may never meet. With the same
list, devices find each other even with `mdns = false` and `dns = false`.

rclinc has no relay of its own. iroh's documentation explains
[how to run one](https://docs.iroh.computer/iroh-services/relays/self-hosted). This has
been tested only with a relay inside the automated tests.

## Starting automatically

```bash
rclinc service install
```

starts the daemon now and whenever you log in. It needs no administrator rights and runs
only while you are logged in, because the clipboard belongs to your session. Look at what
it would do first with `--dry-run`; `rclinc service status` and `rclinc service uninstall`
do what they say.

- macOS: a launchd agent, see [packaging/macos](packaging/macos/README.md)
- Linux: a systemd user unit, see [packaging/linux](packaging/linux/README.md)
- Windows: an entry in the key `Run` of the registry for `rclinc-background.exe`, which
  starts the daemon without a window. It has to be next to `rclinc.exe`.

The daemon then writes its log to `daemon.log` in the data directory. When it reaches 5 MiB,
its content moves to `daemon.log.1`, replacing the one before. If a library that rclinc uses
repeats a message more than five times within a minute, a single line tells how many were
left out.

On macOS and GNOME, the daemon has come back after logging out and in again, and on Windows
after a restart of a virtual machine. On other desktops, the command has only run on machines
of the CI.

## Firewall

`rclinc doctor` shows which members connect directly. It cannot see whether a firewall
blocks something.

rclinc uses QUIC, which runs over UDP. Dialing out normally works, but on the
same network at least one of the two has to accept incoming packets for a direct
connection. If neither does, a relay can help, unless you turned relays off. What
`rclinc status` shows for a connected member tells which way it is: `direct` or
`relay`.

By default the port is a different one after every start. To open a port in a
firewall, choose a fixed one in `config.toml` and restart the daemon:

```toml
[network]
bind = "0.0.0.0:7420"
```

This listens on IPv4 only. Finding devices on the local network also needs mDNS,
which is UDP port 5353.

- **macOS, Local Network permission:** this is separate from the firewall. A daemon
  that runs at login needs it: System Settings, Privacy & Security, Local Network,
  turn on `rclinc`. A daemon started from Terminal is allowed automatically
  ([Apple's technote](https://developer.apple.com/documentation/technotes/tn3179-understanding-local-network-privacy)).
  Without the permission, devices on the same network may not find each other. macOS
  recognises programs by their signature, and your own build has no proper one, so
  look here again after an update.
- **macOS, firewall:** System Settings, Network, Firewall, Options. Click the add button,
  choose the program `rclinc` and allow incoming connections
  ([Apple's guide](https://support.apple.com/guide/mac-help/block-connections-to-your-mac-with-a-firewall-mh34041/mac)).
  Apple does not document how the firewall treats programs without a signature
  such as your own build, whether the permission survives a new build, and
  whether all of this applies to UDP. If devices find each other but do not
  connect, look here first.
- **Windows:** the firewall blocks incoming traffic by default and may ask when
  the program runs for the first time. An answer from a user who is not an
  administrator creates rules that block, whatever the answer is
  ([Microsoft's guide](https://learn.microsoft.com/en-us/windows/security/operating-system-security/network-security/windows-firewall/rules)).
  As an administrator, in PowerShell, with your path:

  ```powershell
  New-NetFirewallRule -DisplayName "rclinc" -Direction Inbound -Program "C:\Tools\rclinc.exe" -Protocol UDP -Action Allow -Profile Private
  ```

- **Windows, public networks:** the rule above only counts in networks that Windows treats as
  private, and it may treat your own as public. Without a rule for them, nobody can dial this
  device there. It can still dial others, so a direct connection comes about if the other
  device accepts incoming packets, but not between two Windows computers that both block them.
  `Get-NetConnectionProfile` shows the category. If the network is your own, choose
  "Private network" in its properties, in Settings, Network & internet. Leave networks of
  others public.

- **Linux:** depends on the distribution. With the port from above,
  `sudo ufw allow 7420/udp` for ufw, or
  `sudo firewall-cmd --permanent --add-port=7420/udp` and
  `sudo firewall-cmd --reload` for firewalld.

## Clipboard backends

| Backend | Used on | Notices changes | Made to recognise as sensitive |
| --- | --- | --- | --- |
| `gnome` | GNOME on Wayland | through a [GNOME Shell extension](gnome-extension/README.md) that the Debian package contains | `x-kde-passwordManagerHint` |
| `data-control` | KDE Plasma, Sway, Hyprland and others on Wayland | events | `x-kde-passwordManagerHint` |
| `x11` | X11, and as a fallback on Wayland | events | `x-kde-passwordManagerHint`, if the program tells its formats |
| `windows` | Windows | events | the three formats Windows defines for this |
| `macos` | macOS | twice a second | the three markers from [nspasteboard.org](https://nspasteboard.org) |
| `none` | no display | never | |

- Whether sensitive content is really recognised has only been confirmed on macOS and
  GNOME, and on Windows with a test program that marks it, see [What has been verified](#what-has-been-verified).
- Plain text up to 1 MiB and [images](#images) are shared. Files are ignored.
- What was in the clipboard before the daemon started is not shared.
- **Windows:** of several things copied within a tenth of a second, only the last one is shared.
  Line breaks (`\r\n`) are converted to those of the other systems (`\n`), and back.
- `rclinc status` shows `degraded` and a reason if a backend works only partially.
- **Linux:** what came from another device disappears from the clipboard when the daemon stops,
  because on Linux the program that provided it also has to hand it out.
- **GNOME:** without the extension rclinc falls back to X11 and misses most copies
  made in Wayland programs. Flatpak and AppImage packages cannot register the
  extension.
- **macOS:** the system may ask whether rclinc may read the clipboard, and whether
  it may accept network connections. If you refused the first one, allow it in
  System Settings under Privacy & Security, Paste from Other Apps.

## Security

- Every device has its own key, and its public half is the id. A connection only
  works with the device that owns the key.
- Before any message is exchanged, both sides check that the other one is a
  member. Everybody else is refused.
- The member list consists of signed records that can be added but never removed.
  A revoked device can never come back with the same key.
- Relays only pass on encrypted data. iroh's public services do learn the ids and IP
  addresses of your devices; turn them off with `discovery.dns = false` and
  `relay.mode = "disabled"`.
- With mDNS on, everybody on the local network can see that rclinc is running,
  together with the id of the device.

- When a device joins or is removed, when this device is removed, and when pairing fails,
  a notification tells you, on Linux and macOS. **Look at them:** every member can add
  devices, and all others trust those at once. Notifications contain names and the first
  digits of ids, never what was copied. There are at most five a minute; one more sums up the rest.
  Refused connections are only listed by `rclinc events`, because any stranger on the same
  network could cause them.

### Known limitations

The first version accepts these risks:

- The default settings use iroh's public DNS service and relays. They cannot see
  any clipboard content, but learn the ids and IP addresses of your devices. Turn
  them off with `discovery.dns = false` and `relay.mode = "disabled"`, see
  [Networks without discovery](#networks-without-discovery).
- **Security software of a company may block these services and raise an alarm.** On a
  computer that a company manages, ask its IT department before you use rclinc, and turn
  them off if all your devices are in one network. `rclinc doctor` tells if they are blocked.
- The protocol may still change, and different versions are not guaranteed to work
  together for ever. 0.2 works with 0.1, except for images.
- Windows support is experimental: nobody has used rclinc on a physical computer with
  Windows yet.
- The programs are not signed. macOS blocks them after a download until you allow them, and
  Windows warns. Programs that you compiled yourself are not affected, see
  [docs/INSTALL.md](docs/INSTALL.md).
- On Windows, only the app shows notifications, not the daemon by itself. `rclinc events`
  lists the same events.
- An older version cannot read the `state` file of a newer one. The newer one keeps the old
  file as `state.format-<number>.backup`, but that knows nothing of members added or
  revoked since. Versions before 0.1.0 say `has an unknown format`.
- A member whose address was wrong stays unreachable for about a minute after you
  corrected it.
- A pause ends by the clock of the computer. If that clock is changed, the pause ends
  earlier or later.
- On Windows, tests confirm that the access lists of the control channel and of
  `identity.key` name nobody but you, and a second account without special rights could
  not get in. Administrators can always give themselves access.
- Any member can revoke other members. A stolen device can throw out the others,
  which forces you to pair them again but does not leak data.
- A member that is offline learns about a revocation only when it connects to
  another member. Until then, the revoked device can still connect to it, and may
  introduce new devices through it. Use `--cascade` once you notice.
- Revoking cannot take back data and keys that are already on the revoked device.
  What it copied disappears from the history of all members, but what is already in a
  clipboard stays there.
- The `spake2` crate, used for pairing with a code, has not been independently
  audited. Pairing by hand does not use it.
- Any member can use up the logical clock of the whole group by sending the
  largest possible timestamp. No device can copy, clear, add or revoke after
  that; `rclinc status` counts the dropped copies. Nothing is leaked. The way out
  is a new group, see below.

### Starting over with a new group

This is needed if the logical clock is used up, and useful if you no longer trust
the member list. Do it on **every** device you want to keep, and leave out the one
you suspect:

```bash
rclinc reset
```

This shows what it is going to delete and asks before it does. `--dry-run` only shows it. If
a service runs the daemon, it runs again afterwards; otherwise start `rclinc daemon`. Then
found a group on one device with `rclinc init` and pair the others with it, as in the quick
start.

**A single device that has been revoked** also needs a new identity to get back into its
group, because a revocation cannot be undone. Run `rclinc reset` only there, then pair it
like a new device. The same goes for a device that should leave its group for another one,
because groups cannot be merged. The app does both in one step, with "Connect this computer to
my other devices".

By hand, the same takes these steps:

1. Stop the daemon. If a service runs it, use `rclinc service uninstall`, so that it stays
   off.
2. Delete `identity.key`, then `state`, then every `state.format-*.backup` from the data
   directory. Keep `config.toml`. All of them have to go: with the old key and another state,
   timestamps could be used twice. A daemon that finds a key and a state of different devices,
   or only one of the two, therefore does not start and leaves both as they are.
3. Start the daemon again, or run `rclinc service install`. The device now has a new id.

Also good to know:

- rclinc wipes texts and images from memory as far as it can when they leave the history.
  The operating system may still write memory to disk when it swaps or
  hibernates, and libraries, the clipboard itself and other programs keep copies
  of their own. Use full disk encryption.
- Sensitive content is recognised only if the program marks it. On X11 a program
  may not tell its formats; such texts are shared, and `rclinc status` counts them
  as `unchecked`.
- On GNOME, texts and images pass over the session bus. Programs of the same user that
  monitor the whole bus can see them.
- Every program of the same user can use the clipboard and the control channel of
  the daemon.

## Development

| Path | Content |
| --- | --- |
| `crates/rclinc-core` | All rules, without any I/O |
| `crates/rclinc-net` | Connections, membership check, pairing protocol |
| `crates/rclinc-clipboard` | Clipboard backends and everything else that depends on the platform |
| `crates/rclinc-client` | Talks to a running daemon, or to a node in the same process |
| `crates/rclinc-node` | One device: drives the rules, the connections, the clipboard and the files |
| `crates/rclinc-daemon` | The program, a node that others can ask |
| `crates/rclinc-update` | Asks GitHub for the newest version, only for the interface and `check-update` |
| `crates/rclinc-ui-model` | What the graphical interface shows, in two languages, without a window |
| `crates/rclinc-gui` | The graphical interface, in a workspace of its own |
| `gnome-extension` | GNOME Shell extension |
| `site` | The introduction site, published from `main` |

- `scripts/check.sh` checks format and lints and runs all tests. It neither
  touches your clipboard nor contacts anything outside the local network.
- `scripts/check-gui.sh` does the same for the graphical interface, and shows every page for a
  moment. [docs/GUI.md](docs/GUI.md#building-it) describes how to build it.
- `scripts/check-multicast.sh` runs the tests in which devices find each other
  through mDNS.
- `scripts/interop.sh <tag>` lets this version and a released one talk to each other. It builds the
  released one first.
- `scripts/check-site.py` checks the introduction site.
- `scripts/package.sh` and `scripts/package-gui.sh` build the files of a release, and
  `scripts/update-formula.sh` updates the Homebrew formula. `docs/RELEASING.md` (in
  Chinese) describes how to publish a version.
- `scripts/cross-check.sh` type-checks the Linux and Windows backends.
- `scripts/check-extension.sh` tests the GNOME Shell extension; needs Node.js.
- `docs/PROTOCOL.md` describes what the devices say to each other.
- `docs/JSON.md` describes the output of `--json`.
- `docs/DECISIONS.md` explains choices and lists the dependencies.

## License

Licensed under either of Apache License 2.0 or MIT, at your option.
