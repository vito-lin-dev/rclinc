#!/usr/bin/env bash
# Builds the app for Android as people get it, and signs it.
#
# Usage: scripts/package-android.sh [aarch64] [x86_64]
#
# The file ends up in target/package. Needs the tools that docs/ANDROID.md lists, and the key in
# the variables that docs/RELEASING.md describes. Without a key there is no file: whoever installs
# one with another key can never update to ours (D91).
set -euo pipefail
cd "$(dirname "$0")/.."

version=$(scripts/version.sh)
package=$PWD/target/package
: "${ANDROID_HOME:?is not set, see docs/ANDROID.md}"
: "${NDK_HOME:?is not set, see docs/ANDROID.md}"
: "${JAVA_HOME:?is not set, see docs/ANDROID.md}"
if [ -z "${ANDROID_KEYSTORE:-}" ]; then
    echo "there is no key to sign the app with, so there is no app for Android"
    # Also at the top of the run on GitHub.
    [ -z "${GITHUB_ACTIONS:-}" ] ||
        echo "::notice title=Android::No app for Android, because there is no key to sign it with."
    exit 0
fi
: "${ANDROID_KEYSTORE_PASSWORD:?is not set, but there is a key}"
: "${ANDROID_KEY_ALIAS:?is not set, but there is a key}"
: "${ANDROID_KEY_PASSWORD:?is not set, but there is a key}"
# Only for apksigner. Nothing that is built gets to see them.
secrets=(ANDROID_KEYSTORE="$ANDROID_KEYSTORE" ANDROID_KEYSTORE_PASSWORD="$ANDROID_KEYSTORE_PASSWORD"
    ANDROID_KEY_PASSWORD="$ANDROID_KEY_PASSWORD")
unset ANDROID_KEYSTORE ANDROID_KEYSTORE_PASSWORD ANDROID_KEY_PASSWORD

targets=("$@")
if [ ${#targets[@]} -eq 0 ]; then
    # All phones with Android 10 that are still in use have such a processor.
    targets=(aarch64)
fi
options=()
for target in "${targets[@]}"; do
    options+=(--target "$target")
done
# Tauri starts Cargo twice, see scripts/check-android.sh.
compiler=$(echo "$NDK_HOME"/toolchains/llvm/prebuilt/*/bin)
flags='-Clink-arg=-landroid -Clink-arg=-llog -Clink-arg=-lOpenSLES'
export CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS=$flags
export CARGO_TARGET_X86_64_LINUX_ANDROID_RUSTFLAGS=$flags
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$compiler/aarch64-linux-android29-clang
export CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER=$compiler/x86_64-linux-android29-clang
# Nobody can read a stack from a phone, and every update is a full download.
export CARGO_PROFILE_RELEASE_STRIP=symbols CARGO_PROFILE_RELEASE_LTO=thin

(cd crates/rclinc-mobile && cargo tauri android build --apk --ci "${options[@]}" -- --locked)
outputs=crates/rclinc-mobile/gen/android/app/build/outputs/apk/universal/release
unsigned=$outputs/app-universal-release-unsigned.apk

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
tools=$(find "$ANDROID_HOME/build-tools" -mindepth 1 -maxdepth 1 | sort -V | tail -1)
# Some processors use memory in pieces of 16 KB, and the libraries have to fit.
"$tools/zipalign" -P 16 -f 4 "$unsigned" "$work/aligned.apk"
umask 077
env "${secrets[@]}" sh -c 'printf %s "$ANDROID_KEYSTORE"' | base64 -d >"$work/key"
umask 022
mkdir -p "$package"
apk=$package/rclinc-$version-android.apk
env "${secrets[@]}" "$tools/apksigner" sign --ks "$work/key" --ks-key-alias "$ANDROID_KEY_ALIAS" \
    --ks-pass env:ANDROID_KEYSTORE_PASSWORD --key-pass env:ANDROID_KEY_PASSWORD \
    --v4-signing-enabled false --out "$apk" "$work/aligned.apk"
scripts/check-apk.sh "$apk"

# The same for what is inside the libraries.
unzip -q "$apk" 'lib/*' -d "$work"
for library in "$work"/lib/*/*.so; do
    if "$compiler/llvm-readelf" -lW "$library" | awk '$1 == "LOAD" { print $NF }' |
        grep -v -x 0x4000 >&2; then
        echo "$library does not fit pages of 16 KB" >&2
        exit 1
    fi
done

echo "== what takes how much room, in bytes inside the APK"
python3 -I - "$apk" <<'PYTHON'
import collections, sys, zipfile
sizes = collections.Counter()
with zipfile.ZipFile(sys.argv[1]) as apk:
    for entry in apk.infolist():
        name = entry.filename
        kind = name if name.startswith("lib/") or name.endswith((".dex", ".arsc")) else name.split("/")[0]
        sizes[kind] += entry.compress_size
for kind, size in sizes.most_common(12):
    print(f"{size:>10} {kind}")
PYTHON
ls -l "$apk"
