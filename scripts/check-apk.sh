#!/usr/bin/env bash
# Fails unless an APK is one that people may get: this version of rclinc, with a signature, but
# not with the key that every installation of the tools for Android has, and not for debugging.
# Whoever installs one with another key can never update to ours.
#
# Usage: scripts/check-apk.sh <file>
set -euo pipefail
cd "$(dirname "$0")/.."

apk=${1:?usage: scripts/check-apk.sh <file>}
version=$(scripts/version.sh)
app=io.github.vito_lin_dev.rclinc
: "${ANDROID_HOME:?is not set, see docs/ANDROID.md}"
# The newest ones.
tools=$(find "$ANDROID_HOME/build-tools" -mindepth 1 -maxdepth 1 | sort -V | tail -1)

refuse() {
    echo "$apk: $1" >&2
    exit 1
}

signature=$("$tools/apksigner" verify --verbose --print-certs "$apk") ||
    refuse "has no valid signature"
if grep -q 'certificate DN:.*Android Debug' <<<"$signature"; then
    refuse "is signed with the key for tests"
fi
about=$("$tools/aapt2" dump badging "$apk")
grep -q "^package: name='$app' .*versionName='$version'" <<<"$about" ||
    refuse "is not rclinc $version"
if grep -q '^application-debuggable' <<<"$about"; then
    refuse "is for debugging"
fi
# The owner can compare this with the one of the release before.
grep 'certificate SHA-256 digest' <<<"$signature"
