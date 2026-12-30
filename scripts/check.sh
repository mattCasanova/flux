#!/usr/bin/env bash
# Every warning is an error here; a build in progress only warns.
# One exception: a file is told it is getting long before it is too
# long, so the split is planned and not forced.
#
# A git hook runs this with GIT_DIR and GIT_INDEX_FILE set. A test
# that starts git in a scratch folder would inherit them and act on
# this repository.
set -euo pipefail
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE GIT_PREFIX GIT_COMMON_DIR

long_file=400
longest_file=500

cd "$(git rev-parse --show-toplevel)"

mode=all
case "${1:-}" in
    "") ;;
    --commit) mode=commit ;;
    --push) mode=push ;;
    *)
        echo "check: \`$1\` is not a way to run the checks (--commit, --push, or nothing for all of them)" >&2
        exit 2
        ;;
esac

times=""
current=""
step_began=0
step_ends() {
    if [ -n "$current" ]; then
        times="$times$(printf '%6s s  %s' "$((SECONDS - step_began))" "$current")"$'\n'
    fi
    current=""
}
step() {
    step_ends
    current="$1"
    step_began=$SECONDS
    printf '\n== %s\n' "$1"
    shift
    "$@"
}
not_run() {
    step_ends
    times="$times$(printf 'not run   %s' "$1")"$'\n'
}

need_gitleaks() {
    if ! command -v gitleaks >/dev/null 2>&1; then
        echo "check: gitleaks is not installed (brew install gitleaks)" >&2
        exit 1
    fi
}

gitleaks_staged() {
    need_gitleaks
    gitleaks git --pre-commit --staged --redact
}

gitleaks_tree() {
    need_gitleaks
    gitleaks detect --source . --redact
}

file_lengths() {
    local too_long=0 file lines
    while IFS= read -r file; do
        # Tests are not counted: many of them is no fault.
        lines=$(awk '
            /^(pub(\([a-z]+\))? )?mod tests( \{|;)/ && before ~ /^#\[cfg\(test\)\]/ { n--; exit }
            { n++; before = $0 }
            END { print n + 0 }
        ' "$file")
        if [ "$lines" -gt "$longest_file" ]; then
            echo "check: $file has $lines lines of code; the most a file may have is $longest_file" >&2
            too_long=1
        elif [ "$lines" -gt "$long_file" ]; then
            echo "check: warning: $file has $lines lines of code, past $long_file; at $longest_file this fails" >&2
        fi
    done < <(git ls-files --cached --others --exclude-standard -- 'crates/*/src/*.rs')
    return "$too_long"
}

# `flux-core` holds copies of the compiler's version, the lints and
# the hooks, and this repo's are the source. Where the core is checked
# out beside this one, its own script says where a copy has come to
# differ, so a change made here is seen here and not at the core's
# next commit. It only warns: the core follows Flux, and is a step
# behind while a change is being made (Matt, 2026-12-30).
core_copies() {
    local here=$PWD core="${FLUX_CORE_CHECKOUT:-$PWD/../flux-core}"
    if [ ! -x "$core/scripts/drift.sh" ]; then
        echo "check: flux-core is not checked out beside this repo: its copies of these checks are not compared"
        return 0
    fi
    if ! (cd "$core" && FLUX_CHECKOUT="$here" scripts/drift.sh); then
        echo "check: warning: flux-core's compiler or lints are not these: copy the change there" >&2
    fi
}

# Commit and push run the tests in src/ and on the binary. The
# thorough tests in each crate's tests/ folder run in CI.
fast_tests() {
    cargo test --workspace --locked --quiet --lib --bins
}

all_tests() {
    # One run. The pixel tests and the shell tests skip where no GPU
    # or PTY opens, unless the require flags are set.
    if [ "$(uname -s)" = Darwin ]; then
        env FLUX_REQUIRE_GPU=1 FLUX_REQUIRE_PTY=1 cargo test --workspace --locked --quiet
    else
        env FLUX_REQUIRE_PTY=1 cargo test --workspace --locked --quiet
    fi
}

linux_clippy() {
    cargo clippy --workspace --all-targets --locked --target x86_64-unknown-linux-gnu -- -D warnings
}

print_times() {
    step_ends
    printf '\n== what each step took\n%s' "$times"
}

if [ "$mode" = commit ]; then
    step "gitleaks (staged)" gitleaks_staged
else
    step "gitleaks" gitleaks_tree
fi
step "file lengths" file_lengths
step "flux-core's copies of these checks" core_copies
step "format" cargo fmt --all --check
step "lints" cargo clippy --workspace --all-targets --locked -- -D warnings

if [ "$mode" = commit ] || [ "$mode" = push ]; then
    step "fast tests" fast_tests
    print_times
    echo "check ($mode): passed. CI runs the tests in each crate's tests/ folder, cargo machete and cargo deny."
    exit 0
fi

step "tests" all_tests

if [ "$(uname -s)" = Darwin ]; then
    step "lints for Linux" linux_clippy
else
    not_run "lints for Linux (this machine is Linux)"
fi

step "no dependency is declared and unused" cargo machete
# Reads the advisory list from the network: outside Claude Code's sandbox.
step "dependencies: advisories, licences and sources" cargo deny --locked check
print_times
echo "check: passed"
