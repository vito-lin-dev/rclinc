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
    adb shell "run-as $app mkdir -p no_backup/rclinc"
    printf '%s\n' "$settings" |
        adb shell "run-as $app sh -c 'cat > no_backup/rclinc/config.toml'"
}

# Starts the app for the self-test $1 and waits until it has passed.
self_test() {
    local name=$1 started=$SECONDS line
    shift
    adb logcat -c
    adb shell am start -W -n "$app/.MainActivity" --es self_test "$name" "$@" >/dev/null
    while true; do
        line=$(adb logcat -d -s RustStdoutStderr:I rclinc:V AndroidRuntime:E libc:F |
            grep -m1 -E 'self-test: (passed|failed)|FATAL EXCEPTION|Fatal signal' || true)
        case $line in
            *'self-test: passed'*)
                echo "ok   $name ($((SECONDS - started)) s): ${line##*passed: }"
                return
                ;;
            '') ;;
            *)
                break
                ;;
        esac
        if [ $((SECONDS - started)) -gt 180 ]; then
            line="no result within 3 minutes"
            break
        fi
        sleep 1
    done
    echo "FAIL $name: $line" >&2
    adb logcat -d -t 400 -s RustStdoutStderr:V rclinc:V AndroidRuntime:E libc:F DEBUG:F \
        chromium:V Console:V >&2
    exit 1
}

# Every page there is, in both languages.
test_screens() {
    start_over
    self_test screens
    # What was on the pages is nowhere on the disk (S21).
    if adb shell "run-as $app grep -rl RCLINC_TEST_MARKER_ . 2>/dev/null" | grep .; then
        echo "FAIL screens: the app has kept what was on the page" >&2
        exit 1
    fi
}

# A new device, with a node inside the app.
test_welcome() {
    start_over
    self_test welcome
    adb shell "run-as $app ls no_backup/rclinc" | grep -q '^identity.key'
}

tests=("$@")
if [ ${#tests[@]} -eq 0 ]; then
    tests=(screens welcome)
fi
adb install -r -g "$apk" >/dev/null
echo "== $(adb shell getprop ro.build.version.release | tr -d '\r'), API $(adb shell getprop ro.build.version.sdk | tr -d '\r')"
for test in "${tests[@]}"; do
    "test_$test"
done
