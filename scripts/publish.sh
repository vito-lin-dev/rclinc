#!/usr/bin/env bash
# Adds checksums to the packages of a tag and creates the release on GitHub. Anyone can see
# it from then on, so this only runs on the CI, where the owner starts it by pushing the tag.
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
notes=$(mktemp)
trap 'rm -f "$notes"' EXIT

(cd "$files" && shasum -a 256 rclinc-* > SHA256SUMS && cat SHA256SUMS)
# Archives for four systems, two disk images, one installer and two packages.
count=$(wc -l < "$files/SHA256SUMS")
if [ "$count" -ne 9 ]; then
    echo "there are $count packages instead of 9" >&2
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
    scripts/release-notes.sh "$tag"
} > "$notes"
# Without a tag on GitHub, `gh` would create one.
gh release create "$tag" "$files"/* --repo "$GITHUB_REPOSITORY" --verify-tag \
    --title "rclinc $tag" --notes-file "$notes" ${options[@]+"${options[@]}"}
