#!/usr/bin/env bash
# Lets a released version of rclinc write a data directory for the tests of upgrades:
#
#     scripts/make-state-fixture.sh <program> <directory>
#
# <program> has to be built from that version, for example with `git worktree add` and
# `cargo build`. The result is a group with two members and one revoked device. All
# commands work on files in a temporary directory: no daemon, network or clipboard.
set -euo pipefail

program=$1
target=$2
work=$(mktemp -d "${TMPDIR:-/tmp}/rclinc-fixture.XXXXXX")
trap 'rm -rf "$work"' EXIT
run() { "$program" --data-dir "$work/$1" "${@:2}"; }

kept=$(run kept id)
revoked=$(run revoked id)
run device init --name first
run device peers add "$kept" --name second
run device peers add "$revoked" --name third
run device clear
run device revoke "$revoked"
# Later versions know more. Older ones do not have these commands.
if run device peers set-addr "$kept" 192.0.2.7:7420 2> /dev/null; then
    run device pause 2> /dev/null || true
fi

mkdir -p "$target"
cp "$work/device/state" "$target/state"
cp "$work/device/identity.key" "$target/test-key"
printf '%s\n' "$revoked" > "$target/revoked"
run device peers > "$target/peers"
