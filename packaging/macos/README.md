# Starting rclinc at login on macOS

`local.rclinc.daemon.plist` is a template for a launchd agent. An agent runs as
your user, from login to logout.

**State: loaded on macOS 27.2.1.** The daemon runs, reaches the clipboard and
connects to another device. Not tried yet: whether it starts after logging out and
in again, and whether it comes back after a crash. `docs/VERIFY.md`, part 6,
describes how to try both.

## Install

`rclinc` has to be in your `PATH`, and the group should be set up already, because
the daemon asks for access to the clipboard and the network when it runs for the
first time. Stop a daemon that is still running.

Create the data directory and the directory for agents, if they do not exist:

```bash
rclinc id && mkdir -p ~/Library/LaunchAgents
```

Fill in the template. The paths must be absolute; launchd does not know `~`. The
command assumes the default data directory and paths without the characters
`|`, `&`, `<` and `>`:

```bash
sed -e "s|__PROGRAM__|$(command -v rclinc)|g" -e "s|__DATA_DIR__|$HOME/Library/Application Support/rclinc|g" packaging/macos/local.rclinc.daemon.plist > ~/Library/LaunchAgents/local.rclinc.daemon.plist
```

Check the result, then load it, which also starts the daemon:

```bash
plutil -lint ~/Library/LaunchAgents/local.rclinc.daemon.plist
```

```bash
launchctl bootstrap gui/$(id -u) ~/Library/LaunchAgents/local.rclinc.daemon.plist
```

`rclinc status` now shows `daemon     running`.

Then open System Settings, Privacy & Security, Local Network, and make sure that
`rclinc` is turned on. Programs started from Terminal have this permission
automatically, agents do not
([TN3179](https://developer.apple.com/documentation/technotes/tn3179-understanding-local-network-privacy)).
If you had to turn it on, restart the daemon as described below.

A few lines `error sending mDNS: No route to host` in the log right after the first
start were seen even though the permission was on in the end. If they keep coming,
check the permission. It may be lost when you install a new build, because macOS
recognises programs by their signature.

## Everyday use

Restart, for example after a change to `config.toml` or an update:

```bash
launchctl kickstart -k gui/$(id -u)/local.rclinc.daemon
```

The log is `daemon.log` in the data directory. It contains device ids and names,
but no texts. Nothing ever shortens it; delete it while the daemon is stopped if
it gets too long.

If the daemon ends with an error, launchd starts it again, by default at most once
every 10 seconds.

## Remove

```bash
launchctl bootout gui/$(id -u)/local.rclinc.daemon
```

```bash
rm ~/Library/LaunchAgents/local.rclinc.daemon.plist
```

## Sources

- `man launchd.plist` and `man launchctl` on macOS 27
- The values of `LimitLoadToSessionType`, which the manual page does not list:
  [Technical Note TN2083](https://developer.apple.com/library/archive/technotes/tn2083/_index.html)
