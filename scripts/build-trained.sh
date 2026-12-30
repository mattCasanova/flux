#!/usr/bin/env bash
# Builds a Flux the compiler has been shown at work, in three steps:
#   1. a Flux that counts how often each branch and each call runs;
#   2. that Flux run on output of the kinds a terminal reads, which
#      leaves the counts behind as it ends;
#   3. Flux again, built with the counts: the code that ran hot laid
#      side by side, the likely side of each branch the straight one.
# No source changes and the program does the same thing. What
# `cargo build --release` makes is not touched: this builds into
# folders of its own, and the Flux it makes is
#   target/trained/flux
#
# The counts fit the source they were made from, so they are made
# anew each time and kept nowhere. Step 2 opens a window for about
# half a minute, so it runs where a person is logged in. It needs
# `rustup component add llvm-tools`.
#
#   scripts/build-trained.sh [--if-changed]
#
# With `--if-changed` it builds only where the source is not what the
# trained Flux there was built from: `run-trained.sh` asks it so.
set -euo pipefail

trained_within_seconds=180

cd "$(git rev-parse --show-toplevel)"

# What the source is now: the commit, and whatever is changed and not
# committed. A new file not yet added counts by its name alone.
built_from=target/trained/built-from
source_now=$({
    git rev-parse HEAD
    git status --porcelain
    git diff HEAD
} | shasum | cut -d' ' -f1)
case ${1:-} in
    "") ;;
    --if-changed)
        if [ -x target/trained/flux ] && [ "$(cat "$built_from" 2>/dev/null)" = "$source_now" ]; then
            exit 0
        fi
        ;;
    *)
        echo "build-trained: \`$1\` is not a way to run it (--if-changed, or nothing)" >&2
        exit 2
        ;;
esac

source scripts/perf-common.sh

host=$(rustc -vV | sed -n 's/^host: //p')
merge=$(rustc --print sysroot)/lib/rustlib/$host/bin/llvm-profdata
[ -x "$merge" ] || fail "no llvm-profdata: rustup component add llvm-tools"
counting=$PWD/target/trained-counting
counts=$counting/counts
vtebench=${VTEBENCH:-$HOME/src/vtebench}

# A host named, so that the flags reach Flux and what it is made of,
# and not the programs that only run while it is built. The C in Flux
# (mimalloc) is built as it ever is: cargo's `cc` hands these flags on
# to the system's clang, whose counts are not the Rust compiler's, and
# a Flux with both kinds in it falls over as it starts.
#
# Both steps optimize across crates as they link (thin LTO), which
# the plain release build does not: there it makes a build after one
# small change take 16 seconds where it took 3, and here the whole
# build is made anew each time anyway. The same in both steps, or the
# counts of the one do not fit the code of the other.
build() {
    local flags=$1 c_flags=$2 into=$3
    CARGO_PROFILE_RELEASE_LTO=thin CFLAGS=$c_flags RUSTFLAGS=$flags \
        cargo build --release --locked --bin flux --target "$host" --target-dir "$into"
}

# What the counting Flux reads: the floods the perf scripts time, and
# output of the kinds a day's work prints (a history with its changes
# in color, source, listings, a file as hex, one long line, letters
# of other alphabets, a screen drawn over in place). Then it ends, and
# Flux ends with its shell.
training() {
    local floods=$work/floods repo=$PWD
    mkdir -p "$floods"
    scripts/perf-floods.sh "$floods"
    cat >"$work/training.sh" <<EOF
#!/bin/sh
sleep 2
cd "$repo"
git --no-pager log -p -n 300 --color=always
cat crates/*/src/*.rs
ls -lR /usr/share | head -n 100000
xxd /bin/zsh
cat /usr/share/dict/words
tr '\n' ' ' <Cargo.lock
echo
perl -e 'for (1 .. 20000) { print "日本語のテキスト 한국어 Ελληνικά ✓ é ñ — 😀 │ ├── └── \$_\n" }'
perl -e '\$| = 1; for my \$frame (1 .. 400) { print "\e[H"; for my \$row (1 .. 40) { printf "\e[%d;1H\e[%dm%-100s\e[0m\e[K", \$row, 31 + (\$row + \$frame) % 7, "row \$row of frame \$frame " x 4 } } print "\e[2J\e[H"'
perl -e '\$| = 1; print "\e[5;30r"; for (1 .. 20000) { print "\e[30;1Hin a part of the screen that scrolls \$_\n" } print "\e[r\e[2J\e[H"'
for flood in short-lines colored long-lines; do cat "$floods/\$flood"; done
[ ! -x "$vtebench/target/release/vtebench" ] ||
    "$vtebench/target/release/vtebench" --silent --max-secs 1 --benchmarks "$vtebench/benchmarks" --dat /dev/null
sleep 1
EOF
    chmod +x "$work/training.sh"
}

build "-Cprofile-generate=$counts" -fno-profile-generate "$counting"
rm -rf "$counts"
training
wake_screen
check_screen
# shellcheck disable=SC2034  # `start` runs it
flux=$counting/$host/release/flux
start "$work/training.sh" "$work/run"
waited=0
while kill -0 "$watched" 2>/dev/null; do
    waited=$((waited + 1))
    [ "$waited" -lt "$trained_within_seconds" ] || fail "the counting Flux did not end in $trained_within_seconds seconds"
    sleep 1
done
watched=
[ -n "$(ls "$counts" 2>/dev/null)" ] || fail "the counting Flux left no counts in $counts"

# Under a name of its own each time: cargo builds again where a flag
# has changed, and would not for new counts under an old name.
"$merge" merge -o "$work/counts.profdata" "$counts"
build "-Cprofile-use=$work/counts.profdata" -fno-profile-use target/trained
cp "target/trained/$host/release/flux" target/trained/flux
echo "$source_now" >"$built_from"
echo "trained: target/trained/flux"
