#!/usr/bin/env bash
# The night's run, on a machine that sits logged in with nobody at it:
# Flux at origin's head, measured by each of the perf scripts, and the
# rows committed where the other machine reads them. launchd starts it
# (`~/workspace/flux/plans/perf/perf-nightly-mac-mini.md`), and what it says
# is the job's log.
#
# A night is all of its rows or none: each script writes to a file of
# the night's own, and those are added to the kept files only once
# every script has ended well. A row that looks good and is false is
# worse than a night with none, so it stops, and says why, wherever
# the numbers would not be Flux's alone.
set -euo pipefail

# What would share the machine's cores with Flux and slow it.
busy="cargo rustc xcodebuild"
# The tests perf-reads.sh writes, in the order of the columns kept.
reads="grid short-lines colored long-lines line-writes vtebench-dense_cells vtebench-medium_cells \
vtebench-scrolling vtebench-scrolling_bottom_region vtebench-scrolling_bottom_small_region \
vtebench-scrolling_fullscreen vtebench-scrolling_top_region vtebench-scrolling_top_small_region \
vtebench-sync_medium_cells vtebench-unicode after-MB"

cd "$(dirname "$0")/.."
workspace=$HOME/workspace
kept=$workspace/flux/perf
machine=$(hostname -s)
night=$(mktemp -d)
# The files a night adds rows to.
rows="$machine.csv $machine-scenes.csv $machine-reads.csv $machine-frames.csv"
trap 'rm -rf "$night"' EXIT

say() {
    echo "$(date +%Y-%m-%dT%H:%M:%S) perf-nightly: $*"
}
fail() {
    say "$*, so no row is kept tonight" >&2
    exit 1
}

# The rows of the night's file go under those kept before, which must
# be rows of the same columns: a file whose columns have changed is
# moved aside by hand, and never added to as if they had not. Every
# file is looked at before any is added to.
fits() {
    local from=$night/$1 to=$kept/$1
    [ -s "$from" ] || fail "$1 has no row"
    [ ! -s "$to" ] || [ "$(head -1 "$from")" = "$(head -1 "$to")" ] ||
        fail "the columns of $to are not tonight's"
}
keep() {
    local from=$night/$1 to=$kept/$1
    if [ -s "$to" ]; then
        tail -n +2 "$from" >>"$to"
    else
        cp "$from" "$to"
    fi
}

# A row a terminal, of what perf-compare.sh left a file a terminal.
reads_rows() {
    local commit=$1 file name test value row
    {
        printf 'date,flux_commit,machine,terminal'
        for test in $reads; do
            printf ',%s' "$(echo "${test#vtebench-}" | tr 'A-Z-' 'a-z_')"
        done
        echo
        for file in "$night"/reads/*.txt; do
            name=$(basename "$file" .txt)
            row="$(date +%Y-%m-%dT%H:%M:%S),$commit,$machine,$name"
            for test in $reads; do
                value=$(awk -v test="$test" '$1 == test { print $2 }' "$file")
                [ -n "$value" ] || fail "$name has no time for $test"
                row+=",$value"
            done
            echo "$row"
        done
    } >"$night/$machine-reads.csv"
}

# A row a flood, of the lines perf-frames.sh printed.
frames_rows() {
    local commit=$1
    {
        echo 'date,flux_commit,machine,flood,read_ms,frames,longest_gap_ms,last_frame_ms'
        awk -v before="$(date +%Y-%m-%dT%H:%M:%S),$commit,$machine" \
            '{ print before "," $1 "," $3 "," $5 "," $7 "," $9 }' "$night/frames.txt"
    } >"$night/$machine-frames.csv"
}

say "begins"
(caffeinate -dims -w $$ >/dev/null 2>&1 &)

[ "$(git branch --show-current)" = master ] || fail "the checkout is not on master"
[ -z "$(git status --porcelain)" ] || fail "the checkout has work that is not committed"
for name in $busy; do
    ! pgrep -x "$name" >/dev/null || fail "$name is running here"
done
git fetch --quiet origin || fail "origin could not be fetched"
git merge --quiet --ff-only origin/master || fail "master has left origin's"
commit=$(git rev-parse --short HEAD)
say "Flux $commit"

cargo build --release --locked || fail "Flux did not build"
# The trained Flux is built anew each night, so its row is of
# tonight's commit and never of an older one left in its folder.
scripts/build-trained.sh || fail "the trained Flux did not build"
scripts/perf.sh "$night/$machine.csv" || fail "perf.sh failed"
PERF_RESULTS=$night/$machine-scenes.csv scripts/perf-scenes.sh || fail "the quick scenes failed"
PERF_RESULTS=$night/$machine-scenes.csv scripts/perf-scenes.sh soak rest || fail "the slow scenes failed"
scripts/perf-compare.sh "$night/reads" || fail "perf-compare.sh failed"
reads_rows "$commit"
scripts/perf-frames.sh >"$night/frames.txt" || fail "perf-frames.sh failed"
frames_rows "$commit"
for name in $busy; do
    ! pgrep -x "$name" >/dev/null || fail "$name was started here while it ran"
done

# The kept files are a machine's own, so the pull changes none of them.
# Whatever of the rest fails, the rows are in their files, said here,
# and committed by the next night that can.
pulled=yes
git -C "$workspace" pull --quiet --no-rebase --no-edit || pulled=no
files=()
mkdir -p "$kept"
for file in $rows; do
    fits "$file"
    files+=("flux/perf/$file")
done
for file in $rows; do
    keep "$file"
done
say "rows kept for Flux $commit"

if ! git -C "$workspace" add -- "${files[@]}" ||
    ! git -C "$workspace" commit --quiet -m "chore: Flux nightly perf rows, $commit" -- "${files[@]}"; then
    git -C "$workspace" reset --quiet -- "${files[@]}" || true
    say "the rows are kept and could not be committed" >&2
    exit 1
fi
[ "$pulled" = yes ] || {
    say "the rows are committed, and the workspace could not be pulled, so not pushed" >&2
    exit 1
}
git -C "$workspace" push --quiet || {
    say "the rows are committed and could not be pushed" >&2
    exit 1
}
say "ends, its rows pushed"
