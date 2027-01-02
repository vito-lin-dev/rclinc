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

class FakeVariant {
    constructor(signature, value) {
        Object.assign(this, {signature, value});
    }

    static new_from_bytes(type, bytes, trusted) {
        assert.ok(trusted);
        return new FakeVariant(type.signature, bytes);
    }

    static new_tuple(children) {
        const signatures = children.map(child => child.signature);
        return new FakeVariant(`(${signatures.join('')})`,
            children.map(child => child.value));
    }
}

// Stands for GLib.Bytes.
function image(size, name = 'png') {
    return {name, get_size: () => size};
}

globalThis.fakes = {
    GLib: {
        PRIORITY_HIGH: -100,
        SOURCE_REMOVE: false,
        idle_add: (_priority, callback) => {
            shell.idle.set(++shell.sources, callback);
            return shell.sources;
        },
        source_remove: id => assert.ok(shell.idle.delete(id)),
        Variant: FakeVariant,
        VariantType: class {
            constructor(signature) {
                this.signature = signature;
            }
        },
    },
    Meta: {
        SelectionType: {SELECTION_PRIMARY: 0, SELECTION_CLIPBOARD: 1},
        SelectionSourceMemory: class {},
    },
    St: {
        ClipboardType: {PRIMARY: 0, CLIPBOARD: 1},
        Clipboard: {
            get_default: () => ({
                get_text: (type, callback) => shell.reads.push({type, callback}),
                // Mutter tells about the new owner before these return.
                set_text: (type, text) => {
                    shell.written.push({type, text});
                    shell.formats = ['text/plain;charset=utf-8'];
                    const source = new fakes.Meta.SelectionSourceMemory();
                    shell.ownerChanged(null, fakes.Meta.SelectionType.SELECTION_CLIPBOARD, source);
                },
                set_content: (type, mime, bytes) => {
                    shell.written.push({type, mime, bytes});
                    shell.formats = [mime];
                    shell.ownerChanged(null, fakes.Meta.SelectionType.SELECTION_CLIPBOARD);
                },
            }),
        },
    },
    Gio: {
        BusNameWatcherFlags: {NONE: 0},
        DBusCallFlags: {NO_AUTO_START: 1},
        MemoryOutputStream: {
            new_resizable: () => ({
                close() {
                    this.closed = true;
                },
                steal_as_bytes() {
                    assert.ok(this.closed);
                    return this.bytes;
                },
            }),
        },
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
            transfer_async: (type, mime, size, stream, _cancellable, callback) =>
                shell.transfers.push({type, mime, size, stream, callback}),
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

// Copies an image. The result hands it over.
function copyImage(bytes, formats = ['image/png']) {
    shell.formats = formats;
    shell.ownerChanged(null, SELECTION_CLIPBOARD);
    return () => {
        const {stream, callback} = shell.transfers.shift();
        stream.bytes = bytes;
        callback({transfer_finish: () => true}, null);
    };
}

function invocation(sender, argument) {
    return {
        get_sender: () => sender,
        get_parameters: () => ({
            get_child_value: index => {
                assert.equal(index, 0);
                return {get_data_as_bytes: () => argument};
            },
        }),
        return_value() {
            this.result = 'ok';
        },
        return_dbus_error(name) {
            this.result = name;
        },
    };
}

beforeEach(() => {
    shell = {
        idle: new Map(), sources: 0,
        reads: [], transfers: [], written: [], calls: [], formats: [],
    };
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

// What Mutter 46 does when the owner of the clipboard ends: it tells that there is none any
// more, and then takes over with the one format that it has kept.
function end(format = 'text/plain') {
    shell.ownerChanged(null, SELECTION_CLIPBOARD, null);
    if (format) {
        shell.formats = [format];
        const source = new fakes.Meta.SelectionSourceMemory();
        shell.ownerChanged(null, SELECTION_CLIPBOARD, source);
    }
}

function wait() {
    for (const [id, callback] of shell.idle) {
        shell.idle.delete(id);
        assert.equal(callback(), false);
    }
}

test('a program that ends does not copy its text again', () => {
    startDaemon();
    copy('text')();
    end();
    assert.equal(shell.reads.length, 0);
    assert.deepEqual(reports(), [['text', false]]);
    // Whatever comes later counts, also if nothing was put back.
    for (const [index, format] of ['text/plain', null].entries()) {
        end(format);
        wait();
        copy('text')();
        assert.equal(reports().length, index + 2);
    }
});

test('a program can copy in the moment in which another one ends', () => {
    startDaemon();
    copy('old')();
    for (const format of [null, 'text/plain']) {
        end(format);
        copy('new')();
        assert.deepEqual(reports().at(-1), ['new', false]);
    }
    assert.equal(reports().length, 3);
});

test('the daemon can write in the moment in which a program ends', () => {
    startDaemon();
    copy('old')();
    // With and without something that Mutter has kept.
    for (const format of [null, 'text/plain']) {
        end(format);
        extension.WriteTextAsync(['ours'], invocation(DAEMON));
        shell.reads.shift()?.callback(null, 'ours');
        assert.deepEqual(reports().at(-1), ['ours', false]);
        copy('old')();
    }
    assert.equal(reports().length, 5);
});

test('a password without its mark is not passed on when its program ends', () => {
    startDaemon();
    copy('secret', ['text/plain', 'x-kde-passwordManagerHint']);
    end();
    assert.equal(shell.reads.length, 0);
    assert.deepEqual(reports(), [['', true]]);
});

test('a program that ends right after copying is not too fast', () => {
    startDaemon();
    copy('text');
    end();
    shell.reads.forEach(({callback}) => callback(null, 'text'));
    assert.deepEqual(reports(), [['text', false]]);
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
        ['WriteText', 'WriteImage', 'ReportImages']);
    assert.doesNotMatch(xml, /direction="out"|<signal|<property/);
});

test('disabling undoes everything, also for a read that is under way', () => {
    startDaemon();
    const finish = copy('late');
    end(null);
    extension.disable();
    assert.equal(shell.watch, null);
    assert.equal(shell.exported, null);
    assert.equal(shell.ownerChanged, null);
    assert.equal(shell.idle.size, 0);
    finish();
    assert.deepEqual(reports(), []);

    // The shell enables extensions again after unlocking the screen.
    extension.enable();
    startDaemon();
    copy('again')();
    assert.deepEqual(reports(), [['again', false]]);
});

function wantImages() {
    startDaemon();
    const call = invocation(DAEMON);
    extension.ReportImagesAsync([true], call);
    assert.equal(call.result, 'ok');
    shell.calls = [];
}

function methods() {
    return shell.calls.map(call => call[3]);
}

test('an image goes to the daemon in one piece', () => {
    wantImages();
    const bytes = image(5);
    const finish = copyImage(bytes, ['image/png', 'image/bmp', 'text/html']);
    const {type, mime, size} = shell.transfers[0];
    assert.deepEqual([type, mime], [SELECTION_CLIPBOARD, 'image/png']);
    // One byte more than allowed shows that it is too large.
    assert.equal(size, 16 * 1024 * 1024 + 1);
    finish();
    assert.deepEqual(methods(), ['ClipboardChanging', 'ImageChanged']);
    const {signature, value} = shell.calls[1][4];
    assert.equal(signature, '(ay)');
    assert.equal(value[0], bytes);
    assert.equal(shell.reads.length, 0);
});

test('images are left alone until the daemon wants them', () => {
    startDaemon();
    copyImage(image(5));
    assert.equal(shell.transfers.length, 0);
    assert.ok(!methods().includes('ImageChanged'));
});

test('a daemon that starts anew has to ask again', () => {
    wantImages();
    shell.watch.vanished();
    startDaemon();
    copy(null)();
    assert.equal(shell.transfers.length, 0);
});

test('a text goes before an image, and files are neither', () => {
    wantImages();
    copy('text', ['image/png', 'text/plain;charset=utf-8'])();
    assert.deepEqual(reports(), [['text', false]]);
    shell.calls = [];
    for (const formats of [
        ['image/png', 'text/uri-list'],
        ['x-special/gnome-copied-files', 'text/uri-list', 'text/plain'],
        ['application/x-kde-cutselection', 'text/plain'],
    ])
        copy('a file', formats);
    assert.equal(shell.reads.length + shell.transfers.length, 0);
    assert.deepEqual(new Set(methods()), new Set(['ClipboardChanging']));
});

test('a program that ends does not copy its image again', () => {
    wantImages();
    copyImage(image(5))();
    end('image/png');
    assert.equal(shell.transfers.length, 0);
    wait();
    // Nor one that came from the daemon.
    extension.WriteImageAsync([], invocation(DAEMON, image(5)));
    end('image/png');
    assert.deepEqual(methods(), ['ClipboardChanging', 'ImageChanged']);
});

test('sensitive, large and overtaken images are not passed on', () => {
    wantImages();
    copyImage(image(5), ['image/png', 'x-kde-passwordManagerHint']);
    assert.equal(shell.transfers.length, 0);
    assert.deepEqual(reports(), [['', true]]);

    shell.calls = [];
    copyImage(image(16 * 1024 * 1024 + 1))();
    copyImage(image(16 * 1024 * 1024))();
    assert.deepEqual(methods(),
        ['ClipboardChanging', 'ImageTooLarge', 'ClipboardChanging', 'ImageChanged']);

    shell.calls = [];
    const late = copyImage(image(5));
    copy('newer')();
    late();
    copyImage(image(0))();
    assert.ok(!methods().includes('ImageChanged'));
});

test('invariant S28: an image from the daemon does not come back', () => {
    wantImages();
    const bytes = image(5);
    const early = copyImage(image(5, 'older'));
    shell.calls = [];
    for (let round = 0; round < 3; round++) {
        const call = invocation(DAEMON, bytes);
        extension.WriteImageAsync([], call);
        assert.equal(call.result, 'ok');
    }
    const {CLIPBOARD} = fakes.St.ClipboardType;
    assert.deepEqual(shell.written.at(-1), {type: CLIPBOARD, mime: 'image/png', bytes});
    assert.equal(shell.written.length, 3);
    // What was being read when it came belongs to the past.
    early();
    assert.deepEqual(shell.calls, []);
    // The same image from somebody else counts.
    copyImage(bytes)();
    assert.deepEqual(methods(), ['ClipboardChanging', 'ImageChanged']);
});

test('invariant S28: a failed write does not make the extension deaf', () => {
    wantImages();
    const {ownerChanged} = shell;
    shell.ownerChanged = () => {
        throw new Error('no memory');
    };
    assert.throws(() => extension.WriteImageAsync([], invocation(DAEMON, image(5))));
    shell.ownerChanged = ownerChanged;
    copy('text')();
    assert.deepEqual(reports(), [['text', false]]);
});

test('only the daemon can write images or ask for them', () => {
    startDaemon();
    for (const method of ['WriteImageAsync', 'ReportImagesAsync']) {
        const stranger = invocation(':1.43', image(5));
        extension[method]([true], stranger);
        assert.match(stranger.result, /AccessDenied$/);
    }
    assert.deepEqual(shell.written, []);
    copy(null)();
    assert.equal(shell.transfers.length, 0);
});

test('an image that cannot be read is no news', t => {
    const warn = t.mock.method(console, 'warn', () => {});
    wantImages();
    copyImage(image(5));
    shell.transfers[0].callback({
        transfer_finish() {
            throw new Error('it is gone');
        },
    }, null);
    assert.equal(warn.mock.callCount(), 1);
    assert.deepEqual(methods(), ['ClipboardChanging']);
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
