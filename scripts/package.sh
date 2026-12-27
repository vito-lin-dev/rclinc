#!/usr/bin/env bash
# Builds the programs for one system, runs them, and packs them for a download.
#
# Usage: scripts/package.sh <target>, for example aarch64-apple-darwin
#
# The archive ends up in target/package. The target has to be one that this computer can
# run, because a program that was never started is not worth publishing.
set -euo pipefail
cd "$(dirname "$0")/.."

target=${1:?usage: scripts/package.sh <target>}
version=$(scripts/version.sh)
built=${CARGO_TARGET_DIR:-target}/$target/release
name=rclinc-$version-$target
stage=target/package/$name

cargo build --release --locked --package rclinc-daemon --target "$target"

rm -rf "$stage"
mkdir -p "$stage/docs"
cp README.md CHANGELOG.md LICENSE-MIT LICENSE-APACHE "$stage"
cp docs/INSTALL.md "$stage/docs"
case $target in
    *windows*)
        # The second one starts the daemon without a window and has to be next to the first.
        cp "$built/rclinc.exe" "$built/rclinc-background.exe" "$stage"
        program=$stage/rclinc.exe
        ;;
    *linux*)
        cp "$built/rclinc" "$stage"
        mkdir "$stage/gnome-extension"
        cp gnome-extension/extension.js gnome-extension/metadata.json "$stage/gnome-extension"
        program=$stage/rclinc
        ;;
    *)
        cp "$built/rclinc" "$stage"
        program=$stage/rclinc
        ;;
esac

says=$("$program" --version | head -n 1 | tr -d '\r')
echo "$says"
if [ "$says" != "rclinc $version" ]; then
    echo "expected: rclinc $version" >&2
    exit 1
fi
# Whoever has a problem has to be able to say which build it is.
commit=$(git rev-parse HEAD | cut -c 1-7)
"$program" --version | tr -d '\r' | grep -x "commit $commit"

cd target/package
case $target in
    *windows*)
        rm -f "$name.zip"
        powershell -NoProfile -Command "Compress-Archive -Path '$name' -DestinationPath '$name.zip'"
        ;;
    *) tar -czf "$name.tar.gz" "$name" ;;
esac
rm -r "$name"
ls -l
