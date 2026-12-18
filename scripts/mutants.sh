#!/usr/bin/env bash
# Mutation tests: are the tests able to notice a break?
#
# cargo-mutants breaks the shipped code one small way at a time (a
# `<` made `<=`, a `+` made `-`, a function's body replaced with a
# plain value) and runs the crate's tests on each. A break that no
# test notices is "missed": the tests do not hold that line. The
# rule: a missed break gets the test it lacks. It is excused below,
# by name and with its reason, only when it changes nothing that
# can be seen.
#
#   scripts/mutants.sh                    every crate below, whole
#   scripts/mutants.sh --changed [<base>] only the lines changed
#                                         since <base> (by default
#                                         `FLUX_BASE`, else where
#                                         the branch left
#                                         origin/master: see
#                                         scripts/base.sh), the
#                                         work in the tree
#                                         included. The gate runs
#                                         this.
#
#   scripts/mutants.sh --check            only check the four lists
#                                         below against the breaks
#                                         there are (seconds; every
#                                         run does it first)
#
# Fails if any break is missed, or if one makes the tests hang
# that is not in the list of those known to. Prints both.
#
# What is tested: the crates with no window, GPU or child process
# in them, and the like files of flux-terminal. Drawing code is
# left out: pictures hold it. So is code that starts a shell.
#
# Four lists below name breaks, each entry by a regex on the
# break's name and with the number of breaks it must match. A
# number that is off fails the run before anything is tested: an
# entry can then neither hide a break it was not written for nor
# outlive the code it was written for.
#
#   excused     not run: the break changes nothing a test could
#               see (the reason is above each)
#   known_bugs  not run: the break is missed because the shipped
#               code is wrong and no test pins the wrong. Printed
#               at the end of every run. Goes with the fix.
#   never_run   not run: the break would harm the machine
#   hangs       run: the break can only make a loop run for ever,
#               so the tests are cut off, which is the break
#               being noticed. A hang not in this list fails.
#
#   FLUX_MUTANTS_OUT=<dir>  where the results go, a folder a crate
#                           (default: a new folder under $TMPDIR;
#                           never inside the repository)
#   FLUX_MUTANTS_JOBS=<n>   breaks tested at once (default 4)
#   FLUX_MUTANTS_ONLY="<crate> ..."  only these of the crates
#
# Needs cargo-mutants (cargo install --locked cargo-mutants@27.1.0),
# the version this was written against and the one CI installs. It reads no config file: every
# option is on the command line below.
#
# What there was when this was last timed, and how long it took (a
# 16-core Mac, 4 jobs, other builds running; `--check` prints the
# count as it is now): 2,244 breaks, of which 29 are excused, 1
# is a known bug and 1 is never run. Of the 2,213 run, 2,056 are
# noticed by a failing test, 29 by a hang, and 128 do not compile.
#
#   flux-work        31 run    1 min (timed alone, later)
#   flux-changes    171 run    2 min (timed alone, later)
#   flux-git        119 run   16 min (timed alone, later; its tests run git)
#   flux-types      266 run    3 min
#   flux-shell       88 run    1 min
#   flux-input      472 run    5 min
#   flux-mux        306 run    4 min
#   flux-terminal  1081 run   32 min (15 of them waiting on hangs)
set -euo pipefail
cd "$(dirname "$0")/.."

# The crates, smallest first.
all_crates=(flux-work flux-changes flux-git flux-types flux-shell flux-input flux-mux flux-terminal)
crates=("${all_crates[@]}")
if [ -n "${FLUX_MUTANTS_ONLY:-}" ]; then
    read -r -a crates <<<"$FLUX_MUTANTS_ONLY"
fi

