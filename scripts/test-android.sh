#!/usr/bin/env bash
# Tests the app in the emulator that scripts/emulator.sh has started. It only ever talks to that
# one: every command names it. Needs the APK that scripts/check-android.sh builds.
#
#   scripts/emulator.sh 34 scripts/test-android.sh [test...]
set -euo pipefail
cd "$(dirname "$0")/.."

serial=${RCLINC_EMULATOR:?start this with scripts/emulator.sh}
app=io.github.vito_lin_dev.rclinc
apk=${RCLINC_APK:-crates/rclinc-mobile/gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk}
: "${ANDROID_HOME:?is not set, see docs/ANDROID.md}"

adb() {
    "$ANDROID_HOME/platform-tools/adb" -s "$serial" "$@"
}

if [ "$(adb emu avd name | head -1 | tr -d '\r')" != rclinc-test ]; then
    echo "$serial is not the emulator for tests" >&2
    exit 1
fi

# Nothing leaves the emulator but to this computer, and nobody asks GitHub.
settings='relay.mode = "disabled"
[discovery]
mdns = false
dns = false
[gui]
check_updates = false'

# Removes everything the app knows.
start_over() {
    adb shell am force-stop "$app"
    adb shell pm clear "$app" >/dev/null
    # That has also taken back what the user has allowed.
    [ "$api" -lt 37 ] || adb shell pm grant "$app" android.permission.ACCESS_LOCAL_NETWORK
    adb shell "run-as $app mkdir -p no_backup/rclinc"
    printf '%s\n' "$settings" |
        adb shell "run-as $app sh -c 'cat > no_backup/rclinc/config.toml'"
}

# What the app has written to the log of the system and matters here.
log() {
    adb logcat -d -s RustStdoutStderr:I rclinc:V AndroidRuntime:E libc:F
}

# Starts the app for the self-test $1, which can have something behind its name.
launch() {
    adb logcat -c
    adb shell "am start -W -n $app/.MainActivity --es self_test '$1'" >/dev/null
}

fail() {
    echo "FAIL $1" >&2
    adb logcat -d -t 400 -s RustStdoutStderr:V rclinc:V AndroidRuntime:E libc:F DEBUG:F \
        chromium:V Console:V >&2
    exit 1
}

# Waits until the log says $2 during the self-test $1.
await() {
    local end=$((SECONDS + 180)) line
    while true; do
        line=$(log | grep -m1 -E "$2|self-test: failed|FATAL EXCEPTION|Fatal signal" || true)
        case $line in
            *"$2"*)
                line=${line##*self-test: }
                return
                ;;
            '') ;;
            *) fail "$1: $line" ;;
        esac
        [ "$SECONDS" -lt "$end" ] || fail "$1: waited 3 minutes for \"$2\""
        sleep 1
    done
}

# Starts the app for the self-test $1 and waits until it has passed.
self_test() {
    local started=$SECONDS
    launch "$1"
    await "${1%% *}" 'self-test: passed'
    echo "ok   ${1%% *} ($((SECONDS - started)) s): $(log | sed -n 's/.*self-test: passed: //p')"
}

# Nothing that was copied is in the log of the system (S34) or in a file (S3, S21).
leaves_nothing() {
    if adb logcat -d | grep -F RCLINC_TEST_MARKER_; then
        fail "$1: what was copied is in the log of the system"
    fi
    if adb shell "run-as $app grep -rl RCLINC_TEST_MARKER_ . 2>/dev/null" | grep .; then
        fail "$1: what was copied is in a file"
    fi
}

# --- Another device: a daemon on this computer, without a clipboard

program=${RCLINC_PROGRAM:-target/debug/rclinc}
work=$(mktemp -d)
daemon=
finish() {
    if [ -n "$daemon" ]; then
        kill "$daemon" 2>/dev/null || true
        wait "$daemon" 2>/dev/null || true
    fi
    rm -rf "$work"
}
trap finish EXIT

