#!/usr/bin/env bash
# Type-checks the platform-specific code, and what the graphical interface shows, for the
# systems it cannot run on here.
# This proves that it compiles, not that it works.
set -euo pipefail
cd "$(dirname "$0")/.."

for target in x86_64-unknown-linux-gnu x86_64-pc-windows-gnu; do
    echo "== $target"
    cargo clippy -p rclinc-clipboard --target "$target" -- -D warnings
    cargo check -p rclinc-clipboard --target "$target"
    cargo clippy -p rclinc-ui-model --target "$target" -- -D warnings
done
