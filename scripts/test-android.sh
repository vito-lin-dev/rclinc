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
tester_apk=${RCLINC_TESTER_APK:-crates/rclinc-mobile/gen/android/tester/build/outputs/apk/debug/tester-debug.apk}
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

# Removes everything the app knows. "as new" also leaves the permission of Android 17 open.
start_over() {
    adb shell am force-stop "$app"
    adb shell pm clear "$app" >/dev/null
    # That has also taken back what the user has allowed.
    [ "$api" -lt 37 ] || [ "${1:-}" = "as new" ] ||
        adb shell pm grant "$app" android.permission.ACCESS_LOCAL_NETWORK
    adb shell "run-as $app mkdir -p no_backup/rclinc"
    printf '%s\n' "$settings" |
        adb shell "run-as $app sh -c 'cat > no_backup/rclinc/config.toml'"
}

# Like `grep -q`, which ends at the first match. Then the program in front of it fails.
finds() {
    grep "$@" >/dev/null
}

# What the app has written to the log of the system and matters here.
log() {
    adb logcat -d -s RustStdoutStderr:I rclinc:V AndroidRuntime:E libc:F
}

# Starts the app for the self-test $1, which can have something behind its name. $2 is for "am".
# Opens the app for a test, with options for "am" in $2. That command could wait for the window by
# itself, but on Android 14 it sometimes never ends then.
launch() {
    launched=("$@")
    adb logcat -c
    adb logcat -b events -c
    adb shell "am start ${2:-} -n $app/.MainActivity --es self_test '$1'" >/dev/null
}

# Whether Android has ended the app together with Google Play services. They replace themselves on a
# new emulator, and the WebView of Android gets fonts from them.
went_with_google() {
    adb logcat -d -b events | grep am_kill | grep -F ",$app," | finds 'depends on provider com.google'
}

fail() {
    echo "FAIL $1" >&2
    # The emulator says a lot about its graphics.
    adb logcat -d -s RustStdoutStderr:V rclinc:V tester:V AndroidRuntime:E libc:F DEBUG:F \
        chromium:V Console:V GrantPermissionsActivity:V PermissionController:V | grep -v -e 'bind attrib' -e 'child/runtime_features' | tail -150 >&2
    case $1 in
        *waited* | *deadline* | *never*) where_it_is >&2 || true ;;
    esac
    exit 1
}

# What the app is doing when it does nothing any more: which threads are busy, where each of them
# is, what it has started, and the state of the network.
where_it_is() {
    local process
    adb shell dumpsys connectivity | grep -m3 -i -e 'active default network' -e 'NetworkAgentInfo{'
    adb shell settings get global airplane_mode_on
    adb shell dumpsys window | grep -m2 -e mCurrentFocus -e mFocusedApp
    # If the system has ended it, this is why.
    adb logcat -d -b events,system | grep -F "$app" |
        grep -i -e am_kill -e am_proc_died -e am_anr -e 'killing' -e 'has died' | tail -5
    # Which windows were opened lately, and by what.
    adb logcat -d -b events | grep -e notification_clicked -e notification_action -e wm_create_activity |
        grep -F "$app" | tail -5
    [ -z "$daemon" ] || { computer history | head -4; tail -15 "$work/log"; }
    process=$(adb shell pidof "$app" | tr -d '\r')
    [ -n "$process" ] || { echo "the app is not running"; return; }
    adb shell top -H -b -n 1 -p "$process" | head -30
    adb shell ps -A -o PID,PPID,STAT,ARGS | grep -w "$process"
    # Only some images let anybody look into another process.
    adb root | head -1
    adb wait-for-device
    adb shell debuggerd -b "$process" | grep -v -e '^ *at ' -e '^$' | head -400
}

