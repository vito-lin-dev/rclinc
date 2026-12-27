#!/usr/bin/env bash
# Installs what scripts/package-gui.sh has made for one system, and tries it.
#
# Usage: scripts/test-package-gui.sh <target>
#
# Only for computers without a user, because it installs programs.
set -euo pipefail
cd "$(dirname "$0")/.."

target=${1:?usage: scripts/test-package-gui.sh <target>}
if [ "${GITHUB_ACTIONS:-}" != true ]; then
    echo "this installs programs, so it only runs on the CI" >&2
    exit 1
fi
version=$(scripts/version.sh)
commit=$(git rev-parse HEAD | cut -c 1-7)
package=$PWD/target/package
work=$(mktemp -d)

# try <directory> <main program>: everything is there, and the interface shows its pages.
try() {
    local says
    says=$("$1/rclinc" --version | head -n 1 | tr -d '\r')
    echo "$1: $says"
    [ "$says" = "rclinc $version" ]
    "$1/rclinc" --version | tr -d '\r' | grep -x "commit $commit"
    [ "$("$2" --version | tr -d '\r')" = "rclinc-gui $version ($commit)" ]
    # Everything that the web view wants to keep goes there as well.
    local home
    home=$(mktemp -d)
    HOME=$home CFFIXED_USER_HOME=$home "$2" --self-test --data-dir "$home/data"
}

case $target in
    *apple*)
        image=$(ls "$package"/*.dmg)
        hdiutil attach "$image" -nobrowse -readonly -mountpoint "$work/image"
        ls -la "$work/image"
        [ -L "$work/image/Applications" ]
        cp -R "$work/image/rclinc.app" "$work"
        hdiutil detach "$work/image"
        codesign --verify --deep --strict --verbose=2 "$work/rclinc.app"
        codesign --display --verbose=2 "$work/rclinc.app"
        programs=$work/rclinc.app/Contents/MacOS
        ls -l "$programs"
        try "$programs" "$programs/rclinc-gui"
        ;;
    *linux*)
        deb=$(ls "$package"/*.deb)
        dpkg-deb --info "$deb"
        dpkg-deb --contents "$deb"
        # With apt, because it also finds out whether the dependencies are right.
        sudo apt-get install --yes "$deb"
        test -f /usr/share/gnome-shell/extensions/rclinc@localhost/extension.js
        try /usr/bin /usr/bin/rclinc-gui
        sudo apt-get remove --yes rclinc
        [ ! -e /usr/bin/rclinc ]

        cp "$package"/*.AppImage "$work/rclinc.AppImage"
        chmod +x "$work/rclinc.AppImage"
        (cd "$work" && ./rclinc.AppImage --appimage-extract > /dev/null)
        try "$work/squashfs-root/usr/bin" "$work/squashfs-root/AppRun"
        ;;
    *windows*)
        powershell -NoProfile -File scripts/windows/test-installer.ps1 \
            "$(cygpath -w "$(ls "$package"/*-setup.exe)")" "$version"
        ;;
esac
rm -rf "$work"
echo "$target: the installer works"
