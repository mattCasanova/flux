#!/usr/bin/env bash
# What the gate's scripts share: the commit a change is compared
# with (`flux_base`), and where output may go (`flux_out`, at the
# end). Not run by itself: mutants.sh, scenes.sh and duplicates.sh
# read it with `.`, from the top of the repository.
#
#   flux_base [<name>]   prints the commit's full sha, or says why
#                        there is none and fails
#
# The same answer as the tripwire gives
# (crates/flux-rules/src/tripwire.rs, `base`): <name> if given,
# else `FLUX_BASE` if set, else where HEAD left origin/master. When
# HEAD is on origin/master itself, that is HEAD for work not yet
# committed, and HEAD's first parent for a clean tree (the change is
# the last commit). A name that is empty, all zeros (what a first
# push gives as the commit before it) or not a commit here fails: a
# comparison never passes for want of something to compare with.

flux_base() {
    local named head fork
    if [ $# -gt 0 ]; then
        named="$1"
    elif [ -n "${FLUX_BASE+set}" ]; then
        named="$FLUX_BASE"
    else
        if ! head="$(git rev-parse HEAD)" ||
            ! fork="$(git merge-base HEAD origin/master)"; then
            echo "base: no commit to compare with: that needs git and the branch origin/master." >&2
            echo "base: name one: FLUX_BASE=<sha> (the commit this change started from)" >&2
            return 1
        fi
        if [ "$fork" != "$head" ]; then
            named="$fork"
        elif [ -z "$(git --no-optional-locks status --porcelain)" ]; then
            if ! named="$(git rev-parse HEAD^1)"; then
                echo "base: HEAD has no commit before it; name one: FLUX_BASE=<sha>" >&2
                return 1
            fi
        else
            named="$head"
        fi
    fi
    named="$(printf '%s' "$named" | tr -d '[:space:]')"
    case "$named" in
    '')
        echo "base: the commit to compare with is named by an empty string; name one: FLUX_BASE=<sha>" >&2
        return 1
        ;;
    *[!0]*) ;;
    *)
        echo "base: the commit to compare with is all zeros ($named): there is no commit before this one." >&2
        echo "base: name one: FLUX_BASE=<sha> (the commit this change started from)" >&2
        return 1
        ;;
    esac
    if ! git rev-parse --verify --quiet "$named^{commit}"; then
        echo "base: $named is not a commit in this repository; name one: FLUX_BASE=<sha>" >&2
        return 1
    fi
}

# Where a script's output goes: never inside the repository, and the
# folder is made only once that is known.
#
#   flux_out <dir>   makes <dir> and prints its full path, or says
#                    why not and fails
flux_out() {
    local dir="$1" rest="" top
    case "$dir" in
    /*) ;;
    *) dir="$PWD/$dir" ;;
    esac
    # The part that is there already says where the rest will be.
    while [ ! -d "$dir" ]; do
        case "$(basename "$dir")" in
        . | ..)
            echo "base: $1 has \`..\` in a part that is not there yet; name the folder plainly" >&2
            return 1
            ;;
        esac
        rest="/$(basename "$dir")$rest"
        dir="$(dirname "$dir")"
    done
    dir="$(cd "$dir" && pwd -P)"
    dir="${dir%/}$rest"
    top="$(pwd -P)"
    case "$dir/" in
    "$top"/*)
        echo "base: $dir is inside the repository; output goes elsewhere" >&2
        return 1
        ;;
    esac
    mkdir -p "$dir"
    printf '%s\n' "$dir"
}
