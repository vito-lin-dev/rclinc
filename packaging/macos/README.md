# Starting rclinc at login on macOS

```bash
rclinc service install
```

does everything described here. `rclinc service install --dry-run` only shows it, and
`rclinc service uninstall` removes it.

It writes a launchd agent to `~/Library/LaunchAgents/local.rclinc.daemon.plist`. An agent
runs as your user, from login to logout.
[`local.rclinc.daemon.plist`](local.rclinc.daemon.plist) is the same file with
placeholders, for those who prefer to do it by hand. A test makes sure that both stay the
same.

**State:** an agent filled in by hand has been loaded on macOS 27.2.1. The command has not
been tried on a real computer. Not tried yet either: whether the daemon starts after
logging out and in again, and whether it comes back after a crash. `docs/VERIFY.md`
describes how to try it.

## Before

Set the group up first, because the daemon may ask for access to the clipboard and the
network when it runs for the first time. Stop a daemon that is still running.

## After

Open System Settings, Privacy & Security, Local Network, and make sure that `rclinc` is
turned on. Programs started from Terminal have this permission automatically, agents do not
([TN3179](https://developer.apple.com/documentation/technotes/tn3179-understanding-local-network-privacy)).
If you had to turn it on, restart the daemon as described below.

A few lines `error sending mDNS: No route to host` in the log right after the first
start were seen even though the permission was on in the end. If they keep coming,
check the permission. It may be lost when you install a new build, because macOS
recognises programs by their signature.

## If you have filled in the template before

`rclinc service install` notices that and changes nothing. Add `--replace` to use its own
version.

## Everyday use

Restart, for example after a change to `config.toml` or an update:

```bash
launchctl kickstart -k gui/$(id -u)/local.rclinc.daemon
```

The log is `daemon.log` in the data directory. It contains device ids and names,
but no texts. When it reaches 5 MiB, the daemon moves its content to `daemon.log.1`,
replacing the one before, and goes on with an empty file.

If the daemon ends with an error, launchd starts it again, by default at most once
every 10 seconds.

## Sources

- `man launchd.plist` and `man launchctl` on macOS 27
- The values of `LimitLoadToSessionType`, which the manual page does not list:
  [Technical Note TN2083](https://developer.apple.com/library/archive/technotes/tn2083/_index.html)