# What of a crate is tested: its globs for `--file`, left in the
# list `globs`. Left there and not printed, so that no pipe stands
# between this and its reader: a write to one can be interrupted,
# and half a list was once read as a whole one. A crate not named
# here is an error, not "all of it".
globs=()
files_of() {
    local src=crates/flux-terminal/src glob
    case "$1" in
    flux-terminal)
        # Not pty.rs, local_domain.rs, domain.rs or zsh_e2e.rs:
        # they start and talk to a real shell.
        globs=("$src/blocks.rs" "$src/clipboard.rs" "$src/links.rs" "$src/spans.rs"
            "$src/status.rs" "$src/status/**" "$src/state.rs" "$src/state/**")
        ;;
    flux-work | flux-changes | flux-git | flux-types | flux-shell | flux-input | flux-mux)
        globs=("crates/$1/src/**")
        ;;
    *)
        echo "mutants: no list of files for the crate '$1'" >&2
        exit 2
        ;;
    esac
    for glob in "${globs[@]}"; do
        if [ -z "$glob" ]; then
            echo "mutants: an empty name in the list of files for $1" >&2
            exit 2
        fi
    done
}

# Each entry of the four lists: the number of breaks it must
# match, a space, and a regex on the break's name as cargo-mutants
# prints it (`<file>:<line>:<column>: replace … in <function>`).
# Where one name covers several breaks and not all are meant, the
# file and column say which. Never a line number: lines move.

# Breaks that change nothing a test could see, each with its
# reason above it.
excused=(
    # flux-work. Whether the stopwatch has run longer than its limit
    # or exactly as long: no test can stop a real clock on the
    # limit, to the nanosecond, to tell the two apart.
    '1 replace > with >= in Stopwatch::past$'

    # flux-git, ask.rs. Whether anything came only says whether to
    # sleep a tick before the next look at git: a look more or less
    # changes no answer, only how often the processor is woken.
    '1 delete ! in Running::look$'
    '2 replace \| with [&^] in Running::look$'

    # flux-work, pool.rs. The waiter is told at each job's end but
    # the last: `wait_idle` then wakes at its limit, finds no job,
    # and answers true all the same. Only later, which no test can
    # tell without a clock.
    '1 replace == with != in Shared::finished$'

    # flux-types. At 0 both arms give 0: `fit(0, limit)` is 0.
    '3 replace < with <= in (usize_from_i64|usize_from_i32|i32_from_i64)$'
    # A surface as far from black as from white, to the last bit:
    # none of the 16.7 million 8-bit colors is, and either end
    # would serve it as well.
    '1 replace > with >= in readable$'

    # flux-input. `by < 0`: a step of 0 moves nothing whichever way
    # it goes.
    '1 recall\.rs:[0-9]+:24: replace < with <= in InputEditor::search_step$'
    # At the cap there is nothing over it to drop.
    '1 replace > with >= in Store::trim$'

    # flux-mux. The stand-in PTY of the tests has no events: its
    # list is empty already.
    '1 replace dummy_pane::<impl Pty for NoPty>::read_events .* with vec!\[\]$'

    # flux-terminal, links.rs. `end == body`: no scheme can end
    # there, and a step further back pushes nothing.
    '2 src/links\.rs:[0-9]+:(32|19): replace > with >= in urls$'
    # `end.max(colon + 1)`: `end` is always the larger.
    '2 src/links\.rs:[0-9]+:31: replace \+ with [-*] in urls$'
    # state.rs. `Line::default()` is line 0, the same value.
    '1 replace <impl Dimensions for TermDimensions>::topmost_line -> Line with Default::default\(\)$'
    # status/report.rs. A key that is empty or not lower-case is
    # passed over by `Report::set` anyway.
    '1 replace \|\| with && in Report::read$'
    # The low six bits of `held << 6` are 0: `|` and `^` agree.
    '1 replace \| with \^ in base64$'

    # state/view.rs. At 0 the view is moved by 0.
    '2 replace > with >= in TerminalState::grid_snapshot$'
    # The arm after it gives the same color.
    '1 delete match arm NamedColor::Foreground in TerminalState::named_color$'
    # state/view/decorate.rs. The skip only saves work: a header
    # out of view is decorated over no rows.
    '1 replace \|\| with && in TerminalState::decorate_spans$'
    # state/view/sticky.rs. Differs only for a header of no rows,
    # which is not pinned either way.
    '1 view/sticky\.rs:[0-9]+:27: replace < with <= in sticks_at$'
    # A guard for the next block's heading at or over the top while
    # this block holds it, which the shell's marks never make (a
    # block ends on the next one's heading row; every offset is
    # walked in `a_headed_block_sticks_with_its_heading_until_the_
    # next_pushes_it_out`). It logs; without it the header is lifted
    # out, which pins no rows either.
    '1 replace match guard near <= 0 with false in TerminalState::stuck_block$'
    # state/view/plan.rs. At 0 the view is moved by 0.
    '1 replace > with >= in TerminalState::keep_in_reach$'
    # state/feed.rs. Without the arm a C1 CSI is taken for a sequence
    # whose introducer came in bytes already shown: its final byte is
    # found the same, and the CAN sent first cancels nothing, the
    # screen's parser being at rest at the head of a run.
    '1 delete match arm \[0x9b, \.\.\] in TerminalState::hold_back_the_control$'
    # state/view/links.rs. The one pass more reads no rows.
    '1 view/links\.rs:[0-9]+:17: replace < with <= in links_in$'
    # state/feed.rs. At the cap there is nothing over it to drop.
    '1 replace > with >= in TerminalState::settle_history$'
    # state/program.rs. The two flags share no bit: `|` and `^`
    # agree.
    '1 replace \| with \^ in TerminalState::reports_mouse_drag$'
)

