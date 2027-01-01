#!/usr/bin/env bash
# Checks that this version of rclinc works together with a released one:
#
#     scripts/interop.sh <tag> [old|new]
#
# <tag> is the released version, such as v0.1.0. The word says which of the two founds the
# group: the old version or the new one, which is the source code here. Without it, both do,
# one after the other.
#
# Builds the old version in target/interop and leaves the working directory and the branch
# alone. The daemons use directories of their own, no clipboard, and nothing but 127.0.0.1.
#
# A released program can only show what it does with images if it has a clipboard. On a virtual
# screen, such as that of `xvfb-run`, RCLINC_OLD_CLIPBOARD=x11 gives it one. That replaces what is
# in that clipboard, so never do it on a screen in use.
set -euo pipefail
cd "$(dirname "$0")/.."

tag=${1:?usage: scripts/interop.sh <tag> [old|new]}
case ${2-} in
    '') founders='old new' ;;
    old | new) founders=$2 ;;
    *)
        echo "usage: scripts/interop.sh <tag> [old|new]" >&2
        exit 1
        ;;
esac
commit=$(git rev-parse --verify --quiet "refs/tags/$tag^{commit}") || {
    echo "there is no tag $tag here; \`git fetch origin tag $tag\` gets it" >&2
    exit 1
}

work=$(mktemp -d "${TMPDIR:-/tmp}/rclinc-interop.XXXXXX")
source=$PWD/target/interop/$tag
daemons=()
# Forgets the working tree of the old version. Older versions of git have no command for it, and
# `git worktree prune` could also forget those of somebody else.
remove_source() {
    local record
    if [ -f "$source/.git" ]; then
        record=$(sed -n 's/^gitdir: //p' "$source/.git")
        case $record in
            */worktrees/?*) rm -rf "$record" ;;
        esac
    fi
    rm -rf "$source"
}
tidy_up() {
    local status=$? process
    trap - EXIT INT TERM
    for process in ${daemons[@]+"${daemons[@]}"}; do
        kill "$process" 2> /dev/null || true
        wait "$process" 2> /dev/null || true
    done
    if [ "$status" != 0 ]; then
        for log in "$work"/*/*/daemon.err; do
            [ ! -s "$log" ] || { echo "--- ${log#"$work/"}" && tail -n 40 "$log"; } >&2
        done
    fi
    rm -rf "$work"
    remove_source
    exit "$status"
}
trap tidy_up EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

fail() {
    echo "FAILED: $1" >&2
    exit 1
}

echo "building $tag"
# What an interrupted run may have left behind.
remove_source
git worktree add --detach "$source" "$commit" > /dev/null 2>&1 ||
    fail "git cannot check out $tag in $source"
(cd "$source" && CARGO_TARGET_DIR=../build cargo build --quiet --locked -p rclinc-daemon --bin rclinc)
echo "building the version here"
cargo build --quiet --locked -p rclinc-daemon --bin rclinc
mkdir "$work/bin"
cp target/interop/build/debug/rclinc "$work/bin/old"
cp target/debug/rclinc "$work/bin/new"

# become <old|new> <argument>...: turns this shell into rclinc, so that it has the same number
become() {
    local version=$1 directory=$work/$round/$1
    shift
    exec env -u RCLINC_LOG -u RCLINC_LOG_DEPENDENCIES HOME="$directory" \
        "$work/bin/$version" --data-dir "$directory" "$@"
}

run() {
    (become "$@")
}

# eventually <what> <command>...: tries again until the command succeeds
eventually() {
    local what=$1 end=$((SECONDS + 60))
    shift
    until "$@"; do
        [ "$SECONDS" -lt "$end" ] || fail "$round: waited a minute for: $what"
        sleep 0.1
    done
}

# shows <old|new> <pattern> <argument>...: whether the output of a command has the pattern
shows() {
    local version=$1 pattern=$2 output
    shift 2
    output=$(run "$version" "$@" 2> /dev/null) || return 1
    grep -q -E -e "$pattern" <<< "$output"
}

start() {
    local directory=$work/$round/$1
    mkdir -p "$directory"
    # Without this file, the daemon would use the real clipboard.
    cat > "$directory/config.toml" <<- 'CONFIG'
		clipboard.backend = "none"
		notify.enabled = false
		discovery.mdns = false
		discovery.dns = false
		relay.mode = "disabled"
		network.bind = "127.0.0.1:0"
	CONFIG
    become "$1" daemon 2> "$directory/daemon.err" &
    daemons+=($!)
    eventually "the start of the $1 version" shows "$1" '"daemon_running":true' status --json
}

# send <from> <to> <text>
send() {
    printf '%s' "$3" | run "$1" push
    eventually "a text from the $1 version" shows "$2" "\"text\":\"$3\"" history --show --json
}

has_code() {
    grep -q 'pair join [0-9]' "$work/$round/code"
}

# no_complaints: neither version thinks that the other one has broken the protocol
no_complaints() {
    local version events
    local pattern='closed the connection|membership records|history item|version|pairing with'
    for version in old new; do
        events=$(run "$version" events --json)
        grep -q ' joined, introduced by ' <<< "$events" ||
            fail "$round: the $version version has no events: $events"
        ! grep -q -i -E -e "$pattern" <<< "$events" ||
            fail "$round: the $version version says $events"
    done
}

# try <founder> <newcomer>
try() {
    local founder=$1 newcomer=$2 address code window
    echo "the $founder version founds a group, the $newcomer version joins with a code"
    round=$founder-founds
    start old
    start new
    run "$founder" init --name "$founder" > /dev/null
    address=$(run "$founder" id --addr | head -n 1)

    become "$founder" pair start > "$work/$round/code" &
    window=$!
    daemons+=("$window")
    eventually "a code" has_code
    code=$(sed -n 's/.*pair join \([0-9]*\).*/\1/p' "$work/$round/code" | head -n 1)
    run "$newcomer" pair join "$code" --peer "$address" --name "$newcomer" > /dev/null ||
        fail "$round: the code is refused"
    wait "$window" || fail "$round: pairing failed"
    address=$(run "$newcomer" id --addr | head -n 1)
    run "$founder" peers set-addr "${address%@*}" "${address#*@}" > /dev/null
    for version in old new; do
        eventually "a connection" shows "$version" '"members":2.*"online":1,' status --json
    done

    echo "  texts in both directions"
    send old new 'from the old one'
    send new old 'from the new one'

    echo "  clear"
    run "$newcomer" clear > /dev/null
    for version in old new; do
        eventually "an empty history" shows "$version" '"history_length":0' status --json
    done

    echo "  revoke"
    run "$founder" revoke "${address%@*}" > /dev/null
    eventually "news of the revocation" shows "$newcomer" '"group":"revoked"' status --json
    eventually "a group of one" shows "$founder" '"members":1.*"online":0,' status --json
    no_complaints
}

round=
for founder in $founders; do
    if [ "$founder" = old ]; then try old new; else try new old; fi
done

# The program here has no simulated clipboard, so images need a test.
case $tag in
    v0.1.*)
        echo "images between two new versions, together with the old one"
        test=images_pass_by_an_older_version_without_disturbing_it
        ;;
    *)
        echo "images to and from the old version, whose clipboard is: ${RCLINC_OLD_CLIPBOARD:-none}"
        test=images_go_to_and_from_an_older_version_that_knows_them
        ;;
esac
RCLINC_OLD_PROGRAM=$work/bin/old cargo test --quiet --locked -p rclinc-daemon --test interop \
    -- --ignored --exact "$test" ||
    fail "images"
echo "interop with $tag: ok"
