#!/usr/bin/env bash
# Prints what the page of a release says: which file is for which system, and what to expect.
# The links lead to the documents as they were at the tag, so they fit even if those change.
# GitHub shows every line break on that page, so each paragraph is one line.
#
# Usage: GITHUB_REPOSITORY=<owner>/<name> scripts/release-notes.sh <tag>
set -euo pipefail
cd "$(dirname "$0")/.."

tag=${1:?usage: scripts/release-notes.sh <tag>}
version=$(scripts/version.sh "$tag")
docs=https://github.com/${GITHUB_REPOSITORY:?}/blob/$tag

cat << END
## Which file do I need?

**The app**, with a window. It contains the command line as well:

| System | File |
| --- | --- |
| macOS 12 or later, Apple silicon | \`rclinc-$version-mac-apple-silicon.dmg\` |
| macOS 12 or later, Intel | \`rclinc-$version-mac-intel.dmg\` |
| Windows 10 or 11, **experimental** | \`rclinc-$version-windows-setup.exe\` |
| Debian 12, Ubuntu 22.04 or later | \`rclinc-$version-linux.deb\` |
| Other Linux | \`rclinc-$version-linux.AppImage\` |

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
- Use the same version on all your devices. Images need 0.2.0 or later on both sides.
- **On GNOME with Wayland, log out and in again after an update.** Until then, the old extension keeps running, and it may only share texts.

[What is new]($docs/CHANGELOG.md) · [Installing the app]($docs/docs/GUI.md#installing) · [Installing the command line]($docs/docs/INSTALL.md)
END
