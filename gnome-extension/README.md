# GNOME Shell extension for rclinc

On GNOME with Wayland, programs cannot watch the clipboard in the background.
This extension does it inside GNOME Shell and passes new text to the rclinc
daemon over D-Bus. It also puts texts from the daemon into the clipboard.

- Made for GNOME Shell 46 (`shell-version` in `metadata.json`).
- Only needed for GNOME on Wayland. X11 sessions and other desktops work
  without it.
- Without the extension the daemon falls back to X11 through XWayland and shows
  `degraded` in `rclinc status`. It then misses most copies made in Wayland
  programs.

**State: works in GNOME Shell 46.0 on Wayland,** copying and pasting in both
directions, tried from a terminal. That covers the first two of the manual tests
below and most of the third; please go through the others, above all sensitive
content and the two about strangers. That was the version before `ClipboardChanging`
was added, see [Updating](#install). The logic is also covered by unit tests with
stand-ins for GNOME's libraries.

## Install

```bash
mkdir -p ~/.local/share/gnome-shell/extensions/rclinc@localhost
cp extension.js metadata.json ~/.local/share/gnome-shell/extensions/rclinc@localhost/
```

Log out and in again; on Wayland GNOME Shell finds new extensions only when it
starts. Then:

```bash
gnome-extensions enable rclinc@localhost
gnome-extensions info rclinc@localhost     # State: ACTIVE (or ENABLED)
```

Start `rclinc daemon` after that. It looks for the extension only while it
starts, for up to five seconds.

**Updating:** copy both files again, then log out and in again. The daemon also works
with an older extension, but then a text copied right before `rclinc resume` can still be
sent.

To remove it, run `gnome-extensions uninstall rclinc@localhost`.

Packages in the Flatpak or AppImage format cannot register a GNOME Shell
extension. It has to be installed separately as described here.

## Manual tests

Watch the log of the extension in one terminal:

```bash
journalctl --user -f -o cat /usr/bin/gnome-shell | grep -i rclinc
```

1. **Backend.** `rclinc status` shows `clipboard  gnome (ok)`.
2. **Copying.** Copy a text in a Wayland program such as the GNOME text editor.
   `rclinc history --show` lists it first.
3. **Writing.** Run `rclinc push hello` on another paired device. Pasting on
   this one gives `hello`, and the history has only one entry for it.
4. **Sensitive content.** Copy a password from KeePassXC. The history does not
   change, and `dropped` in `rclinc status` counts one more sensitive text.
5. **Mouse selection.** Selecting a text without copying it changes nothing.
6. **Size.** Copy a text of more than 1 MiB. The history does not change.
7. **Strangers cannot write.** This has to fail with `AccessDenied`:

   ```bash
   gdbus call --session --dest org.gnome.Shell \
       --object-path /org/gnome/Shell/Extensions/Rclinc \
       --method org.gnome.Shell.Extensions.Rclinc.WriteText "from a stranger"
   ```

8. **Strangers cannot inject texts.** This has to fail with `AccessDenied` too:

   ```bash
   gdbus call --session --dest org.rclinc.Daemon1 \
       --object-path /org/rclinc/Daemon1 \
       --method org.rclinc.Daemon1.ClipboardChanged "from a stranger" false
   ```

9. **Nobody can read.** `gdbus introspect` with the two destinations and paths
   above lists `WriteText`, `ClipboardChanging`, `ClipboardChanged` and
   `ExtensionReady`, and none of them returns anything.
10. **Locking the screen.** GNOME unloads extensions while the screen is locked.
    Run `rclinc push locked` on another device during that time, unlock, and
    paste: you get `locked`.
11. **Restarting the daemon.** Stop and start `rclinc daemon`; copying works again
    without touching the extension.
12. **Disabling.** After `gnome-extensions disable rclinc@localhost`, a text
    pushed from another device turns `rclinc status` to `degraded` within five
    seconds. Enable the extension again: the text is in the clipboard and the
    status is `ok`.

## Development

`scripts/check-extension.sh` checks the syntax and runs the unit tests. It needs
Node.js 22.15 or newer.

D-Bus interfaces:

| Side | Name | Path | Methods |
| --- | --- | --- | --- |
| Extension | `org.gnome.Shell` | `/org/gnome/Shell/Extensions/Rclinc` | `org.gnome.Shell.Extensions.Rclinc.WriteText(s)` |
| Daemon | `org.rclinc.Daemon1` | `/org/rclinc/Daemon1` | `org.rclinc.Daemon1.ClipboardChanging()`, `ClipboardChanged(sb)`, `ExtensionReady()` |

The description of the extension's interface also contains its version, which
`rclinc doctor` compares. It is an annotation, not a method or property.

Each side compares the sender of a call with the bus address of the other one.
The bus fills in the sender, so it cannot be forged. Programs of the same user
that monitor the whole session bus, like `dbus-monitor`, can still see the texts
that pass between the two.
