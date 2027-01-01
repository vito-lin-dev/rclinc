#!/usr/bin/env bash
# Runs a command inside a Linux desktop that has no screen, for the tests of the CI.
#
# Usage: scripts/on-desktop.sh sway|gnome|gnome-logins <command>...
#
# With `gnome-logins`, the command runs once for each test in real_extension.rs, each time in a
# new GNOME Shell of the same user. Its home directory is a temporary one as well, and the
# extension is not installed: this is what the tests are about.
#
# Everything of the desktop is in a temporary directory: its settings, its sockets, and for
# GNOME the extension from this repository. Do not run this on a computer in use anyway: the
# tests it is made for replace the content of a clipboard.
set -euo pipefail
desktop=${1:?usage: scripts/on-desktop.sh sway|gnome|gnome-logins <command>...}
shift

if [ "${ON_DESKTOP_BUS:-}" != yes ]; then
    # Both need a bus of their own.
    ON_DESKTOP_BUS=yes exec dbus-run-session -- "$0" "$desktop" "$@"
fi

home=$(mktemp -d)
log=$home/log
mkdir -m 700 "$home/run"
mkdir "$home/config" "$home/data"
export XDG_RUNTIME_DIR=$home/run XDG_CONFIG_HOME=$home/config XDG_DATA_HOME=$home/data
export XDG_SESSION_TYPE=wayland LIBGL_ALWAYS_SOFTWARE=1
unset DISPLAY WAYLAND_DISPLAY
pid=

finish() {
    status=$?
    if [ -n "$pid" ]; then
        kill "$pid" 2> /dev/null || true
        wait "$pid" 2> /dev/null || true
    fi
    if [ "$status" != 0 ]; then
        echo "== the log of $desktop"
        tail -n 100 "$log"
    fi
    rm -rf "$home"
    exit "$status"
}
trap finish EXIT

# Waits for something, but not forever.
until_there() {
    for _ in $(seq 300); do
        if "$@" > /dev/null 2>&1; then
            return
        fi
        if ! kill -0 "$pid" 2> /dev/null; then
            echo "$desktop has ended" >&2
            exit 1
        fi
        sleep 0.1
    done
    echo "$desktop is not ready: $*" >&2
    exit 1
}

# Starts GNOME Shell and waits until an extension is running, which has found all others by then.
# Programs with X11 need a display and a key, which are new each time.
start_gnome() {
    local before after display
    before=$(ls /tmp/.X11-unix 2> /dev/null || true)
    unset DISPLAY XAUTHORITY WAYLAND_DISPLAY
    gnome-shell --headless --wayland --wayland-display wayland-rclinc \
        --virtual-monitor 1280x1024 > "$log" 2>&1 &
    pid=$!
    until_there test -S "$XDG_RUNTIME_DIR/wayland-rclinc"
    export WAYLAND_DISPLAY=wayland-rclinc
    until_there gdbus introspect --session --dest org.gnome.Shell --object-path "$1"
    after=$(ls /tmp/.X11-unix)
    display=$(comm -13 <(sort <<< "$before") <(sort <<< "$after") | head -n 1)
    export DISPLAY=:${display#X}
    XAUTHORITY=$(find "$XDG_RUNTIME_DIR" -name '.mutter-Xwaylandauth.*')
    export XAUTHORITY
    echo "programs with X11 use $DISPLAY"
}

# Ends it, and removes what the next one would stumble over.
stop_gnome() {
    kill "$pid"
    wait "$pid" 2> /dev/null || true
    pid=
    rm -f "$XDG_RUNTIME_DIR"/.mutter-Xwaylandauth.* "$XDG_RUNTIME_DIR"/wayland-rclinc*
}

case $desktop in
    sway)
        export XDG_CURRENT_DESKTOP=sway RCLINC_EXPECTED_BACKEND=data-control
        echo 'xwayland disable' > "$home/sway"
        # The data-control protocols need a seat, which exists without any device.
        WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman \
            sway --config "$home/sway" > "$log" 2>&1 &
        pid=$!
        until_there test -S "$XDG_RUNTIME_DIR/wayland-1"
        export WAYLAND_DISPLAY=wayland-1
        ;;
    gnome)
        export XDG_CURRENT_DESKTOP=GNOME RCLINC_EXPECTED_BACKEND=gnome
        export GSETTINGS_BACKEND=keyfile
        extension=rclinc@localhost
        to=$XDG_DATA_HOME/gnome-shell/extensions/$extension
        mkdir -p "$to"
        cp gnome-extension/extension.js gnome-extension/metadata.json "$to"
        gsettings set org.gnome.shell enabled-extensions "['$extension']"
        gsettings set org.gnome.shell welcome-dialog-last-shown-version 999
        gnome-shell --version
        start_gnome /org/gnome/Shell/Extensions/Rclinc
        ;;
    gnome-logins)
        # cargo and rustup stay where they are.
        export CARGO_HOME=${CARGO_HOME:-$HOME/.cargo} RUSTUP_HOME=${RUSTUP_HOME:-$HOME/.rustup}
        export HOME=$home RCLINC_LOGINS_HOME=$home
        unset XDG_DATA_HOME
        export XDG_DATA_DIRS=$home/system:/usr/local/share:/usr/share
        export XDG_CURRENT_DESKTOP=GNOME GSETTINGS_BACKEND=keyfile
        export RCLINC_NEW_EXTENSION=$PWD/gnome-extension RCLINC_OLD_EXTENSION=$home/old
        mkdir "$home/old"
        for file in extension.js metadata.json; do
            git show "v0.1.1:gnome-extension/$file" > "$home/old/$file"
        done
        # Another extension of the user. Nobody may touch it, and once it runs, GNOME Shell has
        # looked at all directories.
        other=$home/.local/share/gnome-shell/extensions/other@localhost
        mkdir -p "$other"
        cat > "$other/metadata.json" << 'JSON'
{"uuid": "other@localhost", "name": "other", "description": "other", "shell-version": ["46"]}
JSON
        cat > "$other/extension.js" << 'JS'
import Gio from 'gi://Gio';
const INTERFACE = '<node><interface name="org.rclinc.Other"/></node>';
export default class {
    enable() {
        this._object = Gio.DBusExportedObject.wrapJSObject(INTERFACE, this);
        this._object.export(Gio.DBus.session, '/org/gnome/Shell/Extensions/Other');
    }
    disable() {
        this._object.unexport();
    }
}
JS
        cp -R "$other" "$home/other"
        gsettings set org.gnome.shell enabled-extensions "['other@localhost']"
        gsettings set org.gnome.shell welcome-dialog-last-shown-version 999
        gnome-shell --version
        tests=$(sed -n 's/^async fn \(login_[0-9]*_[a-z_]*\)().*/\1/p' \
            crates/rclinc-clipboard/tests/real_extension.rs)
        [ "$(wc -l <<< "$tests")" = 6 ]
        for name in $tests; do
            echo "== $name"
            start_gnome /org/gnome/Shell/Extensions/Other
            "$@" -- --ignored --exact --nocapture "$name" | tee "$home/result"
            # A name that does not exist would pass as well, and so would a test that is skipped.
            if ! grep -q '^test result: ok. 1 passed' "$home/result" ||
                grep -q '^skipped' "$home/result"; then
                echo "$name has not run" >&2
                exit 1
            fi
            stop_gnome
        done
        diff -r "$other" "$home/other"
        exit
        ;;
    *)
        echo "unknown desktop: $desktop" >&2
        exit 1
        ;;
esac

"$@"