# Breaks missed because the shipped code is wrong. Each goes with
# its fix. None today. (An empty list is spelled out where it is
# read, `${known_bugs[@]+…}`: the bash of macOS takes a bare
# `${known_bugs[@]}` of an empty list for an unset name.)
known_bugs=()

# Breaks that are not to be run at all.
never_run=(
    # state/reflow/lines.rs: the loop never ends and each turn adds a
    # row of text, so memory fills until the run is cut off.
    '1 replace \+= with \*= in TerminalState::read_logical_line$'
)

# Breaks that can only make a loop run for ever. Any other hang
# fails the run: it is a slow machine or a new endless loop, and
# either is worth a look.
hangs=(
    # links.rs: the place being read never moves on.
    # (Of these four, three hang; the first `-=` is noticed by a
    # test before it can. The two `-=` share name and column.)
    '4 src/links\.rs:[0-9]+:19: replace \+= with (-=|\*=) in urls$'
    '1 src/links\.rs:[0-9]+:17: replace \+= with \*= in urls$'
    '1 src/links\.rs:[0-9]+:17: replace -= with /= in urls$'
    # state/feed.rs: the place in the bytes fed never moves on.
    '2 replace run_end -> usize with [01]$'
    '1 replace match guard is_introducer\(head\) with false in run_end$'
    '1 feed\.rs:[0-9]+:53: replace \+ with \* in run_end$'
    '2 feed\.rs:[0-9]+:23: replace \+ with [-*] in run_end$'
    '1 feed\.rs:[0-9]+:17: replace < with <= in TerminalState::feed_step$'
    '2 feed\.rs:[0-9]+:19: replace \+= with (-=|\*=) in TerminalState::feed_step$'
    # state/reflow/lines.rs: a line that ends before it starts, or a
    # read that walks up and never reaches the screen's foot.
    '1 reflow/lines\.rs:[0-9]+:15: replace \+= with -= in TerminalState::read_logical_line$'
    '3 replace TerminalState::logical_line_end -> i64 with (0|1|-1)$'
    '2 reflow/lines\.rs:[0-9]+:15: replace \+= with (-=|\*=) in TerminalState::logical_line_end$'
    '1 reflow/lines\.rs:[0-9]+:11: replace \+ with \* in TerminalState::logical_line_end$'
    '2 reflow/lines\.rs:[0-9]+:11: replace \+ with [-*] in TerminalState::read_logical_line$'
    # state/redraw.rs: the walk up to the first row of the prompt's
    # line never leaves its row.
    '1 redraw\.rs:[0-9]+:19: replace -= with /= in TerminalState::line_first_row$'
    # state/reflow/count.rs: the walk up to the start of the
    # cursor's line never leaves its row.
    '1 count\.rs:[0-9]+:15: replace -= with /= in TerminalState::cursor_line_start$'
    # state/search.rs: the search's end is put below the screen,
    # or the walk over a match never stops.
    '2 search\.rs:[0-9]+:49: replace - with [+/] in TerminalState::search_status$'
    '1 search\.rs:[0-9]+:53: replace - with \+ in TerminalState::flag_search_matches$'
    '2 search\.rs:[0-9]+:49: replace - with [+/] in TerminalState::flag_search_matches$'
    '1 search\.rs:[0-9]+:26: replace >= with < in TerminalState::flag_search_matches$'
    # state/view/links.rs: the row being read never moves on.
    '1 view/links\.rs:[0-9]+:18: replace \+= with \*= in links_in$'
    '2 view/links\.rs:[0-9]+:22: replace \+ with [-*] in links_in$'
)