# Waits until the log says $2 during the self-test $1.
await() {
    local end=$((SECONDS + 120))
    while true; do
        # Other apps may crash as they like.
        line=$(log | grep -m1 -E "$2|self-test: failed|Process: $app,|Fatal signal.*rclinc" || true)
        case $line in
            *"$2"*)
                line=${line##*self-test: }
                return
                ;;
            '')
                if went_with_google; then
                    echo "     once more, because Google Play services have taken the app with them"
                    launch "${launched[@]}"
                fi
                ;;
            *) fail "$1: $line" ;;
        esac
        [ "$SECONDS" -lt "$end" ] || fail "$1: waited 2 minutes for \"$2\""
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

# Nothing that was copied is in the log of the system, in a notification (S34) or in a file (S3, S21).
leaves_nothing() {
    # The one that carries out the commands of this script writes them there.
    if adb logcat -d | grep -F RCLINC_TEST_MARKER_ | grep -v ' adbd *: '; then
        fail "$1: what was copied is in the log of the system"
    fi
    if adb shell dumpsys notification --noredact | grep -F RCLINC_TEST_MARKER_; then
        fail "$1: what was copied is in a notification"
    fi
    if adb shell "run-as $app grep -rl RCLINC_TEST_MARKER_ . 2>/dev/null" | grep .; then
        fail "$1: what was copied is in a file"
    fi
}

# --- Another device: a daemon on this computer, without a clipboard

