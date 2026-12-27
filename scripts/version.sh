#!/usr/bin/env bash
# Prints the version of the workspace. With a tag, fails unless it is `v<version>`.
#
# Usage: scripts/version.sh [tag]
set -euo pipefail
cd "$(dirname "$0")/.."

version=$(sed -n '/^\[workspace\.package\]/,/^\[/s/^version = "\([^"]*\)".*/\1/p' Cargo.toml)
if [ -z "$version" ]; then
    echo "Cargo.toml names no version" >&2
    exit 1
fi
# The graphical interface is a workspace of its own.
gui=$(sed -n '/^\[package\]/,/^\[/s/^version = "\([^"]*\)".*/\1/p' crates/rclinc-gui/Cargo.toml)
if [ "$gui" != "$version" ]; then
    echo "the version is $version, but crates/rclinc-gui/Cargo.toml says $gui" >&2
    exit 1
fi
if [ $# -gt 0 ] && [ "$1" != "v$version" ]; then
    echo "the tag is $1, but the version is $version: expected v$version" >&2
    exit 1
fi
echo "$version"
