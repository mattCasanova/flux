#!/usr/bin/env bash
# Reads the energy an idle release Flux uses, and adds one row to a
# file of results. Only `powermetrics` can read it, and it needs
# `sudo`, so a person runs this one: the password is asked for before
# Flux opens. Flux itself never runs as root.
set -euo pipefail

settle_seconds=10
sample_seconds=10
samples=4
columns=date,commit,machine,scale,seconds,cpu_ms_per_second,wakeups_per_second,idle_wakeups_per_second,energy_impact

cd "$(git rev-parse --show-toplevel)"

results=${1:-$HOME/workspace/flux/perf/$(hostname -s)-energy.csv}
source scripts/perf-common.sh

cargo build --release --locked
sudo -v
wake_screen
check_screen

start /bin/zsh "$work/energy"
sleep "$settle_seconds"
echo "perf: reading energy for $((samples * sample_seconds)) seconds"
# shellcheck disable=SC2024 # the files are this person's, not root's
sudo powermetrics --samplers tasks --show-process-energy \
    -i $((sample_seconds * 1000)) -n "$samples" >"$work/power.txt" 2>"$work/power-errors.txt" ||
    fail "powermetrics failed: $(tail -3 "$work/power-errors.txt")"
check_screen

# The row is read by Flux's pid, so a Flux a person has open is not
# counted. Every sample must hold it, or the mean would be of fewer.
reading=$(awk -v pid="$watched" -v wanted="$samples" '
    $1 == "flux" && $2 == pid { n++; cpu += $3; wake += $7; idle += $8; energy += $9 }
    END { if (n != wanted) exit 1; printf "%.2f,%.2f,%.2f,%.3f", cpu / n, wake / n, idle / n, energy / n }
' "$work/power.txt") || fail "powermetrics did not name Flux in each of its $samples samples"
stop
scale=$(scale_of "$work/energy")

commit=$(git rev-parse --short HEAD)
[ -z "$(git status --porcelain)" ] || commit=$commit-changed
mkdir -p "$(dirname "$results")"
[ -s "$results" ] || echo "$columns" >"$results"
echo "$(date +%Y-%m-%dT%H:%M:%S),$commit,$(hostname -s),$scale,$((samples * sample_seconds)),$reading" >>"$results"

echo "perf: the last rows of $results"
{
    echo "$columns"
    tail -n +2 "$results" | tail -3
} | column -t -s,
