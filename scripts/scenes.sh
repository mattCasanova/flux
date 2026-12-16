#!/usr/bin/env bash
# Scene pictures: does this change move a pixel nobody said it would?
#
# The renderer's scene test (crates/flux-renderer/tests/scenes.rs)
# draws its screens in fixed states and writes each as a PNG. This
# renders them twice on this machine, from the commit the change
# started from and from this tree, and compares the two sets file
# by file (by SHA-256). No picture is stored in the repository and
# there is no tolerance: the pictures are the same to the byte from
# run to run on one machine, and on one machine only.
#
#   scripts/scenes.sh [<base>]   what the gate runs. <base> is by
#                                default `FLUX_BASE`, else where the
#                                branch left origin/master
#                                (scripts/base.sh); the work in the
#                                tree is included
#   scripts/scenes.sh --report [<base>]
#                                what CI runs once a week, over many
#                                changes at once: see below
#   scripts/scenes.sh --inputs   print what a picture is made from,
#                                a path a line, and stop
#
# A scene on one side only is listed ("new scene", "scene gone") and
# passes. A scene on both sides that differs fails, unless this
# change says it was meant: a new line in
# crates/flux-renderer/tests/scenes/changed.md that names it (the
# line's form is in that file). A new line there that names no
# scene that differs fails too, and so does one that would excuse
# every scene. A base that has no scenes test is said and passes.
#
# With --report every scene is drawn whatever changed, and only one
# thing fails: a scene that differs and that no line added since the
# base names. A line that names nothing that differs (a picture that
# changed and changed back), a line of the wrong form and a line
# lost since the base are printed as notes. So a week of changes can
# be looked at in one run without a false alarm.
#
# The base is checked out into a git worktree under $TMPDIR, removed
# at the end whatever happens. It is built into a folder of its own
# (`scenes-base` inside this tree's target folder), not into the
# target folder itself: cargo gives a crate the same file names in
# both trees, so after a shared build this tree would run the base's
# code and call it fresh. The folder is kept between runs, so only
# the first run builds the base's dependencies.
#
# Nothing is drawn when nothing a picture is made from differs from
# the base. That is, as `--inputs` prints it:
#   - the crates of this workspace that flux-renderer is built and
#     tested from, whole, build scripts and tests included (asked of
#     `cargo tree`, not written down here; the scenes themselves are
#     in the renderer's tests);
#   - every file outside those crates that their code embeds with
#     `include_str!`, `include_bytes!` and the like (the shader, the
#     icon font), found by reading the code;
#   - Cargo.lock, the top Cargo.toml, rust-toolchain.toml and this
#     script.
# A file under those that git does not know yet counts as a
# difference. The run then says what it compared and passes. This
# rests on one claim: the same sources, embedded files, lock file
# and compiler draw the same pictures. Two things hold the claim up.
# A rule (crates/flux-rules/src/embedded.rs) finds the embedded
# files its own way and fails if one is not on the list. And CI
# draws everything once a week (.github/workflows/mutants.yml), so a
# wrong skip does not stay hidden longer than that.
#
#   FLUX_SCENES_ALWAYS=1   draw and compare whatever changed
#   FLUX_SCENES_OUT=<dir>  where pictures go (default: a new folder
#                          under $TMPDIR; never inside the
#                          repository). A set is about 5 GB, so the
#                          base's is removed once summed and this
#                          tree's at the end. What is left is this
#                          tree's pictures of the scenes that fail,
#                          in <dir>/failed.
#   FLUX_SCENES_KEEP=1     remove nothing: both sets stay whole, in
#                          <dir>/base and <dir>/head
#
# Needs a GPU (it sets FLUX_REQUIRE_GPU=1, so a machine with none
# fails here and does not pass by drawing nothing).
set -euo pipefail
export LC_ALL=C
cd "$(dirname "$0")/.."
# shellcheck source=scripts/base.sh
. scripts/base.sh

declared=crates/flux-renderer/tests/scenes/changed.md
scenes_test=crates/flux-renderer/tests/scenes.rs
top="$(pwd -P)"

