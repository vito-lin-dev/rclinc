#!/usr/bin/env bash
# Runs a command together with an emulator of its own, without a window, and ends it afterwards.
#
#   scripts/emulator.sh 34 scripts/test-android.sh
#
# The command gets the serial number in RCLINC_EMULATOR. Only this emulator is ever touched: it
# is called "rclinc-test", and a phone that is connected is left alone. What it needs is
# installed in ANDROID_HOME.
set -euo pipefail

api=${1:?the version of Android as a number, such as 34, and a command}
shift
: "${ANDROID_HOME:?is not set, see docs/ANDROID.md}"
name=rclinc-test
port=5580
serial=emulator-$port
case $(uname -m) in
    arm64 | aarch64) abi=arm64-v8a ;;
    *) abi=x86_64 ;;
esac
case $api in
    # Since then, the versions have two numbers.
    3[789]) image="system-images;android-$api.0;google_apis_playstore;$abi" ;;
    *) image="system-images;android-$api;google_apis;$abi" ;;
esac
image=${RCLINC_IMAGE:-$image}
tools=$(echo "$ANDROID_HOME"/cmdline-tools/latest/bin)
adb=$ANDROID_HOME/platform-tools/adb
emulator=$ANDROID_HOME/emulator/emulator

if "$adb" devices | grep -q "^$serial"; then
    echo "there is an emulator at port $port already" >&2
    exit 1
fi
if [ ! -d "$ANDROID_HOME/${image//;//}" ] || [ ! -x "$emulator" ]; then
    # `yes` ends with an error once nobody reads any more.
    (yes || true) | "$tools/sdkmanager" --install "$image" emulator platform-tools >/dev/null
fi
directory=$(mktemp -d)
# Without this, the two tools look at different places if XDG_CONFIG_HOME is set.
export ANDROID_AVD_HOME=$directory/known
mkdir "$ANDROID_AVD_HOME"
echo no | "$tools/avdmanager" --silent create avd --force --name "$name" --package "$image" \
    --device pixel_6 --path "$directory/avd" >/dev/null

"$emulator" -avd "$name" -port "$port" -no-window -no-audio -no-boot-anim -no-snapshot \
    -gpu swiftshader_indirect -camera-back emulated -camera-front none \
    -memory "${RCLINC_EMULATOR_MEMORY:-2048}" -cores 2 >"$directory/log" 2>&1 &
process=$!

finish() {
    "$adb" -s "$serial" emu kill >/dev/null 2>&1 || true
    for _ in $(seq 30); do
        kill -0 "$process" 2>/dev/null || break
        sleep 1
    done
    kill -9 "$process" 2>/dev/null || true
    wait "$process" 2>/dev/null || true
    "$tools/avdmanager" --silent delete avd --name "$name" >/dev/null 2>&1 || true
    rm -rf "$directory"
}
trap finish EXIT

is_ready() {
    [ "$("$adb" -s "$serial" shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = 1 ] &&
        "$adb" -s "$serial" shell pm path android >/dev/null 2>&1
}

started=$SECONDS
# The system may say that it is ready and then go away once more.
ready=0
while [ "$ready" -lt 3 ]; do
    if is_ready; then
        ready=$((ready + 1))
    else
        ready=0
    fi
    if ! kill -0 "$process" 2>/dev/null; then
        echo "the emulator has ended:" >&2
        tail -30 "$directory/log" >&2
        exit 1
    fi
    if [ $((SECONDS - started)) -gt 600 ]; then
        echo "the emulator has not started within 10 minutes:" >&2
        tail -30 "$directory/log" >&2
        exit 1
    fi
    sleep 2
done
echo "Android $api runs after $((SECONDS - started)) s"
RCLINC_EMULATOR=$serial "$@"