computer() {
    HOME=$work "$program" --data-dir "$work/data" "$@"
}

start_computer() {
    [ -z "$daemon" ] || return 0
    mkdir -p "$work/data"
    cat >"$work/data/config.toml" <<-'CONFIG'
		clipboard.backend = "none"
		notify.enabled = false
		discovery.mdns = false
		discovery.dns = false
		relay.mode = "disabled"
		network.bind = "127.0.0.1:0"
	CONFIG
    HOME=$work "$program" --data-dir "$work/data" daemon 2>"$work/log" &
    daemon=$!
    eventually "the start of the computer" computer id --addr
    computer init --name computer >/dev/null
}

eventually() {
    local what=$1 end=$((SECONDS + 60))
    shift
    until "$@" >/dev/null 2>&1; do
        [ "$SECONDS" -lt "$end" ] || fail "waited a minute for: $what"
        sleep 0.2
    done
}

computer_has() {
    computer history --show | grep -qF "$1"
}

has_code() {
    grep -q 'pair join [0-9]' "$work/code"
}

# --- The tests

# Every page there is, in both languages.
test_screens() {
    start_over
    self_test screens
    leaves_nothing screens
}

# A new device, with a node inside the app.
test_welcome() {
    start_over
    self_test welcome
    adb shell "run-as $app ls no_backup/rclinc" | grep -q '^identity.key'
}

# A text goes in both directions. The emulator reaches this computer at 10.0.2.2.
test_pair() {
    local address code window
    start_computer
    start_over
    computer pair start >"$work/code" &
    window=$!
    eventually "a code" has_code
    code=$(sed -n 's/.*pair join \([0-9]*\).*/\1/p' "$work/code" | head -1)
    address=$(computer id --addr | head -1 | sed 's/@127.0.0.1:/@10.0.2.2:/')
    # It arrives together with the group.
    printf 'RCLINC_TEST_MARKER_from the computer' | computer push >/dev/null
    self_test "pair $code $address"
    wait "$window"
    eventually "the text of the phone" computer_has 'RCLINC_TEST_MARKER_from the phone'
    leaves_nothing pair
}

# The phone reads a QR code, says no, and then yes.
test_scan() {
    local address code id window
    start_computer
    start_over
    computer pair start >"$work/code" &
    window=$!
    eventually "a code" has_code
    code=$(sed -n 's/.*pair join \([0-9]*\).*/\1/p' "$work/code" | head -1)
    address=$(computer id --addr | head -1)
    id=$(tr '[:lower:]' '[:upper:]' <<<"${address%%@*}")
    # As the page would show it, but with the address that the emulator has to use.
    self_test "scan RCLINC 1 $id $code 10.0.2.2+${address##*:}"
    wait "$window"
}

# The system asks about the camera, and it shows something. What the emulator sees has no QR code.
test_camera() {
    start_over
    launch camera
    await camera 'at: scanning'
    tap 'permission_allow_foreground_only_button'
    eventually "the window for the camera" in_front ScanActivity
    await camera 'the camera works'
    adb shell input keyevent KEYCODE_BACK
    eventually "the page before" in_front MainActivity
    echo "ok   camera"
}

in_front() {
    adb shell dumpsys activity activities | grep -E 'ResumedActivity' | grep -q "$1"
}

# The network goes away and comes back (needs "pair").
test_reconnect() {
    local started=$SECONDS
    adb shell am force-stop "$app"
    launch reconnect
    await reconnect 'at: connected'
    adb shell cmd connectivity airplane-mode enable
    await reconnect 'at: offline'
    printf 'RCLINC_TEST_MARKER_while the phone was offline' | computer push >/dev/null
    adb shell cmd connectivity airplane-mode disable
    await reconnect 'self-test: passed'
    echo "ok   reconnect ($((SECONDS - started)) s): $line"
}

