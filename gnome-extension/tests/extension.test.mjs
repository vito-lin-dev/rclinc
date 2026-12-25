// Runs the extension in Node.js with stand-ins for GNOME's libraries:
//
//     node --test gnome-extension/tests/
//
// This checks our own logic, not whether GNOME Shell behaves as assumed.

import assert from 'node:assert/strict';
import {registerHooks} from 'node:module';
import {beforeEach, test} from 'node:test';

const DAEMON = ':1.42';
let shell;

// `import X from 'gi://X'` gives the stand-in of that name.
registerHooks({
    resolve(specifier, context, next) {
        const library = specifier.match(/^gi:\/\/(\w+)$/)?.[1];
        const source = library
            ? `export default globalThis.fakes.${library};`
            : 'export class Extension {}';
        if (library || specifier.startsWith('resource://')) {
            return {
                url: `data:text/javascript,${encodeURIComponent(source)}`,
                shortCircuit: true,
            };
        }
        if (specifier.endsWith('/extension.js'))
            return {...next(specifier, context), format: 'module'};
        return next(specifier, context);
    },
});

globalThis.fakes = {
    GLib: {
        Variant: class {
            constructor(signature, value) {
                Object.assign(this, {signature, value});
            }
        },
    },
    Meta: {SelectionType: {SELECTION_PRIMARY: 0, SELECTION_CLIPBOARD: 1}},
    St: {
        ClipboardType: {PRIMARY: 0, CLIPBOARD: 1},
        Clipboard: {
            get_default: () => ({
                get_text: (type, callback) => shell.reads.push({type, callback}),
                set_text: (type, text) => shell.written.push({type, text}),
            }),
        },
    },
    Gio: {
        BusNameWatcherFlags: {NONE: 0},
        DBusCallFlags: {NO_AUTO_START: 1},
        DBusExportedObject: {
            wrapJSObject: (xml, object) => ({
                export: (_bus, path) => {
                    shell.exported = {xml, object, path};
                },
                unexport: () => {
                    shell.exported = null;
                },
            }),
        },
        DBus: {
            session: {
                call: (...call) => shell.calls.push(call),
                watch_name: (name, _flags, appeared, vanished) => {
                    shell.watch = {name, appeared, vanished};
                    return 7;
                },
                unwatch_name: id => {
                    assert.equal(id, 7);
                    shell.watch = null;
                },
            },
        },
    },
};
globalThis.global = {
    display: {
        get_selection: () => ({
            connect: (signal, handler) => {
                assert.equal(signal, 'owner-changed');
                shell.ownerChanged = handler;
                return 9;
            },
            disconnect: id => {
                assert.equal(id, 9);
                shell.ownerChanged = null;
            },
            get_mimetypes: () => shell.formats,
        }),
    },
};

const {default: RclincExtension} = await import('../extension.js');
const {SELECTION_PRIMARY, SELECTION_CLIPBOARD} = fakes.Meta.SelectionType;
let extension;

function startDaemon() {
    shell.watch.appeared(null, shell.watch.name, DAEMON);
}

// What was reported to the daemon, as [text, sensitive].
function reports() {
    return shell.calls
        .filter(call => call[3] === 'ClipboardChanged')
        .map(call => call[4].value);
}

function copy(text, formats = ['text/plain']) {
    shell.formats = formats;
    shell.ownerChanged(null, SELECTION_CLIPBOARD);
    return () => shell.reads.shift().callback(null, text);
}

function invocation(sender) {
    return {
        get_sender: () => sender,
        return_value() {
            this.result = 'ok';
        },
        return_dbus_error(name) {
            this.result = name;
        },
    };
}

beforeEach(() => {
    shell = {reads: [], written: [], calls: [], formats: []};
    extension = new RclincExtension();
    extension.enable();
});

test('new text goes to the address of the daemon', () => {
    startDaemon();
    copy('héllo')();
    assert.deepEqual(reports(), [['héllo', false]]);
    const call = shell.calls.at(-1);
    assert.equal(call[0], DAEMON);
    assert.equal(call[4].signature, '(sb)');
    assert.equal(shell.watch.name, 'org.rclinc.Daemon1');
});

