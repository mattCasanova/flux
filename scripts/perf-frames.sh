#!/usr/bin/env bash
# What Flux shows while it reads a flood, from its own log. A reading
# test times the reading alone: a Flux that read fast and showed one
# frame of it at the end would do well there, and a person would see
# a window that stood still.
#
# A line a flood:
#   read-ms         to Flux's answer that it has read it all
#   frames          shown while it read
#   longest-gap-ms  the longest one frame stayed up while it read,
#                   the wait for the first counted
#   last-frame-ms   from that answer to the next frame, which is the
#                   first that can show the flood's end
#
# perf-frames.sh [FLUX]
set -euo pipefail

settle_seconds=5
wait_seconds=60
floods="short-lines colored long-lines batches"

cd "$(git rev-parse --show-toplevel)"
source scripts/perf-common.sh
flux=${1:-$flux}
[ -x "$flux" ] || fail "no Flux at $flux: build one with cargo build --release"

wake_screen
check_screen
scripts/perf-floods.sh "$work"

# The one line the frames are read from, and no more of the log than
# that: a line written is a line Flux waits on.
export RUST_LOG='info, flux_renderer::renderer = trace'

# A second after each flood, so that the frame of its end is not the
# next flood's first.
cat >"$work/shell.sh" <<EOF
#!/bin/sh
sleep $settle_seconds
for flood in $floods; do
    took=\$("$PWD/scripts/perf-timed.pl" cat "$work/\$flood" 2>>"$work/times.err") || exit 1
    echo "\$flood \$took" >>"$work/times.part"
    sleep 1
done
mv "$work/times.part" "$work/times"
exec sleep 1000
EOF
chmod +x "$work/shell.sh"

began=$SECONDS
start "$work/shell.sh" "$work/run"
until [ -s "$work/times" ]; do
    [ ! -s "$work/times.err" ] || fail "$(cat "$work/times.err")"
    [ $((SECONDS - began)) -lt "$wait_seconds" ] || fail "the floods did not end in $wait_seconds seconds"
    sleep 0.5
done
stop

# The log tells the time of day and how far that is from Greenwich,
# and a flood began at so many seconds since 1970: both are made the
# second of Greenwich's day, and a day's end between two is undone.
awk '
function of_day(seconds) {
    return seconds - int(seconds / 86400) * 86400
}
function logged(clock, zone,    parts, from, sign) {
    split(clock, parts, ":")
    sign = (substr(zone, 1, 1) == "-" ? -1 : 1)
    split(substr(zone, 2), from, ":")
    return of_day(parts[1] * 3600 + parts[2] * 60 + parts[3] - sign * (from[1] * 3600 + from[2] * 60) + 86400)
}
function since(from, to,    took) {
    took = to - from
    return (took < -43200 ? took + 86400 : took) * 1000
}
FNR == NR {
    floods++
    name[floods] = $1
    took[floods] = $2
    begun[floods] = of_day($4)
    next
}
/ a frame presented/ { frames++; shown[frames] = logged($2, $3) }
END {
    if (!frames) {
        print "perf: the log holds no frame: no number" > "/dev/stderr"
        exit 1
    }
    for (flood = 1; flood <= floods; flood++) {
        count = 0
        longest = 0
        last = ""
        before = 0
        for (frame = 1; frame <= frames; frame++) {
            at = since(begun[flood], shown[frame])
            if (at < 0) continue
            if (at > took[flood]) {
                last = at - took[flood]
                break
            }
            count++
            if (at - before > longest) longest = at - before
            before = at
        }
        if (took[flood] - before > longest) longest = took[flood] - before
        if (last == "") {
            printf "perf: %s: no frame came after it was read: no number\n", name[flood] > "/dev/stderr"
            exit 1
        }
        printf "%s  read-ms %d  frames %d  longest-gap-ms %.1f  last-frame-ms %.1f\n", name[flood], took[flood], count, longest, last
    }
}' "$work/times" "$work"/run/state/flux/*.log