# The files the Rust code under the folders named embeds, each as a
# path from the top of the repository. One that points outside the
# repository is printed with `../` in front.
embedded() {
    # shellcheck disable=SC2016 # perl's own variables, not the shell's
    find "$@" -name '*.rs' -print0 | xargs -0 perl -0777 -ne '
        while (/\binclude_\w+\s*!\s*[(\[{]\s*"([^"\\]+)"/g) {
            my ($dir, $named, $outside, @parts) = ($ARGV, $1, 0);
            $dir =~ s{[^/]*$}{};
            for my $part (split m{/}, "$dir$named") {
                if ($part eq "..") {
                    if (@parts) { pop @parts } else { $outside = 1 }
                } elsif ($part ne "." && $part ne "") {
                    push @parts, $part;
                }
            }
            print(($outside ? "../" : ""), join("/", @parts), "\n");
        }' | sort -u
}

# What a picture is made from, a path a line; fails if it cannot
# be told.
inputs() {
    local listed path crate found crates=()
    listed="$(cargo tree --locked -p flux-renderer -e normal,build,dev --prefix none |
        sed -n 's|^[^ ]* v[^ ]* (\(/[^)]*\)).*$|\1|p' | sort -u)" || return 1
    [ -n "$listed" ] || return 1
    while IFS= read -r path; do
        case "$path" in
        "$top"/*) crates+=("${path#"$top"/}") ;;
        *) return 1 ;;
        esac
    done <<<"$listed"
    printf '%s\n' "${crates[@]}"
    found="$(embedded "${crates[@]}")" || return 1
    while IFS= read -r path; do
        [ -n "$path" ] || continue
        case "$path" in
        ../*) return 1 ;;
        esac
        # One inside a crate above is compared with its crate.
        for crate in "${crates[@]}"; do
            case "$path" in
            "$crate"/*) continue 2 ;;
            esac
        done
        printf '%s\n' "$path"
    done <<<"$found"
    printf '%s\n' Cargo.lock Cargo.toml rust-toolchain.toml scripts/scenes.sh
}

report=false
case "${1:-}" in
--inputs)
    if [ $# -ne 1 ] || ! inputs; then
        echo "scenes: what a picture is made from could not be told (or: usage: scripts/scenes.sh --inputs)" >&2
        exit 1
    fi
    exit 0
    ;;
--report)
    report=true
    shift
    ;;
esac
if [ $# -gt 1 ]; then
    echo "usage: scripts/scenes.sh [--report] [<base>] | --inputs" >&2
    exit 2
fi
if [ $# -eq 1 ]; then
    base="$(flux_base "$1")"
else
    base="$(flux_base)"
fi

if ! git cat-file -e "$base:$scenes_test" 2>/dev/null; then
    echo "scenes: $base has no $scenes_test: there is nothing to compare with."
    echo "scenes: passed (not compared)"
    exit 0
fi

if ! $report && [ "${FLUX_SCENES_ALWAYS:-}" != "1" ]; then
    if listed="$(inputs)"; then
        paths=()
        while IFS= read -r path; do
            paths+=("$path")
        done <<<"$listed"
        if git diff --quiet "$base" -- "${paths[@]}" &&
            [ -z "$(git ls-files --others --exclude-standard -- "${paths[@]}")" ]; then
            echo "scenes: nothing a picture is made from differs from $base (compared: ${paths[*]})."
            echo "scenes: passed (no picture was drawn; FLUX_SCENES_ALWAYS=1 draws them all the same)"
            exit 0
        fi
    else
        echo "scenes: what a picture is made from could not be told; drawing in full" >&2
    fi
fi

# A run that was killed outright left its worktree on git's list.
# One of ours (`flux-scenes.*`/tree) whose folder is gone, or whose
# run is no longer alive, is taken off, and its pictures with it.
stale=false
while IFS= read -r old; do
    case "$old" in
    */flux-scenes.*/tree) ;;
    *) continue ;;
    esac
    old_work="${old%/tree}"
    if [ -d "$old" ]; then
        if [ -f "$old_work/pid" ] && ps -p "$(cat "$old_work/pid")" >/dev/null 2>&1; then
            continue
        fi
        echo "scenes: removing what a killed run left: $old_work"
        git worktree remove --force "$old" || rm -r -- "$old"
        rm -r -- "$old_work"
    else
        echo "scenes: taking a killed run's worktree off git's list: $old"
    fi
    stale=true
done < <(git worktree list --porcelain | sed -n 's/^worktree //p')
if $stale; then
    git worktree prune
fi

keep_all=false
[ "${FLUX_SCENES_KEEP:-}" = "1" ] && keep_all=true
own_out=true
if [ -n "${FLUX_SCENES_OUT:-}" ]; then
    own_out=false
    # Checked to be outside the repository before it is made.
    if ! out="$(flux_out "$FLUX_SCENES_OUT")"; then
        exit 2
    fi
    if [ -e "$out/failed" ]; then
        echo "scenes: $out/failed is there from an earlier run; look at it, then remove it" >&2
        exit 2
    fi
