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

seq 1 2000000 >"$work/short-lines"
perl -e 'for my $n (1 .. 200000) { print map({ sprintf "\e[%d;38;5;%dmword%d ", $_ % 2, ($n * 7 + $_ * 31) % 256, $_ } 1 .. 8), "\e[0m\n" }' >"$work/colored"
perl -e 'for my $n (1 .. 5000) { print substr("$n the quick brown fox " x 250, 0, 5000), "\n" }' >"$work/long-lines"

echo "grid $(stty size </dev/tty | tr ' ' x)" >"$out.part"
sleep 3
for test in short-lines colored long-lines; do
    best=
    for _ in 1 2 3; do
        took=$(perl -MTime::HiRes=time -e '$| = 1; my $b = time; system "cat", $ARGV[0]; printf STDERR "%.0f", (time - $b) * 1000' "$work/$test" 2>&1 >/dev/tty)
        if [ -z "$best" ] || [ "$took" -lt "$best" ]; then best=$took; fi
    done
    echo "$test $best" >>"$out.part"
done
"$vtebench/target/release/vtebench" --silent --max-secs 2 --benchmarks "$vtebench/benchmarks" --dat "$work/dat"
# A column a test and a row a sample: the mean of each column.
awk 'NR == 1 { for (i = 1; i <= NF; i++) name[i] = $i; next }
    { for (i = 1; i <= NF; i++) if ($i != "_") { sum[i] += $i; n[i]++ } }
    END { for (i in name) if (n[i]) printf "vtebench-%s %.2f\n", name[i], sum[i] / n[i] }' "$work/dat" | sort >>"$out.part"
mv "$out.part" "$out"
