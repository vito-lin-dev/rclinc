#!/usr/bin/env bash
# Tests scripts/version.sh, scripts/update-formula.sh and the search for the commit in a copy,
# without the network.
set -euo pipefail
cd "$(dirname "$0")/.."

copy=$(mktemp -d)
trap 'rm -rf "$copy"' EXIT
mkdir -p "$copy/packaging"
cp -R scripts Cargo.toml "$copy"
mkdir -p "$copy/crates/rclinc-gui"
cp crates/rclinc-gui/Cargo.toml "$copy/crates/rclinc-gui"
cp -R packaging/homebrew "$copy/packaging"
mkdir -p "$copy/crates/rclinc-client"
rustc --edition 2024 crates/rclinc-client/build.rs -o "$copy/commit"
cd "$copy"
formula=packaging/homebrew/rclinc.rb

fail() {
    echo "FAILED: $1" >&2
    exit 1
}
# Checksums of all files except the formula.
others() {
    find . -type f ! -path "./$formula" -exec shasum -a 256 {} + | sort
}
expect() {
    [ "$(grep -c -F -x "$1" "$formula")" = 1 ] || fail "not there exactly once: $1"
}

version=$(scripts/version.sh)
[ "$(scripts/version.sh "v$version")" = "$version" ] || fail "the right tag is refused"
for tag in "$version" "v$version.1" "v9$version" ""; do
    ! scripts/version.sh "$tag" 2> /dev/null || fail "the tag '$tag' is accepted"
done

# As Windows may check it out.
sed "s/\$/$(printf '\r')/" Cargo.toml > crlf && mv crlf Cargo.toml
[ "$(scripts/version.sh "v$version")" = "$version" ] || fail "line ends of Windows matter"

gui=crates/rclinc-gui/Cargo.toml
cp "$gui" before
sed 's/^version = .*/version = "9.9.9"/' before > "$gui"
! scripts/version.sh 2> /dev/null || fail "the interface may have another version"
mv before "$gui"

original=$(cat "$formula")
# shasum of these five bytes is known.
printf hello > archive
hello=2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824
before=$(others)
for tag in v0.1.0 v1.20.3; do
    # The second round replaces the lines of the first.
    scripts/update-formula.sh "$tag" archive > /dev/null
    expect "  url \"https://github.com/vito-lin-dev/rclinc/archive/refs/tags/$tag.tar.gz\""
    expect "  sha256 \"$hello\""
    [ "$(grep -c '^  url ' "$formula")" = 1 ] || fail "more than one url"
    rest=$(grep -v -e '^  url "' -e '^  sha256 "' "$formula")
    [ "$rest" = "$(grep -v -e '^  url "' -e '^  sha256 "' <<< "$original")" ] ||
        fail "another line of the formula has changed"
done
[ "$(others)" = "$before" ] || fail "another file has changed"

updated=$(cat "$formula")
for tag in main v1 'v1.0.0"' v1.0.0-rc1; do
    ! scripts/update-formula.sh "$tag" archive 2> /dev/null || fail "$tag is accepted"
done
! scripts/update-formula.sh v2.0.0 missing 2> /dev/null || fail "a missing archive is accepted"
[ "$(cat "$formula")" = "$updated" ] || fail "a failed update has changed the formula"

# What the build script says about the commit. It must never fail.
commit() {
    CARGO_MANIFEST_DIR=$PWD/crates/rclinc-client CARGO_PKG_VERSION=1.2.3 PATH=${1:-$PATH} \
        ./commit | sed -n 's/^cargo::rustc-env=RCLINC_[A-Z]*=//p' | paste -s -d '|' -
}
[ "$(commit)" = '1.2.3|unknown' ] || fail "a commit without a repository"
git init -q .
[ "$(commit)" = '1.2.3|unknown' ] || fail "a commit in a repository without any"
git -c user.name=test -c user.email=test@example.com -c commit.gpgsign=false \
    commit -q --allow-empty -m test
head=$(git rev-parse HEAD | cut -c 1-7)
[ "$(commit)" = "1.2.3 ($head)|$head" ] || fail "the commit is not found"
[ "$(commit "$copy/nowhere")" = '1.2.3|unknown' ] || fail "a commit without git"
# An unpacked archive in the repository of something else.
mkdir -p other/crates/rclinc-client
[ "$(cd other && cp ../commit . && commit)" = '1.2.3|unknown' ] ||
    fail "the commit of another repository"

if command -v ruby > /dev/null; then
    ruby -c "$formula" > /dev/null || fail "the formula is no valid Ruby"
fi
echo "scripts: ok"
