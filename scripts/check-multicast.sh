#!/usr/bin/env bash
# Tests in which devices find each other through mDNS. They need a network that
# passes multicast, which many CI machines lack, so scripts/check.sh leaves
# them out. All connections stay on loopback, and no clipboard is touched.
set -euo pipefail
cd "$(dirname "$0")/.."

RCLINC_MULTICAST=1 cargo test -p rclinc-daemon --test local_network --test program -- --ignored
# The interface runs the `rclinc` that this builds.
cargo build -p rclinc-daemon --locked
cd crates/rclinc-gui
RCLINC_MULTICAST=1 cargo test --locked --test driver -- --ignored the_interface_finds
