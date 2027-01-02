#!/usr/bin/env bash
# Prints what the page of a release says: which file is for which system, and what to expect.
# The links lead to the documents as they were at the tag, so they fit even if those change.
# GitHub shows every line break on that page, so each paragraph is one line.
#
# With "android", the release has an app for Android.
#
# Usage: GITHUB_REPOSITORY=<owner>/<name> scripts/release-notes.sh <tag> [android]
set -euo pipefail
cd "$(dirname "$0")/.."

tag=${1:?usage: scripts/release-notes.sh <tag> [android]}
version=$(scripts/version.sh "$tag")
docs=https://github.com/${GITHUB_REPOSITORY:?}/blob/$tag
android_file=
android_notes=
if [ "${2:-}" = android ]; then
    android_file="| Android 10 or later, phones and tablets, **new** | \`rclinc-$version-android.apk\` |
"
    android_notes="- **Android asks whether you trust the source** of the app, because it does not come from Google Play. Open the file on the phone, and allow your browser or file manager to install apps when Android asks. Play Protect may warn as well. Here is every step: [Android]($docs/docs/ANDROID.md#installing).
- **Android may refuse apps of developers whom Google has not verified.** That started on 30 September 2026 in Brazil, Indonesia, Singapore and Thailand, and other countries follow in 2027. rclinc is not registered. Android then has a longer way to install it, with a wait of one day: [what you can do]($docs/docs/ANDROID.md#when-android-refuses-to-install-it).
- **On Android, you send a copy yourself**, with the share menu, the button in rclinc or a tile. Android lets no app notice what you copy elsewhere. What comes from your other devices is in the clipboard as soon as rclinc is open: [how it works]($docs/docs/ANDROID.md#sending).
"
fi

cat << END
## Which file do I need?

**The app**, with a window. On computers, it contains the command line as well:

| System | File |
| --- | --- |
| macOS 12 or later, Apple silicon | \`rclinc-$version-mac-apple-silicon.dmg\` |
| macOS 12 or later, Intel | \`rclinc-$version-mac-intel.dmg\` |
| Windows 10 or 11, **experimental** | \`rclinc-$version-windows-setup.exe\` |
| Debian 12, Ubuntu 22.04 or later | \`rclinc-$version-linux.deb\` |
| Other Linux | \`rclinc-$version-linux.AppImage\` |
$android_file
**Only the command line**, for a terminal:

| System | File |
| --- | --- |
| macOS, Apple silicon | \`rclinc-$version-aarch64-apple-darwin.tar.gz\` |
| macOS, Intel | \`rclinc-$version-x86_64-apple-darwin.tar.gz\` |
| Linux, x86-64 | \`rclinc-$version-x86_64-unknown-linux-gnu.tar.gz\` |
| Windows, x86-64 | \`rclinc-$version-x86_64-pc-windows-msvc.zip\` |

\`SHA256SUMS\` has the checksums of all of them.

## Before you install

- **macOS and Windows will warn you**, because rclinc is not signed. Here is what you see and how to go on: [macOS]($docs/docs/GUI.md#what-macos-says-about-an-app-that-is-not-signed), [Windows]($docs/docs/GUI.md#what-windows-says-about-an-app-that-is-not-signed). On a Mac, choose Done in the warning, not Move to Trash.
- **Windows support is experimental.** It has only been tried in a virtual machine, never on a physical computer. Please [report problems](https://github.com/$GITHUB_REPOSITORY/issues).
$android_notes- Use the same version on all your devices. Images need 0.2.0 or later on both sides.
- **On GNOME with Wayland, log out and in again after an update.** Until then, the old extension keeps running, and it may only share texts.

[What is new]($docs/CHANGELOG.md) · [Installing the app]($docs/docs/GUI.md#installing) · [Installing the command line]($docs/docs/INSTALL.md)
END
