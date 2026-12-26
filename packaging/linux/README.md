# Starting rclinc at login on Linux

```bash
rclinc service install
```

does everything described here. `rclinc service install --dry-run` only shows it, and
`rclinc service uninstall` removes it.

It writes a systemd user unit to `~/.config/systemd/user/rclinc.service`. The unit
belongs to `graphical-session.target`, so the daemon starts and stops with the graphical
session. [`rclinc.service`](rclinc.service) is the same unit with placeholders, for those
who prefer to do it by hand. A test makes sure that both stay the same.

**State:** a unit filled in by hand has been loaded on GNOME 46 with Wayland. The command
has only run on a machine of the CI without a desktop. Not tried yet: whether the daemon
starts after logging out and in again, and other desktops. `docs/VERIFY.md` describes how
to try it.

## Before

- Set the group up first, and stop a daemon that is still running.
- On GNOME, install the [extension](../../gnome-extension/README.md) first. The daemon
  looks for it only while it starts.
- Your desktop has to use the target. This must print `active`:

  ```bash
  systemctl --user is-active graphical-session.target
  ```

  If it does not, use the autostart settings of your desktop to run `rclinc daemon`
  instead.

## If you have filled in the template before

`rclinc service install` notices that and changes nothing. Add `--replace` to use its own
version. The log is then `daemon.log` in the data directory instead of the journal. When it
reaches 5 MiB, the daemon moves its content to `daemon.log.1`, replacing the one before.

## Everyday use

Restart, for example after a change to `config.toml` or an update:

```bash
systemctl --user restart rclinc.service
```

`rclinc service status` shows where the log is. It contains device ids and names, but no
texts. Nothing ever shortens it; delete it while the daemon is stopped if it gets too long.

If `rclinc status` shows `none` or `degraded` for the clipboard, the daemon does not know
your display. Compare this with the same variables in a terminal:

```bash
systemctl --user show-environment | grep -E '^(DISPLAY|WAYLAND_DISPLAY|XDG_CURRENT_DESKTOP|XDG_SESSION_TYPE)='
```

## Sources

- [systemd.special](https://www.freedesktop.org/software/systemd/man/latest/systemd.special.html)
  on `graphical-session.target` and `graphical-session-pre.target`
- [systemd.service](https://www.freedesktop.org/software/systemd/man/latest/systemd.service.html)
  and [systemd.syntax](https://www.freedesktop.org/software/systemd/man/latest/systemd.syntax.html)