program=${RCLINC_PROGRAM:-target/debug/rclinc}
work=$(mktemp -d)
daemon=
xvfb=
# The screen of the computer, if there is one.
screen=
finish() {
    if [ -n "$daemon" ]; then
        kill "$daemon" 2>/dev/null || true
        wait "$daemon" 2>/dev/null || true
    fi
    if [ -n "$xvfb" ]; then
        kill "$xvfb" 2>/dev/null || true
        wait "$xvfb" 2>/dev/null || true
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
    if [ "$(uname)" = Linux ] && command -v Xvfb >/dev/null && command -v xclip >/dev/null; then
        # A screen of its own, so the clipboard of whoever runs this is left alone.
        Xvfb -displayfd 3 -noreset 3>"$work/display" 2>/dev/null &
        xvfb=$!
        eventually "a screen" test -s "$work/display"
        screen=:$(cat "$work/display")
    fi
    cat >"$work/data/config.toml" <<-CONFIG
		clipboard.backend = "$([ -n "$screen" ] && echo x11 || echo none)"
		notify.enabled = false
		discovery.mdns = false
		discovery.dns = false
		relay.mode = "disabled"
		network.bind = "127.0.0.1:0"
	CONFIG
    DISPLAY=$screen HOME=$work "$program" --data-dir "$work/data" daemon 2>"$work/log" &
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
    computer history --show | finds -F "$1"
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

# Gives the emulator a screen with this size and density, and letters of this size.
pretend() {
    adb shell wm size "$1"
    adb shell wm density "$2"
    adb shell settings put system font_scale "$3"
}

pretend_nothing() {
    adb shell wm size reset
    adb shell wm density reset
    adb shell settings put system font_scale 1.0
}

# Every screen fits into phones and tablets, upright and on their side, also with the largest
# letters there are. The app starts anew each time, as on another device.
test_layout() {
    local kind size density letters
    start_over
    while read -r kind size density letters <&3; do
        adb shell am force-stop "$app"
        pretend "$size" "$density" "$letters"
        launch layout
        await "layout on a $kind $size with letters of $letters" 'self-test: passed'
        log | finds "starts as a $kind" || fail "layout: $size is no $kind"
        echo "ok   layout on a $kind $size with letters of $letters: $line"
    done 3<<'SCREENS'
Phone 1080x2400 420 1.0
Phone 2400x1080 420 1.0
Phone 720x1280 320 2.0
Phone 1280x720 320 2.0
Tablet 1600x2560 320 1.0
Tablet 2560x1600 320 1.0
SCREENS
    pretend_nothing
}

# Pictures with made-up content for the documents, if RCLINC_PICTURES names a directory. The
# system refuses to take any of the real app (S33).
test_pictures() {
    local kind size density letters language screen name
    [ -n "${RCLINC_PICTURES:-}" ] || { echo "--   pictures: not wanted"; return; }
    # Before, nobody can choose the language of one app.
    [ "$api" -ge 33 ] || { echo "--   pictures: needs Android 13"; return; }
    mkdir -p "$RCLINC_PICTURES"
    start_over
    while read -r kind size density letters language screen <&3; do
        adb shell am force-stop "$app"
        pretend "$size" "$density" "$letters"
        adb shell cmd locale set-app-locales "$app" --locales "$language"
        launch "picture $screen"
        await "picture $screen" 'self-test: passed'
        name=$kind-$language-$(tr -c 'a-zA-Z\n' - <<<"$screen").png
        # The page is complete a moment before the system has drawn it.
        eventually "something to see of $screen" is_drawn
        adb exec-out screencap -p >"$RCLINC_PICTURES/$name"
        echo "ok   picture $name"
    done 3<<'SCREENS'
phone 1080x2400 420 1.0 en-US setup Welcome
phone 1080x2400 420 1.0 en-US images
phone 1080x2400 420 1.0 zh-Hant-TW images
phone 1080x2400 420 1.0 zh-Hant-TW adding scan
phone 1080x2400 420 1.0 zh-Hant-TW Settings
phone 1080x2400 420 1.0 ja-JP Devices
phone-side 2400x1080 420 1.0 zh-Hant-TW images
phone-letters 1080x2400 420 2.0 zh-Hant-TW images
tablet 1600x2560 320 1.0 zh-Hant-TW images
tablet-side 2560x1600 320 1.0 en-US checked warn
SCREENS
    adb shell cmd locale set-app-locales "$app" --locales ''
    pretend_nothing
}

# The button for a newer version opens one page, always the same. Nothing gets there: the
# emulator is offline.
test_download() {
    start_over
    adb shell cmd connectivity airplane-mode enable
    launch download
    await download 'self-test: passed'
    eventually "the page in the browser" opens_releases
    adb shell cmd connectivity airplane-mode disable
    echo "ok   download"
}

opens_releases() {
    adb logcat -d -s ActivityTaskManager:I |
        finds 'act=android.intent.action.VIEW dat=https://github.com/'
}

# A new device, with a node inside the app.
test_welcome() {
    start_over
    self_test welcome
    adb shell "run-as $app ls no_backup/rclinc" | finds '^identity.key'
}

# Without any network, the app starts as quickly as ever, for the first time and later.
test_offline() {
    local started
    adb shell cmd connectivity airplane-mode enable
    start_over
    started=$SECONDS
    self_test welcome
    [ $((SECONDS - started)) -le 45 ] || fail "offline: waited $((SECONDS - started)) s"
    adb shell am force-stop "$app"
    started=$SECONDS
    self_test check
    [ $((SECONDS - started)) -le 45 ] || fail "offline: waited $((SECONDS - started)) s"
    adb shell cmd connectivity airplane-mode disable
    echo "ok   offline"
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
    adb shell dumpsys activity activities | grep -E 'ResumedActivity' | finds "$1"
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

from_computer() {
    printf 'RCLINC_TEST_MARKER_%s' "$1" | computer push >/dev/null
}

go_home() {
    adb shell input keyevent KEYCODE_HOME
}

# Brings the app back as the user would.
come_back() {
    adb shell am start -n "$app/.MainActivity" >/dev/null
    eventually "the app in front" in_front "$app/.MainActivity"
}

is_running() {
    adb shell pidof "$app" >/dev/null
}

is_gone() {
    ! is_running
}

# In front, what comes from the computer is in the clipboard (needs "pair").
test_receive() {
    adb shell am force-stop "$app"
    launch receive
    await receive 'at: in front'
    from_computer 'while in front'
    await receive 'self-test: passed'
    echo "ok   receive: $line"
    leaves_nothing receive
}

# Whether the service for staying connected is there, as the kind that has no time limit.
is_kept() {
    adb shell dumpsys activity services "$app" >"$work/services"
    grep -q 'KeepService' "$work/services" && grep -q 'isForeground=true' "$work/services" &&
        grep -Eq 'types=(0x)?0*10( |$)' "$work/services"
}

# Stays connected while another app is in front (D88, needs "pair").
test_stay() {
    local started truth
    adb shell am force-stop "$app"
    [ "$api" -lt 33 ] || adb shell pm grant "$app" android.permission.POST_NOTIFICATIONS
    # Android 15 ends some kinds of services after hours. Here it would be after seconds.
    [ "$api" -lt 35 ] ||
        adb shell device_config put activity_manager data_sync_fgs_timeout_duration 3000
    launch stay
    await stay 'at: kept'
    started=$SECONDS
    is_kept || { cat "$work/services" >&2; fail "stay: there is no service"; }
    adb shell dumpsys notification --noredact | finds 'rclinc stays connected' ||
        fail "stay: there is no notification"
    go_home
    await stay 'at: behind'
    eventually "the time limit of other services" past $((started + 10))
    from_computer 'in the background'
    await stay 'at: arrived'
    is_kept || fail "stay: the service has ended"
    leaves_nothing stay
    # What another app finds there is the truth. The app has to come to the same conclusion.
    tester paste 'pastes a text'
    case $line in
        *"$(printf 'RCLINC_TEST_MARKER_in the background' | sha256sum | cut -d' ' -f1)"*)
            truth='works; in the background as well' ;;
        *) truth='ignored in the background' ;;
    esac
    go_home
    come_back
    await stay 'self-test: passed'
    [[ $line == *"$truth"* ]] || fail "stay: it $truth, but the app says: $line"
    ! is_kept || fail "stay: the service is still there"
    ! adb shell dumpsys notification --noredact | finds 'rclinc stays connected' ||
        fail "stay: the notification is still there"
    [ "$api" -lt 35 ] ||
        adb shell device_config delete activity_manager data_sync_fgs_timeout_duration >/dev/null
    echo "ok   stay: $line"
}