changed=false
check_only=false
base=
if [ "${1:-}" = "--changed" ]; then
    changed=true
    # The commit to compare with, as the tripwire finds it; no
    # commit, no run.
    # shellcheck source=scripts/base.sh
    . scripts/base.sh
    if [ $# -ge 2 ]; then
        base="$(flux_base "$2")"
    else
        base="$(flux_base)"
    fi
elif [ "${1:-}" = "--check" ]; then
    check_only=true
elif [ $# -gt 0 ]; then
    echo "usage: scripts/mutants.sh [--changed [<base>] | --check]" >&2
    exit 2
fi

# Results never go inside the repository; the folder is made only
# once it is known to be outside.
# shellcheck source=scripts/base.sh
. scripts/base.sh
if ! out="$(flux_out "${FLUX_MUTANTS_OUT:-$(mktemp -d "${TMPDIR:-/tmp}/flux-mutants.XXXXXX")}")"; then
    exit 2
fi
jobs="${FLUX_MUTANTS_JOBS:-4}"

# The options every run takes. Tests run as the gate runs them
# (`cargo test --locked`). A test run is cut off at three times
# what the unbroken tests took, and never before two minutes: long
# enough that a slow test on a busy machine is not called a hang.
common=(--no-config --cargo-arg=--locked --jobs "$jobs"
    --timeout-multiplier 3 --minimum-test-timeout 120 --colors never)
for entry in "${excused[@]}" ${known_bugs[@]+"${known_bugs[@]}"} "${never_run[@]}"; do
    common+=(--exclude-re "${entry#* }")
done

# Every entry of the four lists matches as many breaks as it says,
# among all the breaks there are in every crate (not only those
# of this run).
check_lists() {
    local all="$out/every-break.txt" crate glob args bad=false entry want re got
    : >"$all"
    for crate in "${all_crates[@]}"; do
        args=(--no-config --list --colors never --package "$crate")
        files_of "$crate"
        for glob in "${globs[@]}"; do
            args+=(--file "$glob")
        done
        cargo mutants "${args[@]}" >>"$all"
    done
    for entry in "${excused[@]}" ${known_bugs[@]+"${known_bugs[@]}"} "${never_run[@]}" "${hangs[@]}"; do
        want="${entry%% *}"
        re="${entry#* }"
        got="$(grep -Ec -- "$re" "$all" || true)"
        if [ "$got" != "$want" ]; then
            echo "mutants: matches $got breaks, not $want: $re" >&2
            grep -E -- "$re" "$all" >&2 || true
            bad=true
        fi
    done
    if $bad; then
        echo "mutants: the lists in scripts/mutants.sh do not fit the code; nothing was tested" >&2
        exit 1
    fi
    echo "mutants: the lists fit: $(wc -l <"$all" | tr -d ' ') breaks in all," \
        "${#excused[@]} entries excused, ${#known_bugs[@]} known bugs," \
        "${#never_run[@]} never run, ${#hangs[@]} of hangs"
}

check_lists
if $check_only; then
    exit 0
fi

# Run one crate. Leaves its results in $out/<crate>/mutants.out.
run_crate() {
    local crate="$1"
    shift
    local args=("${common[@]}" --package "$crate" --output "$out/$crate" "$@")
    local glob
    files_of "$crate"
    for glob in "${globs[@]}"; do
        args+=(--file "$glob")
    done
    printf '\n== %s\n' "$crate"
    local began=$SECONDS status=0
    cargo mutants "${args[@]}" || status=$?
    echo "mutants: $crate took $((SECONDS - began)) s"
    # 0: every break noticed. 2: some missed. 3: some hung. What
    # was missed or hung is read from the lists below. Anything
    # else is the run itself failing (4: the unbroken tests fail).
    case "$status" in
    0 | 2 | 3) ;;
    *)
        echo "mutants: cargo-mutants failed on $crate (exit $status)" >&2
        exit 1
        ;;
    esac
}

