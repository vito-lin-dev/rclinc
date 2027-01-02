#!/usr/bin/env bash
# All checks of the graphical interface. The last one opens a window for a moment, with
# made-up content and a temporary data directory.
set -euo pipefail
cd "$(dirname "$0")/../crates/rclinc-gui"

echo "== format"
cargo fmt --all -- --check
echo "== lints"
cargo clippy --workspace --all-targets --locked -- -D warnings
echo "== tests, and what can be checked about the security without a window"
cargo test --workspace --locked
echo "== the interface together with the real background service"
(cd ../.. && cargo build -p rclinc-daemon --locked)
cargo test --locked --test driver -- --ignored the_interface
echo "== self-test in a real window"
cargo test --locked --test window -- --ignored --nocapture