past() {
    [ "$SECONDS" -ge "$1" ]
}

# A phone that ignores what the app writes from the background shows a notification (needs "pair").
test_ignored() {
    adb shell am force-stop "$app"
    launch 'stay ignored'
    await ignored 'at: kept'
    go_home
    await ignored 'at: behind'
    adb shell cmd appops set "$app" WRITE_CLIPBOARD ignore
    from_computer 'ignored at first'
    await ignored 'at: arrived'
    adb shell cmd appops set "$app" WRITE_CLIPBOARD allow
    come_back
    await ignored 'at: back'
    go_home
    await ignored 'at: behind again'
    from_computer 'with a notification'
    await ignored 'at: offered'
    leaves_nothing ignored
    adb shell cmd statusbar expand-notifications
    tap_text 'Something new from another device'
    eventually "a pressed notification" has_pressed
    adb shell cmd statusbar collapse
    come_back
    await ignored 'self-test: passed'
    echo "ok   ignored: $line"
}

has_pressed() {
    log | finds 'what has arrived is in the clipboard'
}

# The other app for tests begins with the same name.
not_in_front() {
    ! in_front "$app/"
}

no_small_window() {
    ! in_front 'SendActivity\|ClipActivity'
}

# The system ends the process in the background, and the app catches up (needs "pair").
test_return() {
    adb shell am force-stop "$app"
    come_back
    eventually "the app" is_running
    go_home
    eventually "another app in front" not_in_front
    # Only ends what the user does not notice, like the system when it needs memory.
    eventually "the end of the process" kill_cached
    from_computer 'while the app was gone'
    # The system would restore the window together with what it was started with.
    launch returned --activity-clear-task
    await returned 'self-test: passed'
    echo "ok   return: $line"
    # This is what it does for a user.
    go_home
    eventually "another app in front" not_in_front
    eventually "the end of the process" kill_cached
    come_back
    eventually "the page of before" shows Devices
    echo "ok   return, as the system restores it"
}

# Whether the page in front has this text.
shows() {
    adb shell uiautomator dump /data/local/tmp/window.xml
    adb shell cat /data/local/tmp/window.xml | finds -E "(text|content-desc)=\"$1\""
}

kill_cached() {
    adb shell am kill "$app"
    is_gone
}