fi
work="$(mktemp -d "${TMPDIR:-/tmp}/flux-scenes.XXXXXX")"
work="$(cd "$work" && pwd -P)"
echo $$ >"$work/pid"
tree="$work/tree"
if $own_out; then
    out="$work/out"
    case "$out/" in
    "$top"/*)
        echo "scenes: \$TMPDIR is inside the repository; pictures go elsewhere (FLUX_SCENES_OUT=<dir>)" >&2
        rm -r -- "$work"
        exit 2
        ;;
    esac
fi

# Runs however the script ends: the worktree goes, and so do the
# pictures nobody asked to keep.
cleanup() {
    local status=$? side
    trap - EXIT
    if [ -d "$tree" ] && ! git worktree remove --force "$tree"; then
        echo "scenes: git could not remove the worktree $tree; removing the folder" >&2
        rm -r -- "$tree" || true
        # No entry is left on git's list for a folder that is gone.
        git worktree prune || true
    fi
    if ! $keep_all; then
        for side in base head; do
            if [ -d "$out/$side" ]; then
                rm -r -- "${out:?}/$side"
            fi
        done
    fi
    if ! $own_out || { ! $keep_all && [ ! -d "$out/failed" ]; }; then
        rm -r -- "$work"
    fi
    exit "$status"
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

# Render the scenes of the source tree $1 into the folder $3,
# building in the target folder $2.
render() {
    if [ -e "$3" ] && [ -n "$(ls -A "$3")" ]; then
        echo "scenes: $3 is not empty; old pictures would be taken for new" >&2
        exit 2
    fi
    mkdir -p "$3"
    (cd "$1" && FLUX_REQUIRE_GPU=1 FLUX_SCENES_DIR="$3" CARGO_TARGET_DIR="$2" \
        cargo test --locked --release -p flux-renderer --test scenes --quiet)
    if [ -z "$(ls -A "$3")" ]; then
        echo "scenes: the scenes test of $1 passed and wrote nothing" >&2
        exit 1
    fi
}

# The files of the folder $1, a line each: name, space, SHA-256;
# sorted by name.
sums() {
    local bad
    bad="$(cd "$1" && find . -name '*[[:space:]]*' | head -n 1)"
    if [ -n "$bad" ]; then
        echo "scenes: a scene's name has a space in it: $bad" >&2
        exit 1
    fi
    (cd "$1" && find . -type f -print0 | xargs -0 shasum -a 256) |
        sed 's|^\([0-9a-f]*\)  \./\(.*\)$|\2 \1|' | sort
}

target="${CARGO_TARGET_DIR:-$top/target}"
case "$target" in
/*) ;;
*) target="$top/$target" ;;
esac
began=$SECONDS

printf '\n== scenes of %s (the base)\n' "$base"
git worktree add --quiet --detach "$tree" "$base"
render "$tree" "$target/scenes-base" "$out/base"
sums "$out/base" >"$work/base.sums"
git worktree remove --force "$tree"
if ! $keep_all; then
    rm -r -- "$out/base"
fi
echo "scenes: the base took $((SECONDS - began)) s"

began=$SECONDS
printf '\n== scenes of this tree\n'
render "$top" "$target" "$out/head"
sums "$out/head" >"$work/head.sums"
echo "scenes: this tree took $((SECONDS - began)) s"

cut -d' ' -f1 "$work/base.sums" >"$work/base.names"
cut -d' ' -f1 "$work/head.sums" >"$work/head.names"
comm -13 "$work/base.names" "$work/head.names" >"$work/new.txt"
comm -23 "$work/base.names" "$work/head.names" >"$work/gone.txt"
join "$work/base.sums" "$work/head.sums" | awk '$2 != $3 { print $1 }' >"$work/differ.txt"
count() {
    wc -l <"$1" | tr -d ' '
}

printf '\nscenes: %s on the base, %s on this tree; %s differ, %s new, %s gone\n' \
    "$(count "$work/base.names")" "$(count "$work/head.names")" \
    "$(count "$work/differ.txt")" "$(count "$work/new.txt")" "$(count "$work/gone.txt")"
sed 's/^/scenes: new scene: /' "$work/new.txt"
sed 's/^/scenes: scene gone: /' "$work/gone.txt"

# The record: lines that start with `- `. Those not at the base
# are this change's. Those at the base must all still be here.
record() {
    grep '^- ' || true
}
if [ -f "$declared" ]; then
    record <"$declared" >"$work/lines-now.txt"
else
    : >"$work/lines-now.txt"
fi
if git cat-file -e "$base:$declared" 2>/dev/null; then
    git show "$base:$declared" | record >"$work/lines-base.txt"
else
    : >"$work/lines-base.txt"
fi
grep -Fxv -f "$work/lines-base.txt" "$work/lines-now.txt" >"$work/lines-new.txt" || true
grep -Fxv -f "$work/lines-now.txt" "$work/lines-base.txt" >"$work/lines-lost.txt" || true

# Something wrong with the record. It fails the run, but for
# --report, where it is a note: there only a scene that differs
# with no line to name it fails.
failed=false
fault() {
    if $report; then
        echo "scenes: note: $1"
    else
        echo "scenes: $1" >&2
        failed=true
    fi
}

if [ -s "$work/lines-lost.txt" ]; then
    fault "lines of $declared that were there at the base were edited or removed:"
    sed 's/^/  /' "$work/lines-lost.txt"
fi

# How many of the names in the file $2 the glob $1 matches; with a
# third argument the matches are added to that file.
matches() {
    local scene hits=0
    while IFS= read -r scene; do
        # shellcheck disable=SC2254 # the pattern is a glob on purpose
        case "$scene" in
        $1)
            hits=$((hits + 1))
            if [ $# -eq 3 ]; then
                printf '%s\n' "$scene" >>"$3"
            fi
            ;;
        esac
    done <"$2"
    printf '%s\n' "$hits"
}

# Each new line: `- <name or glob>: <why, three words or more>`. It
# must name at least one scene that differs, and not every scene
# there is.
: >"$work/meant.txt"
every="$(count "$work/head.names")"
while IFS= read -r line; do
    rest="${line#- }"
    pattern="${rest%%: *}"
    why="${rest#*: }"
    if [ "$pattern" = "$rest" ] || [ -z "$pattern" ] ||
        [ -n "$(printf '%s' "$pattern" | tr -d 'A-Za-z0-9._@*?-')" ]; then
        fault "not of the form \`- <scene file or glob>: <why>\`: $line"
        continue
    fi
    if [ "$(printf '%s' "$why" | wc -w)" -lt 3 ]; then
        fault "the why is under three words: $line"
        continue
    fi
    # The scene's own name is the part before `@`. All `*` and `?`
    # there names no scene, it names them all.
    if [ -z "$(printf '%s' "${pattern%%@*}" | tr -d '*?')" ]; then
        fault "names no scene by any letter of its name, so it would excuse them all: $line"
        continue
    fi
    if [ "$(matches "$pattern" "$work/head.names")" = "$every" ]; then
        fault "matches every scene there is, so it would excuse them all: $line"
        continue
    fi
    if [ "$(matches "$pattern" "$work/differ.txt" "$work/meant.txt")" = "0" ]; then
        fault "names no scene that differs: $line"
    fi
done <"$work/lines-new.txt"

sort -u "$work/meant.txt" >"$work/meant.sorted"
comm -23 "$work/differ.txt" "$work/meant.sorted" >"$work/unmeant.txt"
if [ -s "$work/meant.sorted" ]; then
    printf '\nscenes: differ, and a line of %s since the base says so (%s):\n' "$declared" "$(count "$work/meant.sorted")"
    sed 's/^/  /' "$work/meant.sorted"
fi
if [ -s "$work/unmeant.txt" ]; then
    {
        printf '\nscenes: differ from %s, and no new line of %s names them (%s):\n' \
            "$base" "$declared" "$(count "$work/unmeant.txt")"
        sed 's/^/  /' "$work/unmeant.txt"
        echo "scenes: if the change was meant, add a line for each (the form is in that file)"
    } >&2
    failed=true
fi

if $keep_all; then
    echo "scenes: both sets of pictures are in $out"
elif [ -s "$work/unmeant.txt" ]; then
    # Keep this tree's pictures of what failed, and only those.
    mkdir "$out/failed"
    while IFS= read -r scene; do
        mv "$out/head/$scene" "$out/failed/$scene"
    done <"$work/unmeant.txt"
    echo "scenes: this tree's pictures of them are in $out/failed" >&2
    echo "scenes: (FLUX_SCENES_KEEP=1 keeps both sides whole, to look at one beside the other)" >&2
fi

if $failed; then
    printf '\nscenes: FAILED\n' >&2
    exit 1
fi
printf '\nscenes: passed\n'
