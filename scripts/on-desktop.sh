#!/usr/bin/env bash
# Runs a command inside a Linux desktop that has no screen, for the tests of the CI.
#
# Usage: scripts/on-desktop.sh sway|gnome <command>...
#
# Everything of the desktop is in a temporary directory: its settings, its sockets, and for
# GNOME the extension from this repository. Do not run this on a computer in use anyway: the
# tests it is made for replace the content of a clipboard.
set -euo pipefail
desktop=${1:?usage: scripts/on-desktop.sh sway|gnome <command>...}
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
        before=$(ls /tmp/.X11-unix 2> /dev/null || true)
        gnome-shell --headless --wayland --wayland-display wayland-rclinc \
            --virtual-monitor 1280x1024 > "$log" 2>&1 &
        pid=$!
        until_there test -S "$XDG_RUNTIME_DIR/wayland-rclinc"
        export WAYLAND_DISPLAY=wayland-rclinc
        until_there gdbus introspect --session --dest org.gnome.Shell \
            --object-path /org/gnome/Shell/Extensions/Rclinc
        # The display for programs with X11 is new, and so is the file with its key.
        after=$(ls /tmp/.X11-unix)
        display=$(comm -13 <(sort <<< "$before") <(sort <<< "$after") | head -n 1)
        export DISPLAY=:${display#X}
        XAUTHORITY=$(find "$XDG_RUNTIME_DIR" -name '.mutter-Xwaylandauth.*')
        export XAUTHORITY
        echo "programs with X11 use $DISPLAY"
        ;;
    *)
        echo "unknown desktop: $desktop" >&2
        exit 1
        ;;
esac

"$@"
