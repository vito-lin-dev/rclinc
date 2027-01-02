#!/usr/bin/env bash
# All checks of the app for Android that need no phone and no emulator: builds the APK for tests,
# and runs the lints and the tests of the part in Kotlin. The tests of the part in Rust are in
# scripts/check-gui.sh, which needs no tools for Android.
#
#   scripts/check-android.sh                 for phones and for the emulators of the CI
#   scripts/check-android.sh aarch64         only for phones, which takes half the time
#
# docs/ANDROID.md says what has to be installed, and how this fits into 8 GB of memory.
set -euo pipefail
cd "$(dirname "$0")/../crates/rclinc-mobile"

: "${ANDROID_HOME:?is not set, see docs/ANDROID.md}"
: "${NDK_HOME:?is not set, see docs/ANDROID.md}"
: "${JAVA_HOME:?is not set, see docs/ANDROID.md}"

targets=("$@")
if [ ${#targets[@]} -eq 0 ]; then
    targets=(aarch64 x86_64)
fi
# The app would be slow without any optimisation, and ten times as large with debug information.
export CARGO_PROFILE_DEV_OPT_LEVEL=1 CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_DEV_STRIP=symbols
export CARGO_INCREMENTAL=0
options=()
for target in "${targets[@]}"; do
    options+=(--target "$target")
done

# Tauri starts Cargo twice, and only the first time with these flags. Everything would be compiled
# twice without them here.
compiler=$(echo "$NDK_HOME"/toolchains/llvm/prebuilt/*/bin)
flags='-Clink-arg=-landroid -Clink-arg=-llog -Clink-arg=-lOpenSLES'
export CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS=$flags
export CARGO_TARGET_X86_64_LINUX_ANDROID_RUSTFLAGS=$flags
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$compiler/aarch64-linux-android29-clang
export CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER=$compiler/x86_64-linux-android29-clang

echo "== the APK for tests (${targets[*]})"
cargo tauri android build --debug --apk --ci "${options[@]}" -- --locked
echo "== lints of the part in Rust"
# As Tauri calls it, so that Cargo uses what it has compiled already.
ANDROID_NATIVE_API_LEVEL=29 TARGET_AR="$compiler/llvm-ar" \
    TARGET_CC="$compiler/aarch64-linux-android29-clang" \
    TARGET_CXX="$compiler/aarch64-linux-android29-clang++" \
    cargo clippy --lib --locked --target aarch64-linux-android -- -D warnings
echo "== lints and tests of the part in Kotlin"
cd gen/android
# Cargo has made the library above already.
./gradlew --quiet :app:lintUniversalDebug :app:testUniversalDebugUnitTest :tester:assembleDebug \
    -x rustBuildUniversalDebug -x rustBuildArm64Debug -x rustBuildX86_64Debug \
    -x rustBuildArmDebug -x rustBuildX86Debug
apk=$PWD/app/build/outputs/apk/universal/debug/app-universal-debug.apk
echo "== the version"
newest=$(ls -d "$ANDROID_HOME"/build-tools/* | sort -V | tail -1)
version=$(../../../../scripts/version.sh)
"$newest/aapt2" dump badging "$apk" | grep "^package: .* versionName='$version' " || {
    echo "the APK does not say that it is version $version" >&2
    exit 1
}
echo "== what other apps can reach (S35)"
# The APK also has what all the libraries bring along.
found=$("$newest/aapt2" dump xmltree --file AndroidManifest.xml "$apk" | python3 -I -c '
import re, sys
name = None
for line in sys.stdin:
    if re.search(r"E: [a-z]", line):
        name = None
    if found := re.search(r"android:name\(.*?\)=\"(.*?)\"", line):
        name = name or found[1]
    if re.search(r"android:exported\(.*?\)=true", line):
        print("exported", name.rsplit(".", 1)[1])
    if "EmojiCompatInitializer" in line:
        print("asks Google Play services for symbols")
    if found := re.search(r"=\"(android\.permission\..*?)\"", line):
        print("uses", found[1].rsplit(".", 1)[1])
' | sort -u)
expected='exported MainActivity
exported SendActivity
exported SendTile
uses ACCESS_LOCAL_NETWORK
uses ACCESS_NETWORK_STATE
uses BIND_QUICK_SETTINGS_TILE
uses CAMERA
uses CHANGE_WIFI_MULTICAST_STATE
uses FOREGROUND_SERVICE
uses FOREGROUND_SERVICE_CONNECTED_DEVICE
uses INTERNET
uses POST_NOTIFICATIONS'
diff <(echo "$expected") <(echo "$found") || { echo "the manifest has something else" >&2; exit 1; }
ls -l "$apk" "$PWD/tester/build/outputs/apk/debug/tester-debug.apk"