# Lets the other app do something, and waits until it says $2. Leaves that line in "line".
tester() {
    local end=$((SECONDS + 90)) doing=$1 wanted=$2
    shift 2
    # It would be in front of the other app, which then does nothing.
    eventually "the end of the small window" no_small_window
    adb logcat -c
    adb shell "am force-stop $app.tester; \
        am start -n $app.tester/.TesterActivity --es do $doing $*" >/dev/null
    while true; do
        line=$(adb logcat -d -s tester:I AndroidRuntime:E |
            grep -m1 -E "$wanted|Process: $app.tester," || true)
        case $line in
            *"Process: $app.tester,"*) fail "the other app, for $doing" ;;
            ?*) return ;;
        esac
        [ "$SECONDS" -lt "$end" ] || fail "the other app never said \"$wanted\" for $doing"
        sleep 0.5
    done
}

# Another app copies a text.
copy() {
    tester copy copied "--es text '$1' --ez private ${2:-false}"
}

# Sharing in another app (needs "pair").
test_share() {
    adb shell am force-stop "$app"
    adb shell "am start -a android.intent.action.SEND -t text/plain -n $app/.SendActivity \
        --es android.intent.extra.TEXT 'RCLINC_TEST_MARKER_shared'" >/dev/null
    eventually "the shared text" computer_has 'RCLINC_TEST_MARKER_shared'
    # The app in which the text was selected gets nothing back.
    tester select 'got nothing back' "--es text 'RCLINC_TEST_MARKER_selected'"
    eventually "the selected text" computer_has 'RCLINC_TEST_MARKER_selected'
    leaves_nothing share
    echo "ok   share, from another app and from a selection"
}

# The button in the app, and nothing reads the clipboard before (needs "pair").
test_button() {
    adb shell am force-stop "$app"
    copy 'RCLINC_TEST_MARKER_with the button'
    adb shell am force-stop "$app"
    launch button
    await button 'at: offered'
    ! log | sed '/at: offered/q' | grep 'the clipboard is read' ||
        fail "button: the clipboard was read before"
    await button 'self-test: passed'
    log | finds 'the clipboard is read' || fail "button: nobody has read the clipboard"
    eventually "the text" computer_has 'RCLINC_TEST_MARKER_with the button'
    leaves_nothing button
    echo "ok   button: $line"
}

# Presses the tile in the quick settings. The system ignores that until it has prepared the tile.
tap_tile() {
    local end=$((SECONDS + 60)) next=0 before
    before=$(count_presses)
    adb shell cmd statusbar add-tile "$app/$app.SendTile"
    adb shell cmd statusbar expand-settings
    until [ "$(count_presses)" -gt "$before" ]; do
        [ "$SECONDS" -lt "$end" ] || fail "waited a minute for: a pressed tile"
        if [ "$SECONDS" -ge "$next" ]; then
            adb shell cmd statusbar click-tile "$app/$app.SendTile"
            next=$((SECONDS + 5))
        fi
        sleep 0.2
    done
}

count_presses() {
    log | grep -c 'the tile is pressed' || true
}

# The quick settings (needs "pair").
test_tile() {
    adb shell am force-stop "$app"
    copy 'RCLINC_TEST_MARKER_with the tile'
    go_home
    eventually "another app in front" not_in_front
    tap_tile
    eventually "the text" computer_has 'RCLINC_TEST_MARKER_with the tile'
    leaves_nothing tile
    echo "ok   tile"
}

# What the other app has marked as private stays here (S5, needs "pair").
test_private() {
    adb shell am force-stop "$app"
    copy 'RCLINC_TEST_MARKER_private' true
    adb shell am force-stop "$app"
    self_test private
    ! computer_has 'RCLINC_TEST_MARKER_private' || fail "private: it was sent"
}

# --- Images. The computer needs a screen for its clipboard, which only Linux has without a user.

