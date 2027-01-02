#!/usr/bin/env bash
# Adds checksums to the packages of a tag and creates the release on GitHub. Anyone can see
# it from then on, so this only runs on the CI, where the owner starts it by pushing the tag.
#
# The app for Android is only there if the owner has a key to sign it with (D91). Any other APK
# ends this.
#
# Usage: scripts/publish.sh <tag> <directory with the packages>
set -euo pipefail
cd "$(dirname "$0")/.."

tag=${1:?usage: scripts/publish.sh <tag> <directory>}
files=${2:?usage: scripts/publish.sh <tag> <directory>}
if [ "${GITHUB_ACTIONS:-}" != true ]; then
    echo "this creates a public release, so it only runs on the CI" >&2
    exit 1
fi
version=$(scripts/version.sh "$tag")
android=()
number=9
if [ -e "$files/rclinc-$version-android.apk" ]; then
    scripts/check-apk.sh "$files/rclinc-$version-android.apk"
    android=(android)
    number=10
else
    echo "::notice title=Android::This release has no app for Android, because there is no key."
fi
others=$(find "$files" -name '*.apk' ! -path "$files/rclinc-$version-android.apk")
if [ -n "$others" ]; then
    echo "nobody may get these: $others" >&2
    exit 1
fi
notes=$(mktemp)
trap 'rm -f "$notes"' EXIT

(cd "$files" && shasum -a 256 rclinc-* > SHA256SUMS && cat SHA256SUMS)
# Archives for four systems, two disk images, one installer and two packages, and perhaps an APK.
count=$(wc -l < "$files/SHA256SUMS")
if [ "$count" -ne "$number" ]; then
    echo "there are $count packages instead of $number" >&2
    exit 1
fi

options=()
{
    if [ "$tag" != "v$version" ]; then
        # GitHub never shows a pre-release as the latest version.
        options=(--prerelease)
        echo "A candidate for $version, for testing. The files are named like those of $version." \
            "\`rclinc --version\` shows the commit it was built from."
        echo
    fi
    scripts/release-notes.sh "$tag" ${android[@]+"${android[@]}"}
} > "$notes"
# Without a tag on GitHub, `gh` would create one.
gh release create "$tag" "$files"/* --repo "$GITHUB_REPOSITORY" --verify-tag \
    --title "rclinc $tag" --notes-file "$notes" ${options[@]+"${options[@]}"}
