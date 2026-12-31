#!/usr/bin/env bash
# Run inside any terminal: how fast it reads what a program prints.
# Writes `test milliseconds` lines to the file named, the grid first.
# The same work in each terminal, so a time is compared with the same
# test's in another at the same grid size.
set -euo pipefail

out=${1:?"perf-reads: name the file to write"}
vtebench=${VTEBENCH:-$HOME/src/vtebench}
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

here=$(cd "$(dirname "$0")" && pwd)
"$here/perf-floods.sh" "$work"

echo "grid $(stty size </dev/tty | tr ' ' x)" >"$out.part"
sleep 3
# A test's time is to the terminal's answer that it has read it all
# (`perf-timed.pl`). The time to the writer's last write is kept by
# it as `-written`: where that is far under, the terminal took the
# bytes and read them after.
for test in short-lines colored long-lines; do
    best='' written=''
    for _ in 1 2 3; do
        read -r took wrote _ < <("$here/perf-timed.pl" cat "$work/$test")
        if [ -z "$best" ] || [ "$took" -lt "$best" ]; then best=$took written=$wrote; fi
    done
    echo "$test $best" >>"$out.part"
    echo "$test-written $written" >>"$out.part"
done
# The short lines again, each a write of its own, as a program that
# prints to a terminal a line at a time hands them over. With a
# format, or a Mac's `seq` prints `1e+06` past 999,999.
best=''
for _ in 1 2 3; do
    read -r took _ < <("$here/perf-timed.pl" seq -f %.0f 1 2000000)
    if [ -z "$best" ] || [ "$took" -lt "$best" ]; then best=$took; fi
done
echo "line-writes $best" >>"$out.part"
"$vtebench/target/release/vtebench" --silent --max-secs 2 --benchmarks "$vtebench/benchmarks" --dat "$work/dat"
# A column a test and a row a sample: the mean of each column.
awk 'NR == 1 { for (i = 1; i <= NF; i++) name[i] = $i; next }
    { for (i = 1; i <= NF; i++) if ($i != "_") { sum[i] += $i; n[i]++ } }
    END { for (i in name) if (n[i]) printf "vtebench-%s %.2f\n", name[i], sum[i] / n[i] }' "$work/dat" | sort >>"$out.part"
mv "$out.part" "$out"