# Puts an image into the clipboard of the computer that is different from all others, and prints
# the hash of the file.
computer_copies_image() {
    python3 -I - "$work/image.png" <<'PYTHON'
import os, struct, sys, zlib
def part(kind, data):
    return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
width, height = 200, 100
rows = b"".join(b"\0" + os.urandom(width * 3) for _ in range(height))
with open(sys.argv[1], "wb") as file:
    file.write(b"\x89PNG\r\n\x1a\n"
        + part(b"IHDR", struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0))
        + part(b"tEXt", b"Comment\0RCLINC_TEST_MARKER_image")
        + part(b"IDAT", zlib.compress(rows)) + part(b"IEND", b""))
PYTHON
    # It stays there for those who paste, and must not keep the output of this function open.
    DISPLAY=$screen xclip -selection clipboard -t image/png -i "$work/image.png" >/dev/null 2>&1
    sha256sum "$work/image.png" | cut -d' ' -f1
}

computer_image() {
    DISPLAY=$screen timeout 5 xclip -selection clipboard -t image/png -o 2>/dev/null
}

computer_has_image() {
    [ "$(computer_image | sha256sum | cut -d' ' -f1)" = "$1" ]
}

# Width and height of the image in the clipboard of the computer.
computer_image_size() {
    computer_image | python3 -I -c '
import struct, sys
print(*struct.unpack(">II", sys.stdin.buffer.read(24)[16:24]), sep="x")'
}

# What came last is an image with this size.
is_image_size() {
    [ "$(computer_image_size)" = "$1" ]
}

# Which copies the computer has. It only keeps the last ten, so their number says nothing.
copies() {
    computer history --json | python3 -I -c '
import json, sys
for entry in json.load(sys.stdin)["entries"]:
    print(entry["device"], entry["counter"])'
}

remember_copies() {
    copies >"$work/copies"
}

count_new_copies() {
    copies | grep -cvxF -f "$work/copies" || true
}

no_screen() {
    [ -z "$screen" ] && echo "--   $1: needs xvfb and xclip"
}

