#!/usr/bin/env bash
# Measures a release Flux from the outside, with the system's own
# tools, and adds one row to a file of results. Flux is started with
# folders of its own, so a person's settings and history change no
# number, and it is fed by the shell it is told to start, so nothing
# is typed. It opens a window: it runs where a person is logged in.
set -euo pipefail

settle_seconds=5
idle_seconds=30
flood_lines=2000000
flood_runs=3
flood_wait_seconds=60
look_seconds=0.25
columns=date,commit,machine,binary_bytes,idle_scale,start_cpu_seconds,start_peak_bytes,idle_cpu_seconds,idle_wakeups,idle_bytes,flood_scale,flood_seconds,flood_cpu_seconds,flood_most_bytes,flood_bytes

cd "$(git rev-parse --show-toplevel)"

# A file a machine: a row is compared with rows of its own machine,
# and two machines never write the one file.
results=${1:-$HOME/workspace/flux/perf/$(hostname -s).csv}
source scripts/perf-common.sh

peak_bytes() {
    awk '/peak memory footprint/ { print $1 }' "$1/time.txt"
}

idle() {
    local run=$work/idle cpu_before wakeups_before
    start /bin/zsh "$run"
    sleep "$settle_seconds"
    start_cpu=$(cpu_seconds)
    cpu_before=$start_cpu
    wakeups_before=$(wakeups)
    sleep "$idle_seconds"
    idle_cpu=$(minus "$(cpu_seconds)" "$cpu_before")
    idle_wakeups=$(($(wakeups) - wakeups_before))
    idle_bytes=$(held_bytes)
    stop
    start_peak=$(peak_bytes "$run")
    idle_scale=$(scale_of "$run")
}

# The shell is a script that prints the lines, each a write of its
# own, and then waits. The time is to Flux's answer that it has read
# them all, and its cursor is checked (`perf-timed.pl`). It waits first: for about a second
# after it starts, Flux holds some 400 MB that the first frame costs
# on a Mac, and the flood's numbers are not to hold the start's.
#
# The most held is the most seen while looking, not the most there
# was. Each look stops Flux for a moment, so there is a pause between
# two: with none, the looking was a share of the time it looked at.
flood() {
    local run=$work/flood$1 began=$SECONDS cpu_before held
    mkdir -p "$run"
    cat >"$run/shell.sh" <<EOF
#!/bin/sh
sleep $settle_seconds
"$PWD/scripts/perf-timed.pl" seq -f %.0f 1 $flood_lines >"$run/took.part" 2>"$run/took.err" && mv "$run/took.part" "$run/took"
exec sleep $((flood_wait_seconds * 2))
EOF
    chmod +x "$run/shell.sh"
    start "$run/shell.sh" "$run"
    sleep "$settle_seconds"
    cpu_before=$(cpu_seconds)
    took_most=0
    until [ -s "$run/took" ]; do
        [ ! -s "$run/took.err" ] || fail "$(cat "$run/took.err")"
        [ $((SECONDS - began)) -lt "$flood_wait_seconds" ] || fail "the flood did not end in $flood_wait_seconds seconds"
        held=$(held_bytes)
        [ "$held" -le "$took_most" ] || took_most=$held
        sleep "$look_seconds"
    done
    sleep "$settle_seconds"
    took=$(awk '{ printf "%.2f", $1 / 1000 }' "$run/took")
    took_cpu=$(minus "$(cpu_seconds)" "$cpu_before")
    took_bytes=$(held_bytes)
    stop
    took_scale=$(scale_of "$run")
}

cargo build --release --locked
wake_screen
check_screen

echo "perf: idle for $idle_seconds seconds"
idle

flood_seconds=
for n in $(seq 1 "$flood_runs"); do
    echo "perf: flood $n of $flood_runs"
    flood "$n"
    # The fastest of the runs: what else the machine was doing only
    # ever makes one slower.
    if [ -z "$flood_seconds" ] || awk -v a="$took" -v b="$flood_seconds" 'BEGIN { exit !(a < b) }'; then
        flood_seconds=$took
        flood_cpu=$took_cpu
        flood_most=$took_most
        flood_scale=$took_scale
        flood_bytes=$took_bytes
    fi
done

check_screen
commit=$(git rev-parse --short HEAD)
[ -z "$(git status --porcelain)" ] || commit=$commit-changed
row="$(date +%Y-%m-%dT%H:%M:%S),$commit,$(hostname -s),$(stat -f %z "$flux"),$idle_scale,$start_cpu,$start_peak,$idle_cpu,$idle_wakeups,$idle_bytes,$flood_scale,$flood_seconds,$flood_cpu,$flood_most,$flood_bytes"

mkdir -p "$(dirname "$results")"
[ -s "$results" ] || echo "$columns" >"$results"
echo "$row" >>"$results"

echo "perf: the last rows of $results"
{
    echo "$columns"
    tail -n +2 "$results" | tail -3
} | column -t -s,
