#!/usr/bin/env bash
# The slower scenes, a row for each round of each scene, beside
# perf.sh's one row a run. Names the scenes to run; with none, all but
# `soak` and `rest`, which take minutes. A round's most held is the
# most seen while looking, not the most there was.
set -euo pipefail

settle_seconds=5
blink_seconds=20
slide_seconds=20
rest_minutes=10
round_wait_seconds=60
quick="colored long wide redraw blink slide"
columns=date,commit,machine,scene,round,scale,seconds,cpu_seconds,wakeups,before_bytes,most_bytes,after_bytes,log_problems

cd "$(git rev-parse --show-toplevel)"

results=${PERF_RESULTS:-$HOME/workspace/flux/perf/$(hostname -s)-scenes.csv}
source scripts/perf-common.sh

# What is printed is made before Flux starts, so that the time a round
# takes is the time Flux took to read it and not the time to make it.
colored_lines() {
    perl -e 'for my $n (1 .. 200000) {
        print map({ sprintf "\e[%d;38;5;%dmword%d ", $_ % 2, ($n * 7 + $_ * 31) % 256, $_ } 1 .. 8), "\e[0m\n" }'
}
long_lines() {
    perl -e 'for my $n (1 .. 5000) { print substr("$n the quick brown fox " x 250, 0, 5000), "\n" }'
}
# Small screens with a wait after each: printed at full speed, most
# characters would scroll by undrawn and never reach the glyph atlas.
wide_screens() {
    cat <<'EOF'
use Time::HiRes "sleep";
binmode STDOUT, ":utf8"; $| = 1;
my @all = (0x4E00 .. 0x9FFF, 0x1F300 .. 0x1F64F, 0x1F900 .. 0x1F9FF);
while (my @screen = splice @all, 0, 600) {
    while (my @line = splice @screen, 0, 30) { print map({ chr } @line), "\n" }
    sleep 0.1;
}
EOF
}
# 600 repaints, 60 a second: ten seconds where Flux keeps up.
redraw_frames() {
    cat <<'EOF'
use Time::HiRes "sleep";
$| = 1;
my ($rows, $cols) = split " ", `stty size </dev/tty`;
die "no screen size\n" unless $cols;
my @frames = map { my $f = $_; join "", "\e[H", map {
    my $r = $_; sprintf "\e[%d;1H\e[38;5;%dm%s", $r, ($r + $f) % 256, substr("$f:$r load 0.42 mem 17% " x $cols, 0, $cols)
} 1 .. $rows } 1 .. 10;
print "\e[?1049h";
for my $n (1 .. 600) { print $frames[$n % 10]; sleep 1 / 60 }
print "\e[0m\e[?1049l";
EOF
}

