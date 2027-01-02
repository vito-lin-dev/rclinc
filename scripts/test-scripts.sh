#!/usr/bin/env bash
# Tests scripts/version.sh, scripts/update-formula.sh, scripts/test-formula.sh (only whether there
# is a version to install), scripts/publish.sh with scripts/release-notes.sh and
# scripts/check-apk.sh, the search for the commit, and the site with scripts/check-site.py in a
# copy, without the network.
set -euo pipefail
cd "$(dirname "$0")/.."

copy=$(mktemp -d)
trap 'rm -rf "$copy"' EXIT
cp -R scripts docs site Cargo.toml CHANGELOG.md "$copy"
for crate in rclinc-gui rclinc-mobile rclinc-shell; do
    mkdir -p "$copy/crates/$crate"
    cp "crates/$crate/Cargo.toml" "$copy/crates/$crate"
done
cp crates/rclinc-mobile/tauri.conf.json "$copy/crates/rclinc-mobile"
cp -R Formula "$copy"
mkdir -p "$copy/crates/rclinc-client"
rustc --edition 2024 crates/rclinc-client/build.rs -o "$copy/commit"
cd "$copy"
formula=Formula/rclinc.rb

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
phone=crates/rclinc-mobile/tauri.conf.json
cp "$phone" before
sed 's/"version": .*/"version": "9.9.9",/' before > "$phone"
! scripts/version.sh 2> /dev/null || fail "the app for Android may have another version"
mv before "$phone"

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
# Whether the version of the formula, which is v1.20.3 now, can be installed.
git init -q source
(
    cd source
    git -c user.name=test -c user.email=test@example.com -c commit.gpgsign=false \
        commit -q --allow-empty -m test
    git tag v1.20.3-rc.1
    git remote add origin .
    cp -R ../scripts . && cp -R ../Formula .
)
! source/scripts/test-formula.sh look > said 2>&1 || fail "a version without a tag is there"
grep -q 'installs v1.20.3, but there is no such tag' said || fail "no reason: $(cat said)"
git -C source tag v1.20.3
[ "$(source/scripts/test-formula.sh look)" = v1.20.3 ] || fail "the version is not found"
grep -v -e '^  url "' -e '^  sha256 "' <<< "$original" > source/Formula/rclinc.rb
! source/scripts/test-formula.sh look > said 2>&1 || fail "a formula without a version has one"
grep -q 'names no version yet' said || fail "no reason: $(cat said)"
! GITHUB_ACTIONS= source/scripts/test-formula.sh release > /dev/null 2>&1 ||
    fail "the formula can be installed outside of the CI"
