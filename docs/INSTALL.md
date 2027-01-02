# Installing, updating and removing the command line

**For most people, the app is easier: see [GUI.md](GUI.md).** It contains the command line. This
page is about installing `rclinc` alone, and about what concerns both: before an update, going
back, and removing everything.

**State:** `cargo install` has been tried on macOS and Linux. Nobody has tried the archives
of a release yet; the CI builds them and runs `rclinc --version` in them. Windows support is
experimental: it has only been tried in a virtual machine.

(*) **Homebrew:** the CI has installed 0.1.1 with the commands below on macOS with Apple silicon.
Nobody has tried it on a computer in use, on Linux or on a Mac with Intel.

| | macOS | Linux | Windows |
| --- | --- | --- | --- |
| [Homebrew](#homebrew) (*) | yes | not tried | – |
| [cargo install](#cargo) | recommended | recommended | recommended |
| [Download](#download) | [second choice](#downloads-on-macos) | yes | yes |

After installing, go on with the [quick start](../README.md#quick-start). When the devices
are paired, `rclinc service install` starts the daemon at every login, and
`rclinc doctor` tells whether something is missing.

On GNOME with Wayland, also install the [extension](../gnome-extension/README.md). None of
the ways below does that for you.

## Homebrew

This compiles rclinc on your computer, which took three to four minutes on the CI. The first
command tells Homebrew where the formula is, and is only needed once:

```bash
brew tap vito-lin-dev/rclinc https://github.com/vito-lin-dev/rclinc
```

```bash
brew install vito-lin-dev/rclinc/rclinc
```

The second one also makes Homebrew trust this one formula
([Homebrew on taps](https://docs.brew.sh/Taps)). If `rclinc` is there already, from the app or from
cargo, `command -v rclinc` shows which one the terminal uses.

- **Update:** `brew upgrade rclinc`, then `rclinc service install --replace` to restart the
  daemon.
- **Remove:** `rclinc service uninstall`, then `brew uninstall rclinc`.

## cargo

You need [Rust](https://rustup.rs/) and a C compiler: on macOS the Command Line Tools
(`xcode-select --install`), on Debian and Ubuntu the package `build-essential`, on Windows
the Build Tools for Visual Studio, which the installer of Rust offers.

```bash
cargo install --locked --git https://github.com/vito-lin-dev/rclinc.git rclinc-daemon
```

Add `--tag v0.1.0` for a certain version. From a local copy of the source code:

```bash
cargo install --locked --path crates/rclinc-daemon
```

Both put the programs into `~/.cargo/bin`. `rclinc-background` is only of use on Windows.

- **Update:** on Windows, run `rclinc service uninstall` first, because Windows does not
  replace a program that is running. Then run the same command again. If it says that the
  version is installed already, add `--force`. At the end,
  `rclinc service install --replace` restarts the daemon.
- **Remove:** `rclinc service uninstall`, then `cargo uninstall rclinc-daemon`.

## Download

The [releases](https://github.com/vito-lin-dev/rclinc/releases) have one archive for each
system:

| System | Archive |
| --- | --- |
| macOS, Apple silicon | `rclinc-<version>-aarch64-apple-darwin.tar.gz` |
| macOS, Intel | `rclinc-<version>-x86_64-apple-darwin.tar.gz` |
| Linux, x86-64 | `rclinc-<version>-x86_64-unknown-linux-gnu.tar.gz` |
| Windows, x86-64 | `rclinc-<version>-x86_64-pc-windows-msvc.zip` |

Compare the checksum with the one in `SHA256SUMS`. This finds damaged files; it does not
prove who made them, because both come from the same place.

```bash
shasum -a 256 rclinc-*.tar.gz
```

In PowerShell:

```powershell
Get-FileHash rclinc-*.zip
```

Unpack the archive and move the program to a place where it can stay, because the service
starts it from there: for example `~/.local/bin/rclinc`, or `C:\Tools\rclinc.exe`. On
Windows, `rclinc-background.exe` has to be in the same directory. The program for Linux is
built on the CI's current Ubuntu; if yours says that a version of `GLIBC` is missing, use
[cargo](#cargo).

- **Update:** `rclinc service uninstall`, replace the files, `rclinc service install`.
- **Remove:** `rclinc service uninstall`, then delete the files.

### Downloads on macOS

The programs are not signed by Apple's standards, so macOS is expected to block them when
they were downloaded with a browser. **A program that cargo compiled on your own computer was
not downloaded, so this does not concern it.** That is why that way comes first.

To allow a blocked program ([Apple's guide](https://support.apple.com/en-us/102445)):

1. Try to run it once, and close the message.
2. Open System Settings, Privacy & Security, and scroll down.
3. Click Open Anyway, and confirm it when macOS asks again.

Apple warns that programs without a signature and without its check for malware can harm
your computer and expose your data. Do it only if you are certain where the program comes
from and that nobody has changed it.

Nobody has tried these steps with an archive. With the app of the candidate `v0.1.0-rc.1`, they
worked on macOS 27.2.1, see
[GUI.md](GUI.md#what-macos-says-about-an-app-that-is-not-signed). What the owner also saw there,
with Apple silicon and a program compiled on the same Mac: neither a start by hand nor one by
launchd led to a question about the firewall or the clipboard, nor did replacing the
program by a new build, and texts travelled both ways between that Mac and a Linux computer
in the same network. This has two limits. It is not known which of the two had opened the
connection, so it does not show that the firewall lets incoming connections through. And it
says nothing about downloaded programs.

## Finding out about new versions

The app asks GitHub once a day and tells you. [GUI.md](GUI.md#new-versions) says what is sent and
how to turn that off. On the command line, nothing is asked by itself; do it with:

```bash
rclinc check-update
```

Neither of them downloads or installs anything. 0.1.0 cannot do this yet, so update that one by
hand once.

## Before an update

Stop the daemon and copy the data directory first:

| System | Data directory |
| --- | --- |
| macOS | `~/Library/Application Support/rclinc` |
| Linux | `~/.local/share/rclinc` |
| Windows | `%LOCALAPPDATA%\rclinc\data` |

The copy contains the private key of the device. Keep it where nobody else can read it,
delete it when you no longer need it, and never use it on a second computer.

A new version converts the file `state` if its format has changed, and keeps the old one
next to it as `state.format-<number>.backup`. [CHANGELOG.md](../CHANGELOG.md) says which
versions can talk to each other. `rclinc --version` shows the protocols.

You need not update all computers at once if they share a protocol, as 0.1.0, 0.1.1, 0.2.0 and
0.2.1 do. Devices with 0.1 go on sharing texts with those that have 0.2, but get no images. If they
do not share one, the devices stay in the group, but nothing travels between them until the older
one is updated. `rclinc peers`, `rclinc doctor` and the page "Devices" then say that the version is
the reason. 0.1.0 does not say that.

## Going back to an older version

An older version refuses to start with a newer `state` and leaves it as it is. To go back:

1. Stop the daemon: `rclinc service uninstall`, or Ctrl-C.
2. In the data directory, move `state` away and rename `state.format-<number>.backup` to
   `state`. If there are several, take the one with the highest number at the end of its
   name; without a number at the end it is the oldest. **If the older version is 0.1.0 or later,
   leave out this step:** the format is the same, and a backup would be from an even older version.
3. To go back to 0.1.0 or 0.1.1, delete the line with `images` below `[sync]` in `config.toml`, if
   there is one, or turn "Share images" on again before the first step. Neither knows this
   setting, and they would not start.
4. To go back to 0.1.0, also delete the line with `check_updates`, if there is one, or turn
   "Look for new versions automatically" on again before the first step. 0.1.0 does not know this
   setting and would not start.
5. Install the older version and start it. On GNOME, also log out and in again. Versions before
   0.1.0 do not know `rclinc service`. Start those with `rclinc daemon`, or in the way you did
   before.

**After step 2, let the device connect to the others before you copy anything.** The old `state` also
brings back an old clock. Until the others have told the device the present one, what you
copy can count as older than what they already have. Members that joined or were revoked
since the update come back in the same way.

## Removing everything

Removing the program leaves the data directory. Run `rclinc revoke` for this device on
another member first, then delete the directory. It contains the private key, the list
of members, your settings and the log.
