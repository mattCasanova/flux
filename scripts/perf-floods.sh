#!/usr/bin/env bash
# Writes the three floods the reading tests print into the folder
# named: one place, so the same bytes are read in a terminal's window
# (`perf-reads.sh`) and by Flux's core with no window (`perf-core.sh`).
set -euo pipefail

to=${1:?"perf-floods: name the folder to write to"}

seq 1 2000000 >"$to/short-lines"
perl -e 'for my $n (1 .. 200000) { print map({ sprintf "\e[%d;38;5;%dmword%d ", $_ % 2, ($n * 7 + $_ * 31) % 256, $_ } 1 .. 8), "\e[0m\n" }' >"$to/colored"
perl -e 'for my $n (1 .. 5000) { print substr("$n the quick brown fox " x 250, 0, 5000), "\n" }' >"$to/long-lines"