problems() {
    cat "$1"/state/flux/*.log | grep -cE '\] (WARN|ERROR) \[' || true
}

write_row() {
    local scene=$1 round=$2 run=$3
    rows+=("$(date +%Y-%m-%dT%H:%M:%S),$commit,$(hostname -s),$scene,$round,$(scale_of "$run"),$took,$took_cpu,$took_wakeups,$before,$most,$(held_bytes),$(problems "$run")")
}

look() {
    local held
    held=$(held_bytes)
    [ "$held" -le "$most" ] || most=$held
}

begin_round() {
    before=$(held_bytes)
    most=$before
    cpu_before=$(cpu_seconds)
    wakeups_before=$(wakeups)
}

# The shell in the pane does a round of its work when told to by a file,
# so that each round is measured from a Flux at rest.
printing() {
    local scene=$1 rounds=$2 work_line=$3 run=$work/$1 round began
    mkdir -p "$run"
    cat >"$run/shell.sh" <<EOF
#!/bin/bash
for round in \$(seq 1 $rounds); do
    until [ -e "$run/go\$round" ]; do sleep 0.1; done
    date +%s.%N >"$run/began\$round"
    $work_line
    echo "\$? \$(date +%s.%N)" >"$run/ended\$round.part"
    mv "$run/ended\$round.part" "$run/ended\$round"
done
exec sleep 1000
EOF
    chmod +x "$run/shell.sh"
    start "$run/shell.sh" "$run"
    sleep "$settle_seconds"
    for round in $(seq 1 "$rounds"); do
        begin_round
        began=$SECONDS
        touch "$run/go$round"
        until [ -e "$run/ended$round" ]; do
            [ $((SECONDS - began)) -lt "$round_wait_seconds" ] || fail "$scene did not end in $round_wait_seconds seconds"
            look
        done
        sleep "$settle_seconds"
        read -r status ended <"$run/ended$round"
        [ "$status" = 0 ] || fail "$scene's program failed ($status)"
        took=$(minus "$ended" "$(cat "$run/began$round")")
        took_cpu=$(minus "$(cpu_seconds)" "$cpu_before")
        took_wakeups=$(($(wakeups) - wakeups_before))
        write_row "$scene" "$round" "$run"
    done
    stop
}

# zsh at its prompt, and nothing printed.
waiting() {
    local scene=$1 rounds=$2 seconds=$3 settings=$4 run=$work/$1 round began
    mkdir -p "$run/config/flux"
    [ -z "$settings" ] || echo "$settings" >"$run/config/flux/config.toml"
    start /bin/zsh "$run"
    sleep "$settle_seconds"
    for round in $(seq 1 "$rounds"); do
        begin_round
        began=$SECONDS
        while [ $((SECONDS - began)) -lt "$seconds" ]; do
            sleep 2
            look
        done
        took=$((SECONDS - began))
        took_cpu=$(minus "$(cpu_seconds)" "$cpu_before")
        took_wakeups=$(($(wakeups) - wakeups_before))
        write_row "$scene" "$round" "$run"
    done
    stop
}

# A command at work in a window full of colored text, so the bar on its
# tab's row slides and every frame is the whole window. zsh runs it from
# its line editor, where a quiet command is taken to wait for a person:
# the program says it is at work, which Flux takes at its word.
sliding() {
    local scene=$1 seconds=$2 run=$work/$1 began
    mkdir -p "$run/zdot"
    cat >"$run/zdot/.zshrc" <<EOF
zmodload zsh/sched
at_work() {
    __flux_preexec "work"
    perl -e 'for my \$n (1 .. 300) { print map({ sprintf "\e[%d;38;5;%dmword%d ", \$_ % 2, (\$n * 7 + \$_ * 31) % 256, \$_ } 1 .. 14), "\e[0m\n" }'
    printf '\e]7501;state=working\e\\\\'
    sleep $((seconds + 60))
}
sched +1 at_work
EOF
    start /bin/zsh "$run"
    sleep "$settle_seconds"
    begin_round
    began=$SECONDS
    while [ $((SECONDS - began)) -lt "$seconds" ]; do
        sleep 2
        look
    done
    took=$((SECONDS - began))
    took_cpu=$(minus "$(cpu_seconds)" "$cpu_before")
    took_wakeups=$(($(wakeups) - wakeups_before))
    write_row "$scene" 1 "$run"
    stop
}

run_scene() {
    case $1 in
        colored)
            colored_lines >"$work/colored.txt"
            printing colored 3 "cat '$work/colored.txt'"
            ;;
        long)
            long_lines >"$work/long.txt"
            printing long 3 "cat '$work/long.txt'"
            ;;
        wide)
            wide_screens >"$work/wide.pl"
            printing wide 2 "perl '$work/wide.pl'"
            ;;
        redraw)
            redraw_frames >"$work/redraw.pl"
            printing redraw 1 "perl '$work/redraw.pl'"
            ;;
        blink) waiting blink 1 "$blink_seconds" $'[cursor]\nblink = true' ;;
        slide) sliding slide "$slide_seconds" ;;
        soak) printing soak 10 "seq -f %.0f 1 2000000" ;;
        rest) waiting rest "$rest_minutes" 60 "" ;;
        *) fail "there is no scene \`$1\`: $quick soak rest" ;;
    esac
}

cargo build --release --locked
wake_screen
check_screen
commit=$(git rev-parse --short HEAD)
[ -z "$(git status --porcelain)" ] || commit=$commit-changed
mkdir -p "$(dirname "$results")"

[ $# -gt 0 ] || read -ra scenes <<<"$quick"
[ $# -eq 0 ] || scenes=("$@")
for scene in "${scenes[@]}"; do
    echo "perf: $scene"
    rows=()
    run_scene "$scene"
    # A scene's rows are kept only if the screen could be seen to its end.
    check_screen
    [ -s "$results" ] || echo "$columns" >"$results"
    printf '%s\n' "${rows[@]}" >>"$results"
    { echo "$columns"; printf '%s\n' "${rows[@]}"; } | cut -d, -f4- | column -t -s,
done
