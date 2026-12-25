#!/usr/bin/env bash
# Lets the Homebrew formula install the version with a certain tag.
#
# Usage: scripts/update-formula.sh <tag> [archive]
#
# Downloads the source code of the tag from GitHub to compute its checksum, or takes the
# given archive instead. Changes packaging/homebrew/rclinc.rb and nothing else.
set -euo pipefail
cd "$(dirname "$0")/.."

tag=${1:?usage: scripts/update-formula.sh <tag> [archive]}
formula=packaging/homebrew/rclinc.rb
if ! [[ $tag =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
    echo "$tag is no tag of a version, such as v0.1.0" >&2
    exit 1
fi
url=https://github.com/vito-lin-dev/rclinc/archive/refs/tags/$tag.tar.gz

if [ $# -gt 1 ]; then
    sum=$(shasum -a 256 < "$2")
else
    sum=$(curl --fail --location --silent --show-error "$url" | shasum -a 256)
fi
sum=${sum%% *}

# Both lines belong below `homepage`. Those of an earlier version go away.
text=$(awk -v url="$url" -v sum="$sum" '
    /^  (url|sha256) "/ { next }
    { print }
    /^  homepage "/ { printf "  url \"%s\"\n  sha256 \"%s\"\n", url, sum }
' "$formula")
case $text in
    *"$url"*"$sum"*) printf '%s\n' "$text" > "$formula" ;;
    *)
        echo "$formula has no line with the homepage" >&2
        exit 1
        ;;
esac
echo "$formula installs $tag now"
