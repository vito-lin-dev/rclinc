// Connects the clipboard of GNOME Shell to the rclinc daemon.
//
// The extension tells the daemon about new texts and images, and puts those from the
// daemon into the clipboard. It deliberately has no method that reads the clipboard:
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
    <annotation name="org.rclinc.Version" value="2"/>
    <method name="WriteText">
      <arg type="s" direction="in" name="text"/>
    </method>
    <method name="WriteImage">
      <arg type="ay" direction="in" name="png"/>
    </method>
    <method name="ReportImages">
      <arg type="b" direction="in" name="wanted"/>
    </method>
  </interface>
</node>`;

const MAX_TEXT_BYTES = 1024 * 1024;
// The same as in the sync protocol.
const MAX_IMAGE_BYTES = 16 * 1024 * 1024;
const CALL_TIMEOUT_MS = 5000;

// Password managers offer this format next to the text.
const SENSITIVE_MIME = 'x-kde-passwordManagerHint';

const PNG_MIME = 'image/png';
const TEXT_MIMES = ['text/plain;charset=utf-8', 'UTF8_STRING', 'text/plain',
    'STRING', 'TEXT'];
// File managers add one of these.
const FILE_MIMES = ['x-special/gnome-copied-files', 'x-special/mate-copied-files',
    'application/x-kde-cutselection'];

// What somebody has copied, going by its formats. The same rules as in
// crates/rclinc-clipboard/src/linux/mod.rs.
function judge(formats) {
    const has = wanted => wanted.some(format => formats.includes(format));
    if (has(FILE_MIMES))
        return 'nothing';
    if (has(TEXT_MIMES) || !has([PNG_MIME]))
        return 'text';
    return has(['text/uri-list']) ? 'nothing' : 'image';
}

export default class RclincExtension extends Extension {
    enable() {
        // Goes up with every change, so that late answers can be recognised.
        this._generation = 0;
        // Bus address of the daemon while it is running.
        this._daemon = null;
        // Whether the daemon wants to hear about images. An older one never says so.
        this._images = false;
        // We are putting an image into the clipboard right now.
        this._writing = false;
        // Whether nothing more is to be done about what is in the clipboard.
        this._isSeen = true;
        // Set for the moment after a program with something in the clipboard has ended.
        this._endedId = 0;

        this._selection = global.display.get_selection();
        this._ownerChangedId = this._selection.connect('owner-changed',
            (_selection, type, source) => {
                if (type === Meta.SelectionType.SELECTION_CLIPBOARD)
                    this._onClipboardChanged(source);
            });

        this._object = Gio.DBusExportedObject.wrapJSObject(INTERFACE, this);
        this._object.export(Gio.DBus.session, OBJECT_PATH);

        this._watchId = Gio.DBus.session.watch_name(DAEMON_NAME,
            Gio.BusNameWatcherFlags.NONE,
            (_connection, _name, owner) => {
                this._daemon = owner;
                this._images = false;
                this._call('ExtensionReady', null);
            },
            () => {
                this._daemon = null;
            });
    }

    disable() {
        this._generation++;
        this._daemon = null;
        this._images = false;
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
        this._forgetEnd();
    }

    _onClipboardChanged(source) {
        // The program has ended that had copied something. If the shell has kept a part of
        // it, it puts that back before anything else can happen. That is no new copy.
        if (source === null) {
            this._forgetEnd();
            this._endedId = GLib.idle_add(GLib.PRIORITY_HIGH, () => {
                this._endedId = 0;
                return GLib.SOURCE_REMOVE;
            });
            return;
        }
        // What it puts back is in its own memory. Another program can copy something in the
        // same moment, and the one before may have been faster than we were.
        const isPutBack = this._endedId && source instanceof Meta.SelectionSourceMemory;
        this._forgetEnd();
        if (isPutBack && this._isSeen)
            return;

        const generation = ++this._generation;
        this._isSeen = true;
        // Our own images must not come back to the daemon. The signal comes while we
        // write, so there is no doubt whose it is.
        if (!this._daemon || this._writing)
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

        const content = this._images ? judge(formats) : 'text';
        if (content === 'image')
            this._readImage(generation);
        if (content !== 'text')
            return;

        this._isSeen = false;
        St.Clipboard.get_default().get_text(St.ClipboardType.CLIPBOARD,
            (_clipboard, text) => {
                // Another copy came in between or the extension was disabled:
                // the text may not belong to the formats that were checked.
                if (generation !== this._generation || !text)
                    return;
                this._isSeen = true;
                if (new TextEncoder().encode(text).length > MAX_TEXT_BYTES)
                    return;
                this._report(text, false);
            });
    }

    _forgetEnd() {
        if (this._endedId)
            GLib.source_remove(this._endedId);
        this._endedId = 0;
    }

    // Like St.Clipboard.get_content, but it stops as soon as the image is too large.
    _readImage(generation) {
        this._isSeen = false;
        const stream = Gio.MemoryOutputStream.new_resizable();
        this._selection.transfer_async(Meta.SelectionType.SELECTION_CLIPBOARD,
            PNG_MIME, MAX_IMAGE_BYTES + 1, stream, null, (selection, result) => {
                let bytes;
                try {
                    selection.transfer_finish(result);
                    stream.close(null);
                    bytes = stream.steal_as_bytes();
                } catch (error) {
                    console.warn(`rclinc: cannot read an image: ${error.message}`);
                    return;
                }
                if (generation !== this._generation || bytes.get_size() === 0)
                    return;
                this._isSeen = true;
                if (bytes.get_size() > MAX_IMAGE_BYTES) {
                    this._call('ImageTooLarge', null);
                    return;
                }
                const type = new GLib.VariantType('ay');
                this._call('ImageChanged', GLib.Variant.new_tuple(
                    [GLib.Variant.new_from_bytes(type, bytes, true)]));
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
                    // Never contains the text or image.
                    console.warn(`rclinc: ${method} failed: ${error.message}`);
                }
            });
    }

    // Whether a call comes from the daemon. The bus fills in the sender, so it
    // cannot be forged.
    _isAllowed(invocation) {
        if (this._daemon && invocation.get_sender() === this._daemon)
            return true;
        invocation.return_dbus_error(
            'org.freedesktop.DBus.Error.AccessDenied',
            'only the rclinc daemon may call this');
        return false;
    }

    // The methods on D-Bus.
    WriteTextAsync([text], invocation) {
        if (!this._isAllowed(invocation))
            return;
        // Our text is in the memory of the shell as well, but is not what it has put back.
        // That has happened before we were called, if at all.
        this._forgetEnd();
        St.Clipboard.get_default().set_text(St.ClipboardType.CLIPBOARD, text);
        invocation.return_value(null);
    }

    WriteImageAsync(_parameters, invocation) {
        if (!this._isAllowed(invocation))
            return;
        // As one piece of memory, not as an array of numbers.
        const bytes = invocation.get_parameters().get_child_value(0)
            .get_data_as_bytes();
        this._writing = true;
        try {
            St.Clipboard.get_default().set_content(St.ClipboardType.CLIPBOARD,
                PNG_MIME, bytes);
        } finally {
            this._writing = false;
        }
        invocation.return_value(null);
    }

    ReportImagesAsync([wanted], invocation) {
        if (!this._isAllowed(invocation))
            return;
        this._images = wanted;
        invocation.return_value(null);
    }
}
