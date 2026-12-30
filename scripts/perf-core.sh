#!/usr/bin/env bash
# What Flux's own reading of a flood costs with no window: the three
# floods of `perf-reads.sh` fed to a terminal by the `feed_time`
# example, in reads of the sizes named (a Mac's 1024 bytes and a large
# one, unless told). For each, the instructions it ran, which hold to
# a part in a thousand from run to run, and the fewest cycles and
# milliseconds of five runs, which do not. A change to the reading is
# measured here first: a window adds the drawing and the noise.
#
#   scripts/perf-core.sh [bytes_a_read...]
set -euo pipefail

cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

cargo build --release --locked -p flux-terminal --example feed_time
scripts/perf-floods.sh "$work"

if [ $# -eq 0 ]; then set -- 1024 65536; fi
printf '%-12s %9s %15s %11s %7s %8s\n' flood read_bytes instructions_m cycles_m ms peak_mb
for flood in short-lines colored long-lines; do
    for bytes in "$@"; do
        for _ in 1 2 3 4 5; do
            /usr/bin/time -l target/release/examples/feed_time "$work/$flood" "$bytes" \
                >"$work/said" 2>"$work/used"
            awk -v ms="$(awk '{ print $(NF - 1) }' "$work/said")" '
                /instructions retired/ { instructions = $1 }
                /cycles elapsed/ { cycles = $1 }
                /peak memory footprint/ { peak = $1 }
                END { printf "%.0f %.0f %.1f %.0f\n", instructions / 1e6, cycles / 1e6, ms, peak / 1048576 }
            ' "$work/used"
        done | sort -n -k 2 | head -1 | {
            read -r instructions cycles ms peak
            printf '%-12s %9s %15s %11s %7s %8s\n' "$flood" "$bytes" "$instructions" "$cycles" "$ms" "$peak"
        }
    done
done