rm -rf source said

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
while [ $# -gt 1 ]; do
    [ "$1" != --notes-file ] || cp "$2" notes
    shift
done
END
chmod +x fake/gh
# publish <tag>, as the CI does it
publish() {
    rm -f asked notes packages/SHA256SUMS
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
# What the page says, compared with the names that the other scripts give the files, and with the
# documents it leads to.
files="aarch64-apple-darwin.tar.gz linux.AppImage linux.deb mac-apple-silicon.dmg mac-intel.dmg \
windows-setup.exe x86_64-apple-darwin.tar.gz x86_64-pc-windows-msvc.zip \
x86_64-unknown-linux-gnu.tar.gz"
check_notes() {
    local tag=$1 name link path anchor
    # shellcheck disable=SC2086 # one line for each
    printf "rclinc-$version-%s\n" $files > expected
    grep -o 'rclinc-[0-9][A-Za-z0-9_.-]*' notes | sort > named
    diff expected named > /dev/null || fail "the notes of $tag name other files: $(cat named)"
    [ "$(grep -n -F "rclinc-$version-linux.AppImage" notes | cut -d : -f 1)" -lt \
        "$(grep -n -F "rclinc-$version-aarch64-apple-darwin" notes | cut -d : -f 1)" ] ||
        fail "the notes of $tag do not start with the app"
    grep -q 'Windows support is experimental' notes || fail "the notes of $tag promise Windows"
    grep -o '(https://[^)]*)' notes | tr -d '()' > links
    for link in CHANGELOG.md docs/INSTALL.md \
        docs/GUI.md#what-macos-says-about-an-app-that-is-not-signed \
        docs/GUI.md#what-windows-says-about-an-app-that-is-not-signed; do
        grep -q -F -x "https://github.com/owner/name/blob/$tag/$link" links ||
            fail "the notes of $tag have no link to $link"
    done
    while read -r link; do
        [ "$link" != https://github.com/owner/name/issues ] || continue
        path=${link#"https://github.com/owner/name/blob/$tag/"}
        [ "$path" != "$link" ] || fail "a link in the notes of $tag leads elsewhere: $link"
        [ -f "${path%%#*}" ] || fail "a link in the notes of $tag leads nowhere: $link"
        [ "$path" != "${path#*#}" ] || continue
        anchor=${path#*#}
        sed -n 's/^##* //p' "${path%%#*}" | tr 'A-Z ' 'a-z-' | tr -d '".,' |
            grep -q -F -x -e "$anchor" || fail "there is no section $anchor"
    done < links
}
check_notes "v$version"
! grep -q candidate notes || fail "a release is called a candidate"
publish "v$version-rc.1" || fail "a candidate cannot be published"
asked "v$version-rc.1" || fail "the candidate has another tag"
asked --prerelease || fail "a candidate is not marked as a pre-release"
check_notes "v$version-rc.1"
grep -q "^A candidate for $version, for testing" notes || fail "a candidate is not called one"
! publish "v$version-beta.1" || fail "a wrong tag is published"
[ ! -e asked ] || fail "a release with a wrong tag was created"
! PATH="$PWD/fake:$PATH" GITHUB_ACTIONS= scripts/publish.sh "v$version" packages 2> /dev/null ||
    fail "a release can be published outside of the CI"
[ ! -e asked ] || fail "a release was created outside of the CI"

# With an app for Android, and tools for it that say what these files say.
mkdir -p android/build-tools/36.0.0 android/build-tools/9.0.0
cat > android/build-tools/36.0.0/apksigner << 'END'
#!/bin/sh
for apk; do :; done
grep '^Signer' "$apk"
END
cat > android/build-tools/36.0.0/aapt2 << 'END'
#!/bin/sh
for apk; do :; done
grep -v '^Signer' "$apk"
END
chmod +x android/build-tools/36.0.0/*
export ANDROID_HOME=$PWD/android
app="package: name='io.github.vito_lin_dev.rclinc' versionCode='1' versionName='$version'"
signed="Signer #1 certificate DN: CN=somebody
Signer #1 certificate SHA-256 digest: 00"
apk=packages/rclinc-$version-android.apk
printf '%s\n' "$signed" "$app" > "$apk"
computers=$files
files="aarch64-apple-darwin.tar.gz android.apk ${files#* }"
publish "v$version" || fail "a release with an app for Android cannot be published"
asked "$apk" || fail "the release has no app for Android"
grep -q "  rclinc-$version-android.apk\$" packages/SHA256SUMS || fail "it has no checksum"
check_notes "v$version"
for words in 'Android 10 or later' 'does not come from Google Play' 'has not verified'; do
    grep -q "$words" notes || fail "the notes do not say '$words'"
done
# refused <what is wrong with the app for Android> [line...]
refused() {
    local what=$1
    shift
    printf '%s\n' "$@" > "$apk"
    ! publish "v$version" || fail "an app $what is published"
    [ ! -e asked ] || fail "a release with an app $what was created"
}
refused "without a signature" "$app"
refused "with the key for tests" "$signed" "Signer #1 certificate DN: C=US, O=Android, CN=Android Debug" "$app"
refused "for debugging" "$signed" "$app" application-debuggable
refused "of another version" "$signed" "${app/versionName=\'$version/versionName=\'9.9.9}"
refused "of somebody else" "$signed" "${app/io.github/com.example}"
rm packages/rclinc-9
printf '%s\n' "$signed" "$app" > "$apk"
! publish "v$version" || fail "an app for Android takes the place of another package"
echo 9 > packages/rclinc-9
mv "$apk" packages/rclinc-android-debug.apk
! publish "v$version" || fail "an APK with another name is published"
[ ! -e asked ] || fail "a release with another APK was created"
mv packages/rclinc-android-debug.apk packages/app-universal-debug.apk
! publish "v$version" || fail "the APK for tests is published"
rm packages/app-universal-debug.apk
files=$computers
publish "v$version" || fail "a release without an app for Android cannot be published"
check_notes "v$version"
! grep -q -i android notes || fail "the notes promise an app for Android"
unset ANDROID_HOME
# Without a key, nothing is built, and that is no mistake.
says=$(ANDROID_HOME=x NDK_HOME=x JAVA_HOME=x ANDROID_KEYSTORE= GITHUB_ACTIONS=true \
    scripts/package-android.sh) || fail "no key is a mistake"
grep -q '^::notice title=Android::No app' <<< "$says" || fail "nobody says that there is no key"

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

# The site, and whether mistakes in it are found.
scripts/check-site.py > /dev/null || fail "the site has mistakes"
cp -R site right
# wrong <what is wrong> <file> <old text> <new text>
wrong() {
    grep -q -F -e "$3" "right/$2" || fail "$2 has no '$3'"
    sed "s|$3|$4|" "right/$2" > "site/$2"
    ! scripts/check-site.py > /dev/null 2>&1 || fail "the site may have $1"
    cp "right/$2" "site/$2"
}
wrong "a picture of others" index.html 'src="images/en-recent.png"' 'src="https://example.org/a.png"'
wrong "a font of others" style.css ':root {' '@import "https://example.org/a.css"; :root {'
wrong "a script" zh-hant.html '</main>' '</main><script></script>'
wrong "links to other sites" index.html 'lin-dev/rclinc/issues' 'lin-dev/rclincs/issues'
wrong "links to missing documents" index.html 'main/docs/GUI.md"' 'main/docs/GUIDE.md"'
wrong "links to missing sections" index.html 'GUI.md#installing' 'GUI.md#install'
wrong "links to missing pages" zh-hant.html 'href="index.html"' 'href="en.html"'
wrong "elements without an end" index.html '</ol>' ''
wrong "pictures without a description" index.html 'alt="The app' 'title="The app'
wrong "languages that differ" zh-hant.html '</h1>' '</h1><p>x</p>'
wrong "no rule for the browser" index.html "default-src 'none'" "default-src 'self'"
scripts/check-site.py > /dev/null || fail "the site has not been restored"

if command -v ruby > /dev/null; then
    ruby -c "$formula" > /dev/null || fail "the formula is no valid Ruby"
fi
echo "scripts: ok"
