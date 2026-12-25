// Connects the clipboard of GNOME Shell to the rclinc daemon.
//
// The extension tells the daemon about new text and puts texts from the daemon
// into the clipboard. It deliberately has no method that reads the clipboard:
// any program in the session could call it.

import Gio from 'gi://Gio';
import GLib from 'gi://GLib';
import Meta from 'gi://Meta';
import St from 'gi://St';

import {Extension} from 'resource:///org/gnome/shell/extensions/extension.js';

const DAEMON_NAME = 'org.rclinc.Daemon1';
const DAEMON_PATH = '/org/rclinc/Daemon1';
const DAEMON_INTERFACE = 'org.rclinc.Daemon1';

const OBJECT_PATH = '/org/gnome/Shell/Extensions/Rclinc';
// The annotation tells the daemon whether both fit together. EXTENSION_VERSION in
// crates/rclinc-clipboard/src/gnome.rs has to be the same.
const INTERFACE = `
<node>
  <interface name="org.gnome.Shell.Extensions.Rclinc">
    <annotation name="org.rclinc.Version" value="1"/>
    <method name="WriteText">
      <arg type="s" direction="in" name="text"/>
    </method>
  </interface>
</node>`;

const MAX_TEXT_BYTES = 1024 * 1024;
const CALL_TIMEOUT_MS = 5000;

// Password managers offer this format next to the text.
const SENSITIVE_MIME = 'x-kde-passwordManagerHint';

export default class RclincExtension extends Extension {
    enable() {
        // Goes up with every change, so that late answers can be recognised.
        this._generation = 0;
        // Bus address of the daemon while it is running.
        this._daemon = null;

        this._selection = global.display.get_selection();
        this._ownerChangedId = this._selection.connect('owner-changed',
            (_selection, type) => {
                if (type === Meta.SelectionType.SELECTION_CLIPBOARD)
                    this._onClipboardChanged();
            });

        this._object = Gio.DBusExportedObject.wrapJSObject(INTERFACE, this);
        this._object.export(Gio.DBus.session, OBJECT_PATH);

        this._watchId = Gio.DBus.session.watch_name(DAEMON_NAME,
            Gio.BusNameWatcherFlags.NONE,
            (_connection, _name, owner) => {
                this._daemon = owner;
                this._call('ExtensionReady', null);
            },
            () => {
                this._daemon = null;
            });
    }

    disable() {
        this._generation++;
        this._daemon = null;
        if (this._watchId) {
            Gio.DBus.session.unwatch_name(this._watchId);
            this._watchId = 0;
        }
        this._object?.unexport();
        this._object = null;
        if (this._ownerChangedId) {
            this._selection.disconnect(this._ownerChangedId);
            this._ownerChangedId = 0;
        }
        this._selection = null;
    }

    _onClipboardChanged() {
        const generation = ++this._generation;
        if (!this._daemon)
            return;
        // Getting the text can take a while. If the user ends a pause meanwhile, the
        // daemon has to know that this was copied before.
        this._call('ClipboardChanging', null);

        // The formats are enough to recognise sensitive content; it is not
        // even read.
        const formats = this._selection.get_mimetypes(
            Meta.SelectionType.SELECTION_CLIPBOARD);
        if (formats.includes(SENSITIVE_MIME)) {
            this._report('', true);
            return;
        }

        St.Clipboard.get_default().get_text(St.ClipboardType.CLIPBOARD,
            (_clipboard, text) => {
                // Another copy came in between or the extension was disabled:
                // the text may not belong to the formats that were checked.
                if (generation !== this._generation || !text)
                    return;
                if (new TextEncoder().encode(text).length > MAX_TEXT_BYTES)
                    return;
                this._report(text, false);
            });
    }

    _report(text, sensitive) {
        this._call('ClipboardChanged',
            new GLib.Variant('(sb)', [text, sensitive]));
    }

    // Calls the daemon by its bus address rather than its name, so that the
    // text cannot end up with whoever takes over the name.
    _call(method, parameters) {
        if (!this._daemon)
            return;
        Gio.DBus.session.call(this._daemon, DAEMON_PATH, DAEMON_INTERFACE,
            method, parameters, null, Gio.DBusCallFlags.NO_AUTO_START,
            CALL_TIMEOUT_MS, null, (connection, result) => {
                try {
                    connection.call_finish(result);
                } catch (error) {
                    // Never contains the text.
                    console.warn(`rclinc: ${method} failed: ${error.message}`);
                }
            });
    }

    // Implements the D-Bus method WriteText. The bus fills in the sender, so
    // it cannot be forged.
    WriteTextAsync([text], invocation) {
        if (!this._daemon || invocation.get_sender() !== this._daemon) {
            invocation.return_dbus_error(
                'org.freedesktop.DBus.Error.AccessDenied',
                'only the rclinc daemon may call this');
            return;
        }
        St.Clipboard.get_default().set_text(St.ClipboardType.CLIPBOARD, text);
        invocation.return_value(null);
    }
}
