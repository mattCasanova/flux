#!/usr/bin/env bash
# The same reading tests in Flux and in other terminals, at Flux's grid
# size and with none of a person's settings, a column a terminal. For a
# terminal not started here, run perf-reads.sh in it by hand.
set -euo pipefail

wait_seconds=240
cd "$(git rev-parse --show-toplevel)"
out=${1:?"perf-compare: name the folder to write to"}
source scripts/perf-common.sh
mkdir -p "$out"
out=$(cd "$out" && pwd)

fat=target/fat/release/flux
# What `build-trained.sh` made, where it has been run.
trained=target/trained/flux
# An older Flux, where one was built and put there to compare with.
before=target/before/flux
alacritty=$HOME/src/alacritty/target/release/osx/Alacritty.app/Contents/MacOS/alacritty
ghostty=/Applications/Ghostty.app/Contents/MacOS/ghostty
# WezTerm built from its source, where that has been done.
wezterm=$HOME/src/wezterm/target/release/wezterm-gui

# Starts what follows the name, and waits for the tests in it to end.
terminal() {
    local name=$1 pid began=$SECONDS
    shift
    echo "perf: $name"
    rm -f "$out/$name.txt"
    "$@" >"$out/$name.log" 2>&1 &
    pid=$!
    until [ -e "$out/$name.txt" ]; do
        if [ $((SECONDS - began)) -ge "$wait_seconds" ] || ! kill -0 "$pid" 2>/dev/null; then
            kill -TERM "$pid" 2>/dev/null || true
            fail "$name did not finish: see $out/$name.log"
        fi
        sleep 0.5
    done
    sleep 5
    footprint -p "$pid" -f bytes --noCategories |
        awk '/Footprint:/ { for (i = 1; i <= NF; i++) if ($i == "Footprint:") { printf "after-MB %.0f\n", $(i + 1) / 1e6; exit } }' >>"$out/$name.txt"
    kill -TERM "$pid"
    wait "$pid" 2>/dev/null || true
}
job() {
    printf '#!/bin/bash\n"%s/scripts/perf-reads.sh" "%s/%s.txt" 2>"%s/%s.err"\nexec sleep 1000\n' "$PWD" "$out" "$1" "$out" "$1" >"$work/$1.sh"
    chmod +x "$work/$1.sh"
}
flux_as() {
    local name=$1 binary=$2 run=$work/$1
    mkdir -p "$run/config/flux/themes" "$run/state" "$run/data"
    job "$name"
    terminal "$name" env XDG_CONFIG_HOME="$run/config" XDG_STATE_HOME="$run/state" \
        XDG_DATA_HOME="$run/data" SHELL="$work/$name.sh" "$binary"
}
# `-n` reads no settings file. The folders keep it out of a person's
# own, and the two settings turned off would each put up a notice.
wezterm_at() {
    local run=$work/wezterm
    mkdir -p "$run/config" "$run/data" "$run/runtime"
    job wezterm
    terminal wezterm env XDG_CONFIG_HOME="$run/config" XDG_DATA_HOME="$run/data" \
        XDG_RUNTIME_DIR="$run/runtime" "$wezterm" -n --config "initial_cols=$1" \
        --config "initial_rows=$2" --config check_for_updates=false \
        --config warn_about_missing_glyphs=false --config mux_enable_ssh_agent=false \
        start --always-new-process -- "$work/wezterm.sh"
}

wake_screen
check_screen
flux_as flux "$flux"
[ ! -x "$trained" ] || flux_as flux-trained "$trained"
[ ! -x "$fat" ] || flux_as flux-fat "$fat"
[ ! -x "$before" ] || flux_as flux-before "$before"
grid=$(awk '/^grid/ { print $2 }' "$out/flux.txt")
rows=${grid%x*} cols=${grid#*x}
job alacritty
terminal alacritty "$alacritty" --config-file /dev/null -o "window.dimensions.columns=$cols" \
    -o "window.dimensions.lines=$rows" -e "$work/alacritty.sh"
job ghostty
terminal ghostty "$ghostty" --config-default-files=false --auto-update=off --quit-after-last-window-closed=true \
    --window-width="$cols" --window-height="$rows" -e "$work/ghostty.sh"
[ ! -x "$wezterm" ] || wezterm_at "$cols" "$rows"
check_screen
