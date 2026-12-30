#!/usr/bin/env bash
# How long Flux takes from a key to the frame that shows its letter,
# read from Flux's own log. `perf-type` posts the keys to the Flux
# started here and to no other program, which macOS allows only once
# a person has let what runs this post keys (Accessibility).
#
# It times what is inside Flux: the key handed over by the system, the
# shell's answer read, the frame handed to the screen. The keyboard
# before and the screen after are the same for every terminal on one
# machine, and are not in the number.
#
# Two places a person types, a line each:
#   prompt   at zsh's prompt, where Flux's own box takes the key and
#            draws the letter itself, with no word from the shell.
#   program  in a program that reads the keys (here `cat`), where the
#            letter comes back from the PTY before it is drawn.
# Each line: keys answered, then the median, the 95th of a hundred and
# the worst, in milliseconds, of key to frame; for `program` the same
# of key to the PTY's answer and of answer to frame as well.
#
# Run by hand, from a program a person has allowed to post keys. The
# nightly run does not run it: a launchd job needs a grant under
# Accessibility that background scripts could use, and Matt would
# not give one (2026-12-30).
#
# perf-typing.sh [FLUX]
set -euo pipefail

keys=50
settle_seconds=5

cd "$(git rev-parse --show-toplevel)"
source scripts/perf-common.sh
flux=${1:-$flux}
[ -x "$flux" ] || fail "no Flux at $flux: build one with cargo build --release"

cc -O2 scripts/perf-type.c -framework ApplicationServices -o "$work/perf-type"
wake_screen
check_screen

# The three lines the times are read from, and no more of the log
# than that: a line written is a line Flux waits on.
export RUST_LOG='info, flux_engine::engine = debug, flux_renderer::renderer = trace'

# A key, then the frame that shows its letter: at the prompt the first
# frame after the key, and in a program the first frame after the
# first answer of the PTY after the key.
delays() {
    local place=$1 run=$2
    awk -v keys="$keys" -v place="$place" '
function seconds(stamp,    parts) {
    split(stamp, parts, ":")
    return parts[1] * 3600 + parts[2] * 60 + parts[3]
}
function since(from, to,    took) {
    took = to - from
    return (took < 0 ? took + 86400 : took) * 1000
}
function sorted(values, n,    i, j, held) {
    for (i = 2; i <= n; i++) {
        held = values[i]
        for (j = i - 1; j >= 1 && values[j] > held; j--) values[j + 1] = values[j]
        values[j + 1] = held
    }
}
function at(values, n, hundredth,    i) {
    i = int((n * hundredth + 99) / 100)
    return values[i < 1 ? 1 : i]
}
function three(values, n) {
    sorted(values, n)
    return sprintf("%.2f %.2f %.2f", at(values, n, 50), at(values, n, 95), values[n])
}
{ now = seconds($2) }
/ input: Key\(.*press: Pressed/ { key = now; waits = (place == "prompt" ? 2 : 1); answer = now; next }
/ told of a shell with something new/ && waits == 1 { answer = now; waits = 2; next }
/ a frame presented/ && waits == 2 {
    n++
    whole[n] = since(key, now)
    read[n] = since(key, answer)
    drawn[n] = since(answer, now)
    waits = 0
}
END {
    if (n < keys) {
        printf "perf: %s: %d of %d keys were answered with a frame: no number\n", place, n, keys > "/dev/stderr"
        exit 1
    }
    printf "%s  keys %d  key-to-frame-ms %s", place, n, three(whole, n)
    if (place == "program") printf "  key-to-answer-ms %s  answer-to-frame-ms %s", three(read, n), three(drawn, n)
    printf "\n"
}' "$run"/state/flux/*.log
}

typed() {
    local place=$1 shell=$2 run=$work/$1
    start "$shell" "$run"
    sleep "$settle_seconds"
    "$work/perf-type" "$watched" "$keys"
    sleep 1
    stop
    delays "$place" "$run"
}

printf '#!/bin/sh\nexec cat\n' >"$work/cat.sh"
chmod +x "$work/cat.sh"
typed prompt /bin/zsh
typed program "$work/cat.sh"