# The system takes no picture of the page with what was copied (S33, needs "pair").
test_secure() {
    adb shell am force-stop "$app"
    launch show
    await secure 'at: shown'
    adb shell dumpsys window windows | grep -A30 "$app/$app.MainActivity" | grep -q SECURE ||
        fail "secure: the window is not protected"
    is_blank front || fail "secure: a picture of the screen shows the page"
    adb shell input keyevent KEYCODE_APP_SWITCH
    sleep 3
    is_blank recent || fail "secure: the recent apps show the page"
    adb shell input keyevent KEYCODE_HOME
    sleep 2
    ! is_blank home || fail "secure: pictures of the screen are always blank here"
    adb shell am force-stop "$app"
    echo "ok   secure"
}

# Whether the middle of the screen has nothing in it.
is_blank() {
    adb exec-out screencap >"$work/$1.raw"
    python3 -I - "$work/$1.raw" <<'PYTHON'
import struct, sys
data = open(sys.argv[1], "rb").read()
width, height = struct.unpack("<II", data[:8])
start = len(data) - width * height * 4
colours = set()
for y in range(height * 35 // 100, height * 65 // 100, 3):
    for x in range(width * 30 // 100, width * 70 // 100, 3):
        at = start + (y * width + x) * 4
        colours.add(data[at:at + 3])
print("     ", len(colours), "colours in the middle of the screen")
sys.exit(0 if len(colours) <= 2 else 1)
PYTHON
}

# The page "Check" says how things are.
test_check() {
    adb shell am force-stop "$app"
    self_test check
    log | sed -n 's/.*self-test: report: /       /p'
}

# No backup has the key or the state (S32).
test_backup() {
    local result
    result=$(adb shell bmgr backupnow "$app" 2>&1 || true)
    grep -qi 'not allowed\|not eligible' <<<"$result" || fail "backup: $result"
    echo "ok   backup"
}

# The Keystore no longer has what protects the key.
test_key() {
    start_over
    self_test welcome
    adb shell am force-stop "$app"
    self_test lose_key
    adb shell am force-stop "$app"
    self_test key_lost
}

# Taps what has this resource id, as soon as it is there.
tap() {
    local end=$((SECONDS + 60)) x y
    while true; do
        adb shell uiautomator dump /data/local/tmp/window.xml >/dev/null 2>&1 || true
        read -r x y < <(adb shell cat /data/local/tmp/window.xml 2>/dev/null |
            tr '>' '\n' | grep -E "resource-id=\"[^\"]*:id/($1)\"" | head -1 |
            sed 's/.*bounds="\[\([0-9]*\),\([0-9]*\)\]\[\([0-9]*\),\([0-9]*\)\]".*/\1 \2 \3 \4/' |
            awk '{ print int(($1 + $3) / 2), int(($2 + $4) / 2) }') || true
        if [ -n "${x:-}" ]; then
            adb shell input tap "$x" "$y"
            return
        fi
        [ "$SECONDS" -lt "$end" ] || fail "there was nothing to tap: $1"
        sleep 1
    done
}

# Android 17 asks whether the app may talk to others in the same network, and the user says no.
test_local_network() {
    if [ "$api" -lt 37 ]; then
        echo "--   local_network: this version does not ask"
        return
    fi
    start_over
    adb shell pm revoke "$app" android.permission.ACCESS_LOCAL_NETWORK 2>/dev/null || true
    launch local_network
    await local_network 'at: asked once'
    tap 'permission_deny.*'
    await local_network 'at: asked twice'
    tap 'permission_deny.*'
    await local_network 'self-test: passed'
    echo "ok   local_network: $line"
}

tests=("$@")
if [ ${#tests[@]} -eq 0 ]; then
    tests=(screens welcome pair reconnect secure check scan camera backup key local_network)
fi
adb install -r -g "$apk" >/dev/null
api=$(adb shell getprop ro.build.version.sdk | tr -d '\r')
echo "== Android $(adb shell getprop ro.build.version.release | tr -d '\r'), API $api"
for test in "${tests[@]}"; do
    "test_$test"
done
