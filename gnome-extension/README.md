# GNOME Shell extension for rclinc

On GNOME with Wayland, programs cannot watch the clipboard in the background.
This extension does it inside GNOME Shell and passes new texts and images to the
rclinc daemon over D-Bus. It also puts those from the daemon into the clipboard.

- Made for GNOME Shell 46 (`shell-version` in `metadata.json`).
- Only needed for GNOME on Wayland. X11 sessions and other desktops work
  without it.
- Without the extension the daemon falls back to X11 through XWayland and shows
  `degraded` in `rclinc status`. It then misses most copies made in Wayland
  programs.

**State:** with 0.1.0, a person copied and pasted texts in both directions in GNOME
Shell 46.0 on Wayland, from a terminal, and with 0.2.0 images in both directions. The
present version is tried on the CI, in a real GNOME Shell 46 without a screen: texts and
images in both directions, marked ones, large ones, and that nothing written here is
reported as new. Please go through the manual tests below. The logic is also covered by unit tests
with stand-ins for GNOME's libraries.

## Install

**If you use the Debian package of the app, do not copy anything.** It contains the extension, and the
app turns it on. A copy in the home directory would be used instead of the one from the
package, also after an update. The app and `rclinc doctor` say if that is so, and the app can
remove that copy.

Without the package:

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

**Updating:** copy both files again, then **log out and in
again**. GNOME Shell goes on using the old one until then.

- A daemon of 0.2 with the extension of 0.1: texts work, images do not. `rclinc status`
  shows `degraded` with the reason, and `rclinc doctor` and the app say what to do.
- The extension of 0.2 with a daemon of 0.1 behaves like the old one.
- The extensions of 0.2.0 and 0.2.1 have the same version number, 2, because what they can do is the
  same. Nothing tells you to log in again after this update, but a correction only counts after that.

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
   above lists `WriteText`, `WriteImage`, `ReportImages`, `ClipboardChanging`,
   `ClipboardChanged`, `ImageChanged`, `ImageTooLarge` and `ExtensionReady`, and none
   of them returns anything.
10. **Locking the screen.** GNOME unloads extensions while the screen is locked.
    Run `rclinc push locked` on another device during that time, unlock, and
    paste: you get `locked`.
11. **Restarting the daemon.** Stop and start `rclinc daemon`; copying works again
    without touching the extension.
12. **Disabling.** After `gnome-extensions disable rclinc@localhost`, a text
    pushed from another device turns `rclinc status` to `degraded` within five
    seconds. Enable the extension again: the text is in the clipboard and the
    status is `ok`.
13. **Images.** Take a screenshot into the clipboard. `rclinc history` lists one
    image, and it can be pasted on another device. **It stays one entry:** if more
    appear by themselves, run `rclinc pause` and report it.
14. **An image from another device.** It can be pasted here, and the history has only
    one entry for it.
15. **Files.** Copy a picture file in the file manager. The history does not change.

## Development

`scripts/check-extension.sh` checks the syntax and runs the unit tests. It needs
Node.js 22.15 or newer.

D-Bus interfaces:

| Side | Name | Path | Methods |
| --- | --- | --- | --- |
| Extension | `org.gnome.Shell` | `/org/gnome/Shell/Extensions/Rclinc` | `org.gnome.Shell.Extensions.Rclinc.WriteText(s)`, `WriteImage(ay)`, `ReportImages(b)` |
| Daemon | `org.rclinc.Daemon1` | `/org/rclinc/Daemon1` | `org.rclinc.Daemon1.ClipboardChanging()`, `ClipboardChanged(sb)`, `ImageChanged(ay)`, `ImageTooLarge()`, `ExtensionReady()` |

The description of the extension's interface also contains its version, which
`rclinc doctor` compares: 2 since 0.2.0. It is an annotation, not a method or property.

An image is a PNG file and an ordinary argument of a call, up to 16 MiB. Nothing is written
to disk on the way. The extension only reads images after the daemon has asked for them with
`ReportImages(true)`, and forgets that when the daemon ends.

Each side compares the sender of a call with the bus address of the other one.
The bus fills in the sender, so it cannot be forged. Programs of the same user
that monitor the whole session bus, like `dbus-monitor`, can still see the texts
and images that pass between the two.