test('sensitive content is reported without reading it', () => {
    startDaemon();
    copy('secret', ['text/plain', 'x-kde-passwordManagerHint']);
    assert.equal(shell.reads.length, 0);
    assert.deepEqual(reports(), [['', true]]);
});

test('the daemon hears of a change before its text is there', () => {
    startDaemon();
    const methods = () => shell.calls.map(call => call[3]);
    const finish = copy('slow');
    assert.deepEqual(methods(), ['ExtensionReady', 'ClipboardChanging']);
    finish();
    assert.deepEqual(methods(),
        ['ExtensionReady', 'ClipboardChanging', 'ClipboardChanged']);
});

test('the mouse selection is ignored', () => {
    startDaemon();
    shell.ownerChanged(null, SELECTION_PRIMARY);
    assert.equal(shell.reads.length, 0);
});

test('nothing is read while the daemon is not running', () => {
    copy('text');
    assert.equal(shell.reads.length, 0);
    startDaemon();
    shell.watch.vanished();
    copy('text');
    assert.equal(shell.reads.length, 0);
});

test('images and texts above 1 MiB are not passed on', () => {
    startDaemon();
    copy(null)();
    copy('')();
    copy('a'.repeat(1024 * 1024 + 1))();
    // Fewer characters than bytes.
    copy('字'.repeat(400_000))();
    assert.deepEqual(reports(), []);
    copy('a'.repeat(1024 * 1024))();
    assert.equal(reports().length, 1);
});

test('a text that was replaced while it was read is dropped', () => {
    startDaemon();
    shell.formats = ['text/plain'];
    shell.ownerChanged(null, SELECTION_CLIPBOARD);
    shell.formats = ['text/plain', 'x-kde-passwordManagerHint'];
    shell.ownerChanged(null, SELECTION_CLIPBOARD);
    shell.reads[0].callback(null, 'secret');
    assert.deepEqual(reports(), [['', true]]);
});

test('only the daemon can write', () => {
    const early = invocation(DAEMON);
    extension.WriteTextAsync(['text'], early);
    assert.match(early.result, /AccessDenied$/);

    startDaemon();
    const stranger = invocation(':1.43');
    extension.WriteTextAsync(['text'], stranger);
    assert.match(stranger.result, /AccessDenied$/);
    assert.deepEqual(shell.written, []);

    const daemon = invocation(DAEMON);
    extension.WriteTextAsync(['text'], daemon);
    assert.equal(daemon.result, 'ok');
    const {CLIPBOARD} = fakes.St.ClipboardType;
    assert.deepEqual(shell.written, [{type: CLIPBOARD, text: 'text'}]);
});

test('the daemon hears about the extension as soon as it appears', () => {
    assert.deepEqual(shell.calls, []);
    startDaemon();
    assert.equal(shell.calls.length, 1);
    assert.equal(shell.calls[0][3], 'ExtensionReady');
});

test('the exported interface cannot read the clipboard', () => {
    const {xml, object, path} = shell.exported;
    assert.equal(object, extension);
    assert.equal(path, '/org/gnome/Shell/Extensions/Rclinc');
    assert.deepEqual([...xml.matchAll(/<method name="(\w+)"/g)].map(m => m[1]),
        ['WriteText']);
    assert.doesNotMatch(xml, /direction="out"|<signal|<property/);
});

test('disabling undoes everything, also for a read that is under way', () => {
    startDaemon();
    const finish = copy('late');
    extension.disable();
    assert.equal(shell.watch, null);
    assert.equal(shell.exported, null);
    assert.equal(shell.ownerChanged, null);
    finish();
    assert.deepEqual(reports(), []);

    // The shell enables extensions again after unlocking the screen.
    extension.enable();
    startDaemon();
    copy('again')();
    assert.deepEqual(reports(), [['again', false]]);
});

test('errors of the daemon are logged without the text', t => {
    const warn = t.mock.method(console, 'warn', () => {});
    startDaemon();
    copy('RCLINC_TEST_MARKER')();
    const done = shell.calls.at(-1).at(-1);
    done({
        call_finish() {
            throw new Error('no reply');
        },
    }, null);
    assert.equal(warn.mock.callCount(), 1);
    assert.doesNotMatch(warn.mock.calls[0].arguments[0], /MARKER/);
});