began=$SECONDS
ran=()
if $changed; then
    echo "mutants: only what changed since $base"
    for crate in "${crates[@]}"; do
        paths=()
        files_of "$crate"
        for glob in "${globs[@]}"; do
            paths+=(":(glob)$glob")
        done
        diff="$out/$crate.diff"
        git diff "$base" -- "${paths[@]}" >"$diff"
        # A new file not yet added to git is a change too.
        while IFS= read -r new; do
            git diff --no-index -- /dev/null "$new" >>"$diff" || true
        done < <(git ls-files --others --exclude-standard -- "${paths[@]}")
        if [ -s "$diff" ]; then
            run_crate "$crate" --in-diff "$diff"
            ran+=("$crate")
        fi
    done
    if [ ${#ran[@]} -eq 0 ]; then
        echo "mutants: nothing changed in the crates that are tested this way: nothing was tested"
        exit 0
    fi
else
    for crate in "${crates[@]}"; do
        run_crate "$crate"
        ran+=("$crate")
    done
fi

# A hang is let pass only if it is one of those known to hang.
hang_re=
for entry in "${hangs[@]}"; do
    hang_re="${hang_re:+$hang_re|}${entry#* }"
done
missed="$out/missed.txt"
hung="$out/hung.txt"
: >"$missed"
: >"$hung"
tested=0
for crate in "${ran[@]}"; do
    results="$out/$crate/mutants.out"
    # A diff that touches no code to break leaves no results.
    [ -d "$results" ] || continue
    cat "$results/missed.txt" >>"$missed"
    grep -Ev -- "$hang_re" "$results/timeout.txt" >>"$hung" || true
    count="$(cat "$results"/{caught,missed,timeout,unviable}.txt | wc -l | tr -d ' ')"
    tested=$((tested + count))
done

printf '\nmutants: %s breaks tested in %s s; results in %s\n' "$tested" "$((SECONDS - began))" "$out"
if [ ${#known_bugs[@]} -gt 0 ]; then
    printf '\nmutants: known bugs in shipped code, not run (each goes with its fix):\n'
    for entry in "${known_bugs[@]}"; do
        grep -E -- "${entry#* }" "$out/every-break.txt"
    done
fi
failed=false
if [ -s "$missed" ]; then
    printf '\nmutants: breaks no test noticed (%s):\n' "$(wc -l <"$missed" | tr -d ' ')"
    cat "$missed"
    failed=true
fi
if [ -s "$hung" ]; then
    printf '\nmutants: breaks that hung the tests and are not known to (%s):\n' "$(wc -l <"$hung" | tr -d ' ')"
    cat "$hung"
    failed=true
fi
if $failed; then
    exit 1
fi
if [ "$tested" -eq 0 ]; then
    # Only test code changed, or lines with nothing in them to
    # break. Say what that is worth: nothing was checked.
    printf '\nmutants: no shipped line that can be broken was changed: nothing was tested.\n'
    echo "mutants: (a changed or deleted test is not seen by --changed; the whole run sees it)"
    exit 0
fi
printf '\nmutants: passed\n'
