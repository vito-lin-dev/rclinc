#!/usr/bin/env bash
# Tries the app as people get it, in the emulator that scripts/emulator.sh has started. The tests in
# scripts/test-android.sh need a build for debugging, in which nothing was left out to save room.
#
#   scripts/emulator.sh 34 scripts/test-android-release.sh <apk>
set -euo pipefail
cd "$(dirname "$0")/.."

serial=${RCLINC_EMULATOR:?start this with scripts/emulator.sh}
apk=${1:?usage: scripts/test-android-release.sh <apk>}
app=io.github.vito_lin_dev.rclinc
: "${ANDROID_HOME:?is not set, see docs/ANDROID.md}"

adb() {
    "$ANDROID_HOME/platform-tools/adb" -s "$serial" "$@"
}

if [ "$(adb emu avd name | head -1 | tr -d '\r')" != rclinc-test ]; then
    echo "$serial is not the emulator for tests" >&2
    exit 1
fi

# Waits until the window says $1.
says() {
    local end=$((SECONDS + 90))
    while true; do
        adb shell uiautomator dump /data/local/tmp/window.xml >/dev/null 2>&1 || true
        if adb shell cat /data/local/tmp/window.xml 2>/dev/null | grep -F "$1" >/dev/null; then
            echo "ok   \"$1\""
            return
        fi
        if [ "$SECONDS" -ge "$end" ]; then
            echo "FAIL the window never said \"$1\"" >&2
            adb logcat -d -s rclinc:V RustStdoutStderr:V AndroidRuntime:E libc:F DEBUG:F chromium:V |
                grep -v 'bind attrib' | tail -80 >&2
            {
                adb shell dumpsys window | grep -m2 -e mCurrentFocus -e mFocusedApp
                adb logcat -d -b events,system | grep -F "$app" | grep -i -e kill -e died -e anr | tail -5
                adb shell cat /data/local/tmp/window.xml | grep -o 'text="[^"]\+"' | head -20
            } >&2 || true
            exit 1
        fi
        sleep 1
    done
}

adb install -r "$apk" >/dev/null
if adb shell run-as "$app" id >/dev/null 2>&1; then
    echo "FAIL anybody with a cable can look into the app" >&2
    exit 1
fi
# Nobody has set it up, so it connects to nothing.
adb shell am start -W -n "$app/.MainActivity" >/dev/null
says 'rclinc shares what you copy'
adb shell input keyevent KEYCODE_HOME
adb shell "am start -W -a android.intent.action.SEND -t text/plain -n $app/.SendActivity \
    --es android.intent.extra.TEXT 'something'" >/dev/null
says ':id/open"'
adb uninstall "$app" >/dev/null
