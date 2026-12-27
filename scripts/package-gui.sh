#!/usr/bin/env bash
# Builds the installers of the graphical interface for one system.
#
# Usage: scripts/package-gui.sh <target>, for example aarch64-apple-darwin
#
# The installers end up in target/package. Each contains the interface and the command line,
# both built from what is checked out. Needs `cargo install tauri-cli`; NSIS and the tools
# for AppImages are downloaded by it.
#
# With certificates in the variables that docs/RELEASING.md lists, the installers are signed,
# and those for macOS are sent to Apple. Without, they are not, and this says so.
set -euo pipefail
cd "$(dirname "$0")/.."

target=${1:?usage: scripts/package-gui.sh <target>}
version=$(scripts/version.sh)
root=$PWD
gui=crates/rclinc-gui
built=${CARGO_TARGET_DIR:-target}/$target/release
package=$root/target/package
# Otherwise Tauri arranges the window of the disk image with the Finder.
export CI=true

says() {
    echo "$1"
    # Also at the top of the run on GitHub.
    [ -z "${GITHUB_ACTIONS:-}" ] || echo "::notice title=Signature::$1"
}

# Secrets that are not set arrive as empty variables, which is not the same for Tauri.
for name in APPLE_CERTIFICATE APPLE_CERTIFICATE_PASSWORD APPLE_SIGNING_IDENTITY \
    APPLE_ID APPLE_PASSWORD APPLE_TEAM_ID WINDOWS_CERTIFICATE WINDOWS_CERTIFICATE_PASSWORD; do
    [ -n "${!name:-}" ] || unset "$name"
done

case $target in
    *windows*) system=windows bundles=nsis end=.exe ;;
    *linux*) system=linux bundles=deb,appimage end= ;;
    *) system=macos bundles=dmg end= ;;
esac
options=(--config bundle/common.json --config "bundle/$system.json")

signed=no
mkdir -p "$gui/binaries"
if [ "$system" = macos ]; then
    if [ -n "${APPLE_CERTIFICATE:-}${APPLE_SIGNING_IDENTITY:-}" ]; then
        signed=yes
        # Tauri only warns if some of them are missing.
        case ${APPLE_ID:+a}${APPLE_PASSWORD:+b}${APPLE_TEAM_ID:+c} in
            abc) ;;
            '') says "$target: signed, but not notarized, because APPLE_ID is not set" ;;
            *)
                echo "APPLE_ID, APPLE_PASSWORD and APPLE_TEAM_ID are only of use together" >&2
                exit 1
                ;;
        esac
    else
        # Computers with Apple silicon refuse to run an app without any signature. This one
        # needs no certificate and proves nothing.
        export APPLE_SIGNING_IDENTITY=-
        # Apple only looks at what a certificate has signed.
        unset APPLE_ID APPLE_PASSWORD APPLE_TEAM_ID
    fi
elif [ "$system" = windows ] && [ -n "${WINDOWS_CERTIFICATE:-}" ]; then
    signed=yes
    # Also removes the file with the key again.
    thumbprint=$(powershell -NoProfile -File scripts/windows/import-certificate.ps1 | tr -d '\r')
    # In a file, because the shell on Windows may change quotation marks in arguments.
    cat > "$gui/binaries/signing.json" << END
{"bundle": {"windows": {
    "certificateThumbprint": "$thumbprint",
    "digestAlgorithm": "sha256",
    "timestampUrl": "http://timestamp.digicert.com"
}}}
END
    options+=(--config binaries/signing.json)
fi

cargo build --release --locked --package rclinc-daemon --target "$target"
cp "$built/rclinc$end" "$gui/binaries/rclinc-$target$end"
if [ "$system" = windows ]; then
    cp "$built/rclinc-background$end" "$gui/binaries/rclinc-background-$target$end"
fi

# In a directory that iCloud keeps, signing fails: set CARGO_TARGET_DIR to another one then.
bundle=${CARGO_TARGET_DIR:-$gui/target}/$target/release/bundle
rm -rf "$bundle"
(cd "$gui" && cargo tauri build --target "$target" --no-bundle "${options[@]}" -- --locked)

# macOS sometimes keeps the new disk image busy for longer than Tauri waits. Then it only helps
# to pack once more. Other systems do not need this, and a real mistake should show at once.
attempts=1
[ "$system" != macos ] || attempts=3
until (cd "$gui" && cargo tauri bundle --target "$target" --bundles "$bundles" "${options[@]}"); do
    attempts=$((attempts - 1))
    [ "$attempts" -gt 0 ] || exit 1
    echo "packing failed, trying again" >&2
    sleep 10
    rm -rf "$bundle"
done

mkdir -p "$package"
name=rclinc-$version
case $target in
    aarch64-apple-darwin) mv "$bundle"/dmg/*.dmg "$package/$name-mac-apple-silicon.dmg" ;;
    x86_64-apple-darwin) mv "$bundle"/dmg/*.dmg "$package/$name-mac-intel.dmg" ;;
    *windows*) mv "$bundle"/nsis/*.exe "$package/$name-windows-setup.exe" ;;
    *linux*)
        mv "$bundle"/deb/*.deb "$package/$name-linux.deb"
        mv "$bundle"/appimage/*.AppImage "$package/$name-linux.AppImage"
        ;;
esac
case $signed:$system in
    yes:*) says "$target: signed with the certificate of the owner" ;;
    no:linux) says "$target: not signed, which is usual for these packages" ;;
    no:macos) says "$target: NOT SIGNED (未簽章), because there is no certificate. macOS will refuse to open it at first; see docs/INSTALL.md" ;;
    no:*) says "$target: NOT SIGNED (未簽章), because there is no certificate. Windows will warn about it; see docs/INSTALL.md" ;;
esac
ls -l "$package"
