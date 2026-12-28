# shellcheck shell=bash
# What the perf scripts share: a Flux started with folders of its own,
# on a screen that is awake. Sourced from the repository's root.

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
    mkdir -p "$run/config/flux/themes" "$run/state" "$run/data" "$run/zdot"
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

minus() {
    awk -v a="$1" -v b="$2" 'BEGIN { printf "%.2f", a - b }'
}
