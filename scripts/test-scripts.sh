#!/usr/bin/env bash
# Tests scripts/version.sh, scripts/update-formula.sh, scripts/publish.sh and the search for
# the commit in a copy, without the network.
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
for tag in "v$version-rc.1" "v$version-rc.12"; do
    [ "$(scripts/version.sh "$tag")" = "$version" ] || fail "the candidate $tag is refused"
done
for tag in "$version" "v$version.1" "v9$version" "" "v$version-rc1" "v$version-rc." \
    "v$version-rc.0" "v$version-rc.01" "v$version-rc.1.2" "v$version-beta.1" "v9$version-rc.1" \
    "v$version-rc.1 " "$version-rc.1"; do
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
for tag in main v1 'v1.0.0"' v1.0.0-rc1 v1.0.0-rc.1; do
    ! scripts/update-formula.sh "$tag" archive 2> /dev/null || fail "$tag is accepted"
done
! scripts/update-formula.sh v2.0.0 missing 2> /dev/null || fail "a missing archive is accepted"
[ "$(cat "$formula")" = "$updated" ] || fail "a failed update has changed the formula"

# Publishing, with a `gh` that only writes down what it was asked for.
mkdir fake packages
cat > fake/gh << 'END'
#!/bin/sh
printf '%s\n' "$@" > asked
END
chmod +x fake/gh
# publish <tag>, as the CI does it
publish() {
    rm -f asked packages/SHA256SUMS
    PATH="$PWD/fake:$PATH" GITHUB_ACTIONS=true GITHUB_REPOSITORY=owner/name \
        scripts/publish.sh "$1" packages > /dev/null 2>&1
}
asked() {
    [ -f asked ] && grep -q -F -x -e "$1" asked
}
for number in 1 2 3 4 5 6 7 8; do echo "$number" > "packages/rclinc-$number"; done
! publish "v$version" || fail "a release with a missing package"
[ ! -e asked ] || fail "a release with a missing package was created"
echo 9 > packages/rclinc-9
publish "v$version" || fail "a release cannot be published"
for word in create "v$version" --verify-tag owner/name packages/SHA256SUMS packages/rclinc-9; do
    asked "$word" || fail "the release has no $word"
done
! asked --prerelease || fail "a release is marked as a pre-release"
(cd packages && shasum -a 256 -c SHA256SUMS > /dev/null) || fail "the checksums are wrong"
publish "v$version-rc.1" || fail "a candidate cannot be published"
asked "v$version-rc.1" || fail "the candidate has another tag"
asked --prerelease || fail "a candidate is not marked as a pre-release"
! publish "v$version-beta.1" || fail "a wrong tag is published"
[ ! -e asked ] || fail "a release with a wrong tag was created"
! PATH="$PWD/fake:$PATH" GITHUB_ACTIONS= scripts/publish.sh "v$version" packages 2> /dev/null ||
    fail "a release can be published outside of the CI"
[ ! -e asked ] || fail "a release was created outside of the CI"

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