# From the computer into another app on the phone, which gets the same file (needs "pair").
test_image() {
    local hash address
    no_screen image && return
    adb shell am force-stop "$app"
    launch image
    await image 'at: in front'
    # Until then, what was copied on the phone before stays in the clipboard.
    eventually "the time in which that is so" past $((SECONDS + 16))
    hash=$(computer_copies_image)
    await image 'self-test: passed'
    leaves_nothing image
    tester paste "pastes an image $hash"
    address=${line##* from }
    echo "ok   image: the other app has pasted the same file"

    # Sending it back makes no new item (S28).
    remember_copies
    go_home
    eventually "another app in front" not_in_front
    tap_tile
    eventually "the small window" in_front ClipActivity
    eventually "the end of it" not_in_front
    from_computer 'after the image'
    [ "$(count_new_copies)" -eq 1 ] || fail "image: it became a new item"

    # Nobody gets at it without the system: neither with the address of before nor with others (S35).
    for address in "$address" "content://$app.picture/0123456789abcdef0123456789abcdef" \
        "content://$app.picture/"; do
        tester probe 'is refused' "--es address '$address'"
        echo "ok   image: ${line#*: }"
    done
}

# From other apps on the phone to the computer (needs "pair").
test_send_image() {
    local hash
    no_screen send_image && return
    adb shell am force-stop "$app"
    tester share_image offers
    hash=$(sed 's/.*offers \([0-9a-f]*\).*/\1/' <<<"$line")
    eventually "the shared image" computer_has_image "$hash"
    tester copy_image copied
    hash=$(adb logcat -d -s tester:I | sed -n 's/.*offers \([0-9a-f]*\).*/\1/p')
    go_home
    eventually "another app in front" not_in_front
    tap_tile
    eventually "the copied image" computer_has_image "$hash"
    # A photo is in another format and becomes a PNG of the same size.
    tester share_image offers '--es kind photo'
    eventually "the photo" is_image_size 1600x1200
    echo "ok   send_image, from another app, the clipboard and as a photo"
}

# An image that is too large leads to a question (needs "pair").
test_large_image() {
    local size swipe
    no_screen large_image && return
    remember_copies
    # The worst that can happen to the question: a small phone on its side, and large letters.
    pretend 1280x720 320 2.0
    swipe='640 500 640 250'
    tester share_image offers '--es kind large'
    # It would remember the answer.
    tap remember
    tap no
    eventually "the answer" not_in_front
    swipe=
    pretend_nothing
    [ "$(count_new_copies)" -eq 0 ] || fail "large_image: it was sent"
    tester share_image offers '--es kind large'
    tap yes
    eventually "a smaller copy" is_smaller_copy
    size=$(computer_image_size)
    adb shell "run-as $app cat no_backup/rclinc/config.toml" | finds 'large_images = "shrink"' ||
        fail "large_image: the answer was forgotten"
    # Now it does not ask any more.
    tester share_image offers '--es kind large'
    eventually "another smaller copy" has_new_copies 2
    echo "ok   large_image: became $size"
}

is_smaller_copy() {
    local size
    size=$(computer_image_size)
    [ "${size%x*}" -gt 2000 ] && [ "${size%x*}" -lt 4000 ]
}

has_new_copies() {
    [ "$(count_new_copies)" -eq "$1" ]
}

# Images wait for the user where the traffic costs money (needs "pair").
test_metered() {
    no_screen metered && return
    adb shell am force-stop "$app"
    # The mobile network of the emulator remains.
    adb shell svc wifi disable
    launch metered
    await metered 'at: metered'
    computer_copies_image >/dev/null
    await metered 'self-test: passed'
    adb shell svc wifi enable
    echo "ok   metered: $line"
}

# Sharing before the first setup leads there.
test_early() {
    start_over
    adb shell "am start -a android.intent.action.SEND -t text/plain -n $app/.SendActivity \
        --es android.intent.extra.TEXT 'RCLINC_TEST_MARKER_too early'" >/dev/null
    tap open
    eventually "the app" in_front MainActivity
    leaves_nothing early
    echo "ok   early"
}

# The system takes no picture of the page with what was copied (S33, needs "pair").
test_secure() {
    adb shell am force-stop "$app"
    launch show
    await secure 'at: shown'
    adb shell dumpsys window windows | grep -A30 "$app/$app.MainActivity" | finds SECURE ||
        fail "secure: the window is not protected"
    is_blank front || fail "secure: a picture of the screen shows the page"
    adb shell input keyevent KEYCODE_APP_SWITCH
    eventually "the recent apps" is_behind
    eventually "the end of the movement" is_still
    is_blank recent || fail "secure: the recent apps show the page"
    adb shell input keyevent KEYCODE_HOME
    # Otherwise, the two pictures before would prove nothing.
    eventually "a picture that is not blank" is_drawn
    adb shell am force-stop "$app"
    echo "ok   secure"
}

# The system can show something else while the app still counts as the one in front.
is_behind() {
    ! adb shell dumpsys window | grep mCurrentFocus | finds "$app/"
}

# Whether nothing moves on the screen.
is_still() {
    adb exec-out screencap >"$work/still.raw"
    adb exec-out screencap >"$work/again.raw"
    [ -s "$work/still.raw" ] && cmp -s "$work/still.raw" "$work/again.raw"
}

is_drawn() {
    is_still && ! is_blank drawn 10
}

# Whether the middle of the screen has nothing in it, from $2 percent of its height.
is_blank() {
    adb exec-out screencap >"$work/$1.raw"
    python3 -I - "$work/$1.raw" "${2:-35}" <<'PYTHON'
import struct, sys
data = open(sys.argv[1], "rb").read()
width, height = struct.unpack("<II", data[:8])
start = len(data) - width * height * 4
colours = set()
for y in range(height * int(sys.argv[2]) // 100, height * 65 // 100, 3):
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
    local transports
    adb shell bmgr enable true
    # That of Google wants an account and a network.
    transports=$(adb shell bmgr list transports)
    if grep -q 'com.android.localtransport/.LocalTransport' <<<"$transports"; then
        adb shell bmgr transport com.android.localtransport/.LocalTransport
    fi
    eventually "the answer of the backup service, one of: $transports" is_no_backup
    echo "ok   backup: $(cat "$work/backup")"
}

is_no_backup() {
    adb shell bmgr backupnow "$app" >"$work/backup" 2>&1 || true
    grep -qi 'not allowed\|not eligible' "$work/backup"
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
    tap_what "resource-id=\"[^\"]*:id/($1)\""
}

# The same with a text.
tap_text() {
    tap_what "text=\"$1\""
}

tap_what() {
    local end=$((SECONDS + 60)) x y before=
    while true; do
        adb shell uiautomator dump /data/local/tmp/window.xml >/dev/null 2>&1 || true
        read -r x y < <(adb shell cat /data/local/tmp/window.xml 2>/dev/null |
            tr '>' '\n' | grep -E "$1" | head -1 |
            sed 's/.*bounds="\[\([0-9]*\),\([0-9]*\)\]\[\([0-9]*\),\([0-9]*\)\]".*/\1 \2 \3 \4/' |
            awk '{ print int(($1 + $3) / 2), int(($2 + $4) / 2) }') || true
        # What is still moving would be somewhere else by then.
        if [ -n "${x:-}" ] && [ "$x $y" = "$before" ]; then
            adb shell input tap "$x" "$y"
            return
        fi
        before="${x:-} ${y:-}"
        if [ "$SECONDS" -ge "$end" ]; then
            # Without the texts.
            adb shell cat /data/local/tmp/window.xml | grep -o 'resource-id="[^"]*"' | sort -u >&2
            adb shell dumpsys activity activities | grep ResumedActivity >&2
            adb shell dumpsys package "$app" | grep -A1 'permission.*: granted' >&2
            fail "there was nothing to tap: $1"
        fi
        if [ -n "${swipe:-}" ]; then
            # It may be further down.
            # shellcheck disable=SC2086 # four numbers
            adb shell input swipe $swipe
        fi
        sleep 1
    done
}

# Android 17 asks whether the app may talk to others in the same network, and the user says no.
test_local_network() {
    if [ "$api" -lt 37 ]; then
        echo "--   local_network: this version does not ask"
        return
    fi
    start_over "as new"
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
    # The first time that the network goes away has to be while the app is in front: twice, an
    # Android 14 has hung there.
    tests=(screens layout pictures download welcome pair reconnect offline pair receive stay ignored return share
        button tile private reconnect image send_image large_image reconnect metered
        secure check scan camera early backup key local_network)
fi
adb install -r -g "$apk" >/dev/null
adb install -r "$tester_apk" >/dev/null
api=$(adb shell getprop ro.build.version.sdk | tr -d '\r')
echo "== Android $(adb shell getprop ro.build.version.release | tr -d '\r'), API $api"
# Starting it in here keeps it for all tests.
start_computer
failed=()
for test in "${tests[@]}"; do
    # The others can still tell something. Without the "if", a failure inside ends the test at once.
    set +e
    (set -e; "test_$test") </dev/null &
    running=$!
    end=$((SECONDS + 600))
    while kill -0 "$running" 2>/dev/null; do
        if [ "$SECONDS" -ge "$end" ]; then
            echo "FAIL $test: it took more than ten minutes, with one of these:" >&2
            # shellcheck disable=SC2009 # pgrep does not show the arguments on every system
            ps -ax -o pid,ppid,args | grep -e "adb -s $serial" -e xclip -e "$program" >&2
            kill "$running"
        fi
        sleep 0.2
    done
    wait "$running"
    code=$?
    set -e
    if [ "$code" -ne 0 ]; then
        echo "     $test has failed" >&2
        failed+=("$test")
        # It may have left these behind.
        adb shell am force-stop "$app"
        adb shell "run-as $app sed -i /keep_connected/d no_backup/rclinc/config.toml"
        adb shell cmd appops set "$app" WRITE_CLIPBOARD allow
        adb shell cmd connectivity airplane-mode disable
        adb shell cmd statusbar collapse
        adb shell svc wifi enable
        pretend_nothing
    fi
done
if [ ${#failed[@]} -gt 0 ]; then
    echo "FAILED: ${failed[*]}" >&2
    exit 1
fi
