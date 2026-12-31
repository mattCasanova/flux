#!/usr/bin/env bash
# Writes the three floods the reading tests print into the folder
# named: one place, so the same bytes are read in a terminal's window
# (`perf-reads.sh`) and by Flux's core with no window (`perf-core.sh`).
#
# And a fourth, which `perf-frames.sh` alone prints: a screen drawn
# anew five thousand times, each a batch (mode 2026) with the next
# right behind it. A terminal that shows no batch half made has no
# read here that ends between two, and must still draw. It ends at
# the screen's foot, where the others end by scrolling.
set -euo pipefail

to=${1:?"perf-floods: name the folder to write to"}

# Not `seq 1 2000000`: a Mac's prints `1e+06` for each number past
# 999,999, so half the flood would be one short line a million
# times over.
perl -e 'print "$_\n" for 1 .. 2000000' >"$to/short-lines"
perl -e 'for my $n (1 .. 200000) { print map({ sprintf "\e[%d;38;5;%dmword%d ", $_ % 2, ($n * 7 + $_ * 31) % 256, $_ } 1 .. 8), "\e[0m\n" }' >"$to/colored"
perl -e 'for my $n (1 .. 5000) { print substr("$n the quick brown fox " x 250, 0, 5000), "\n" }' >"$to/long-lines"
perl -e 'for my $n (1 .. 5000) { print "\e[?2026h\e[H", map({ sprintf("%05d row %02d ", $n, $_) x 8 . "\n" } 1 .. 30), "\e[?2026l" } print "\e[999B"' >"$to/batches"
