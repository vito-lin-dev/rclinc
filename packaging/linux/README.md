# Starting rclinc at login on Linux

`rclinc.service` is a template for a systemd user unit. It belongs to
`graphical-session.target`, so the daemon starts and stops with the graphical
session.

**State: loaded on GNOME 46 with Wayland.** The daemon runs, reaches the clipboard
and connects to another device. Not tried yet: whether it starts after logging out
and in again, and other desktops. `docs/VERIFY.md`, part 6, describes how to try it.

## Install

`rclinc` has to be in your `PATH`. Stop a daemon that is still running.

Your desktop has to use the target. This must print `active`:

```bash
systemctl --user is-active graphical-session.target
```

If it does not, use the autostart settings of your desktop to run `rclinc daemon`
instead.

Fill in the template. The command assumes a path without the characters `|`, `&`,
`"` and `%`:

```bash
mkdir -p ~/.config/systemd/user && sed "s|__PROGRAM__|$(command -v rclinc)|" packaging/linux/rclinc.service > ~/.config/systemd/user/rclinc.service
```

```bash
systemd-analyze --user verify ~/.config/systemd/user/rclinc.service
```

```bash
systemctl --user daemon-reload && systemctl --user enable --now rclinc.service
```

`rclinc status` now shows `daemon     running`. If `clipboard` shows `none` or
`degraded`, the daemon does not know your display. Compare this with the same
variables in a terminal:

```bash
systemctl --user show-environment | grep -E '^(DISPLAY|WAYLAND_DISPLAY|XDG_CURRENT_DESKTOP|XDG_SESSION_TYPE)='
```

On GNOME, install the [extension](../../gnome-extension/README.md) first. The daemon
looks for it only while it starts.

## Everyday use

Restart, for example after a change to `config.toml` or an update:

```bash
systemctl --user restart rclinc.service
```

Read the log. It contains device ids and names, but no texts:

```bash
journalctl --user -u rclinc.service
```

To use another data directory, add `--data-dir <dir>` before `daemon` in the unit.

## Remove

```bash
systemctl --user disable --now rclinc.service && rm ~/.config/systemd/user/rclinc.service && systemctl --user daemon-reload
```

## Sources

- [systemd.special](https://www.freedesktop.org/software/systemd/man/latest/systemd.special.html)
  on `graphical-session.target` and `graphical-session-pre.target`
- [systemd.service](https://www.freedesktop.org/software/systemd/man/latest/systemd.service.html)
