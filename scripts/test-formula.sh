#!/usr/bin/env bash
# Installs, tests and audits the Homebrew formula. Only for the CI, because it installs rclinc.
#
# Usage: scripts/test-formula.sh look      prints the tag that the formula installs, or fails
#                                          and says why there is nothing to install yet
#        scripts/test-formula.sh release   with that version, as people will install it
#        scripts/test-formula.sh commit    with the source code of the present commit
set -euo pipefail
cd "$(dirname "$0")/.."

formula=packaging/homebrew/rclinc.rb
tap=rclinc/test

look() {
    local tag
    tag=$(sed -n 's|^  url ".*/archive/refs/tags/\(v[0-9.]*\)\.tar\.gz"$|\1|p' "$formula")
    if [ -z "$tag" ]; then
        echo "The formula names no version yet. Run scripts/update-formula.sh after a release." >&2
        return 1
    fi
    if ! git ls-remote --exit-code origin "refs/tags/$tag" > /dev/null; then
        echo "The formula installs $tag, but there is no such tag." >&2
        return 1
    fi
    echo "$tag"
}

case ${1:-} in
    look)
        look
        exit
        ;;
    release)
        version=$(look)
        version=${version#v}
        ;;
    commit) version=$(scripts/version.sh) ;;
    *)
        echo "usage: scripts/test-formula.sh look|release|commit" >&2
        exit 2
        ;;
esac
if [ "${GITHUB_ACTIONS:-}" != true ]; then
    echo "This installs rclinc with Homebrew and is only meant for the CI" >&2
    exit 1
fi

directory=$(mktemp -d)
trap 'rm -rf "$directory"' EXIT
if [ "$1" = commit ]; then
    archive=$directory/rclinc-$version.tar.gz
    git archive --prefix="rclinc-$version/" --output="$archive" HEAD
    scripts/update-formula.sh "v$version" "$archive"
    sed "s|^  url .*|  url \"file://$archive\"|" "$formula" > "$directory/rclinc.rb"
    git checkout -- "$formula"
else
    cp "$formula" "$directory/rclinc.rb"
fi
cat "$directory/rclinc.rb"

export HOMEBREW_NO_AUTO_UPDATE=1 HOMEBREW_NO_ANALYTICS=1 HOMEBREW_NO_INSTALL_CLEANUP=1
export HOMEBREW_NO_ENV_HINTS=1 HOMEBREW_NO_ASK=1
brew --version
brew tap-new --no-git "$tap"
formulae=$(brew --repository "$tap")/Formula
mkdir -p "$formulae"
cp "$directory/rclinc.rb" "$formulae/"

brew install "$tap/rclinc"
brew test "$tap/rclinc"
brew audit --strict --formula "$tap/rclinc"
said=$("$(brew --prefix "$tap/rclinc")/bin/rclinc" --version)
echo "$said"
# The lines after the first one name the protocols and the commit.
case ${said%%$'\n'*} in
    "rclinc $version" | "rclinc $version "*) echo "formula: ok" ;;
    *)
        echo "This is not version $version" >&2
        exit 1
        ;;
esac
