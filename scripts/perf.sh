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
columns=date,commit,machine,binary_bytes,idle_scale,start_cpu_seconds,start_peak_bytes,idle_cpu_seconds,idle_wakeups,idle_bytes,flood_scale,flood_seconds,flood_cpu_seconds,flood_most_bytes,flood_bytes

cd "$(git rev-parse --show-toplevel)"

# A file a machine: a row is compared with rows of its own machine,
# and two machines never write the one file.
results=${1:-$HOME/workspace/flux/perf/$(hostname -s).csv}
flux=target/release/flux
work=$(mktemp -d)
watched=

stop() {
    if [ -n "$watched" ]; then
        kill -TERM "$watched" 2>/dev/null || true
        wait 2>/dev/null || true
        watched=
    fi
}
tidy() {
    stop
    rm -rf "$work"
}
trap tidy EXIT

fail() {
    echo "perf: $*" >&2
    exit 1
}

# Behind a locked or sleeping screen Flux's window is hidden and draws
# nothing, and the numbers look good and are false. The display can be
# woken from here, and a lock cannot be opened. The one that keeps it
# awake is started in a subshell, so that `stop` does not wait for it.
wake_screen() {
    (caffeinate -di -w $$ >/dev/null 2>&1 &)
    caffeinate -u -t 5
}
check_screen() {
    local session displays
    session=$(ioreg -n Root -d1)
    displays=$(system_profiler SPDisplaysDataType)
    case $session in
        *'"CGSSessionScreenIsLocked"=Yes'*) fail "the screen is locked, so Flux would draw nothing: no row written" ;;
    esac
    case $displays in
        *'Display Asleep: Yes'*) fail "the display is asleep, so Flux would draw nothing: no row written" ;;
        *'Online: Yes'*) ;;
        *) fail "no display is online: no row written" ;;
    esac
}

# Starts Flux with `shell` in its one pane, under `time`, which says at
# the end what the most memory held was. The pid kept is Flux's own,
# the child of `time`: a Flux a person has open is never the one found.
start() {
    local shell=$1 run=$2 timer tries=0
    mkdir -p "$run/config" "$run/state" "$run/data" "$run/zdot"
    XDG_CONFIG_HOME=$run/config XDG_STATE_HOME=$run/state XDG_DATA_HOME=$run/data \
        ZDOTDIR=$run/zdot SHELL=$shell \
        /usr/bin/time -l "$flux" >/dev/null 2>"$run/time.txt" &
    timer=$!
    until watched=$(pgrep -P "$timer" -x flux); do
        tries=$((tries + 1))
        [ "$tries" -lt 50 ] || fail "Flux did not start"
        sleep 0.1
    done
}

cpu_seconds() {
    ps -o time= -p "$watched" | awk -F: '{ s = 0; for (i = 1; i <= NF; i++) s = s * 60 + $i; printf "%.2f", s }'
}

wakeups() {
    top -l 1 -pid "$watched" -stats idlew | tail -1 | tr -dc '0-9'
}

held_bytes() {
    footprint -p "$watched" -f bytes --noCategories |
        awk '/Footprint:/ { for (i = 1; i <= NF; i++) if ($i == "Footprint:") { print $(i + 1); exit } }'
}

peak_bytes() {
    awk '/peak memory footprint/ { print $1 }' "$1/time.txt"
}

# A screen with more pixels to a point makes every surface larger, so
# a number is compared only with numbers of its own scale, and each
# scene says its own: with two screens, a window opens on either.
# Flux's log is the one place that says which it opened on.
scale_of() {
    local scale
    scale=$(sed -n 's/.*the terminal.s cell is .*, scale \([0-9.]*\).*/\1/p' "$1"/state/flux/*.log | tail -1)
    [ -n "$scale" ] || fail "Flux's log in $1 does not say the screen's scale"
    echo "$scale"
}

minus() {
    awk -v a="$1" -v b="$2" 'BEGIN { printf "%.2f", a - b }'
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

# The shell is a script that prints the lines and then waits: the PTY
# hands them over only as fast as Flux takes them, so the time the
# printing took is the time Flux took. It waits first: for about a
# second after it starts, Flux holds some 400 MB that the first frame
# costs on a Mac, and the flood's numbers are not to hold the start's.
# The most held is the most seen while looking, not the most there was.
flood() {
    local run=$work/flood$1 waited=0 cpu_before held
    mkdir -p "$run"
    cat >"$run/shell.sh" <<EOF
#!/bin/sh
sleep $settle_seconds
date +%s.%N >"$run/began"
seq 1 $flood_lines
date +%s.%N >"$run/ended"
exec sleep $((flood_wait_seconds * 2))
EOF
    chmod +x "$run/shell.sh"
    start "$run/shell.sh" "$run"
    sleep "$settle_seconds"
    cpu_before=$(cpu_seconds)
    took_most=0
    until [ -s "$run/ended" ]; do
        waited=$((waited + 1))
        [ "$waited" -lt $((flood_wait_seconds * 10)) ] || fail "the flood did not end in $flood_wait_seconds seconds"
        held=$(held_bytes)
        [ "$held" -le "$took_most" ] || took_most=$held
    done
    sleep "$settle_seconds"
    took=$(minus "$(cat "$run/ended")" "$(cat "$run/began")")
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
