#!/usr/bin/env bash
# The gate: what a change must pass. A commit and a push run the
# fast part. CI runs all of it.
#
#   scripts/gate.sh           everything. CI runs this on a push to
#                             master and on a pull request. It is not
#                             what a commit or a push runs locally.
#   scripts/gate.sh --quick   what the pre-commit hook runs: format,
#                             lints, the rules on the source, and the
#                             fast tests
#   scripts/gate.sh --push    what the pre-push hook runs: the same
#                             fast gate. The slow tests run in CI.
#
# Anything else after the name is refused: a word typed wrong does
# not run some other gate than the one meant.
#
# The full gate goes on, cheapest first: the checks on dependencies,
# the count of copied code (scripts/duplicates.sh), the docs build, the tests, the mutation tests on the lines this
# change touches (scripts/mutants.sh) and, on a Mac with
# FLUX_REQUIRE_GPU=1, the scene pictures before and after
# (scripts/scenes.sh). It ends with what each step took.
#
# Every warning is an error here, the compiler's and clippy's alike.
# Which lints are on is in Cargo.toml (`[workspace.lints]`) and
# clippy.toml; this script only runs them. A rule is loosened there,
# by name and with its reason, never here. Any change to this file
# is itself named in crates/flux-rules/loosened.md, or the rules
# fail.
#
# Every cargo call takes `--locked`: the gate checks the versions in
# Cargo.lock and fails if the lock file would have to change.
#
#   FLUX_BASE=<sha>   the commit to compare with: for the rule that
#                     nothing is loosened quietly, for the mutation
#                     tests and for the scene pictures (CI sets it;
#                     here it is where the branch left origin/master)
#   FLUX_REQUIRE_GPU=1  a GPU must be there: the pixel tests fail
#                     where they would skip, and on a Mac the scene
#                     pictures are compared (CI's macOS job sets it)
#   FLUX_OFFLINE=1    leave out the two steps that need the network
#                     (known advisories, copied code), and say so
set -euo pipefail
cd "$(dirname "$0")/.."

# A git hook runs this script with git's own variables set to the
# repository that ran it: `GIT_DIR` and `GIT_INDEX_FILE` (in a linked
# worktree, its folder under the main `.git`). A test that starts git
# in a scratch folder would inherit them and act on that repository.
# They are taken off before anything runs; the gate's own git finds
# the repository from the folder it runs in.
unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE GIT_PREFIX GIT_COMMON_DIR

mode=full
if [ $# -gt 0 ]; then
    case "$1" in
    --quick) mode=quick ;;
    --push) mode=push ;;
    *)
        echo "gate: \`$1\` is not a way to run the gate (--quick, --push, or nothing for all of it)" >&2
        exit 2
        ;;
    esac
fi
if [ $# -gt 1 ]; then
    echo "gate: one option at most, and \`$*\` is $#" >&2
    exit 2
fi

# A step begins: say so, and note what the one before it took.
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
}
# A step that is left out: it goes in the list all the same, so the
# list does not read as if it ran in no time.
not_run() {
    step_ends
    times="$times$(printf 'not run   %s' "$1")"$'\n'
}

step "format"
cargo fmt --all --check

step "lints, every target, warnings are errors"
cargo clippy --locked --workspace --all-targets -- -D warnings

# The other system Flux must build for. On a Mac this checks the
# Linux build; CI's Linux runner checks it natively above.
# rust-toolchain.toml installs the target, so a Mac without it
# fails, CI's too.
other=x86_64-unknown-linux-gnu
if [ "$(uname -s)" = "Darwin" ]; then
    if rustup target list --installed | grep -qx "$other"; then
        step "lints for Linux"
        cargo clippy --locked --workspace --all-targets --target "$other" -- -D warnings
    else
        echo "gate: the $other target is not installed (rustup target add $other)" >&2
        exit 1
    fi
fi

# What clippy cannot check (file length, what shipped code may
# hold, which crate may depend on which, where each dangerous thing
# may be done, that no error is dropped, and that no rule was
# loosened without saying so) is a crate of tests that read the
# source. The architecture rules are in docs/architecture-rules.md.
step "rules on the source tree"
cargo test --locked -p flux-rules --quiet

# Tests that do not start a shell, ask git, or draw on the GPU, and
# do not drive the whole window. The app's harness, flux-git, the
# terminal's shell tests and the renderer's picture tests are left
# to the full gate, with the mutation tests and the scene pictures.
step "fast tests"
cargo test --locked --quiet \
    -p flux-types -p flux-shell -p flux-input -p flux-mux \
    -p flux-changes -p flux-work -p flux-theme -p flux-config -p flux-cards -p flux-keys \
    -p flux-renderer --lib \
    -p flux-terminal -- \
    --skip bash_e2e:: --skip login_e2e:: --skip setup_line_e2e:: \
    --skip zsh_e2e::
cargo test --locked --quiet -p flux-app --bin flux -- --skip harness::

if [ "$mode" = quick ]; then
    printf '\ngate (quick): passed\n'
    exit 0
fi

# A push runs the same fast gate as a commit. Git opens its
# connection before this hook's caller returns, and the rest of the
# gate can outlast it. CI runs that rest.
if [ "$mode" = push ]; then
    step_ends
    printf '\n== what each step took\n%s' "$times"
    printf '\ngate (push): passed. NOT RUN: the slow tests (the app harness, git, shells, picture tests), dependency checks, copied code, the docs build, mutation tests, scene pictures. CI runs the full gate on a push to master and on a pull request\n'
    exit 0
fi

# The tools below are not part of cargo. CI installs the same
# versions (.github/workflows/ci.yml). One that is missing, or at
# another version, fails the gate here, before the long steps; no
# step is left out for want of it.
need() {
    local said
    if ! said="$(cargo "$1" --version 2>/dev/null)"; then
        echo "gate: cargo-$1 is not installed (cargo install --locked cargo-$1@$2)" >&2
        exit 1
    fi
    # `cargo-deny 0.21.0`, or the bare number: the last word.
    if [ "${said##* }" != "$2" ]; then
        echo "gate: cargo-$1 is $said, and the gate is written against $2 (cargo install --locked cargo-$1@$2)" >&2
        exit 1
    fi
}
need machete 0.9.1
need deny 0.21.0
need mutants 27.1.0

step "no dependency is declared and unused"
cargo machete

# Licences, where packages come from, and known advisories: the
# rules are in deny.toml. The list of advisories is fetched, so that
# one check needs the network.
skipped=""
if [ "${FLUX_OFFLINE:-}" = "1" ]; then
    step "dependencies: licences and sources (FLUX_OFFLINE=1)"
    cargo deny --locked --offline check bans licenses sources
    skipped=" EXCEPT known advisories and copied code, NOT CHECKED (FLUX_OFFLINE=1)"
    echo "gate: FLUX_OFFLINE=1, so known advisories were NOT checked" >&2
    not_run "dependencies: known advisories (FLUX_OFFLINE=1)"
else
    step "dependencies: advisories, licences and sources"
    cargo deny --locked check
fi

# Is the same code in two places? scripts/duplicates.sh counts the
# copied lines and holds them to its two numbers. It fetches jscpd
# with npx (Node), so with FLUX_OFFLINE=1 it checks nothing and says so.
if [ "${FLUX_OFFLINE:-}" = "1" ]; then
    echo "gate: FLUX_OFFLINE=1, so copied code was NOT checked" >&2
    not_run "no copied code (FLUX_OFFLINE=1)"
else
    step "no copied code"
    scripts/duplicates.sh
fi

step "docs build with no warning"
RUSTDOCFLAGS="-D warnings" cargo doc --locked --workspace --no-deps --document-private-items --quiet

step "tests"
cargo test --locked --workspace --quiet

# Can the tests notice a break in the lines this change touches?
# Only the crates and files scripts/mutants.sh names; the whole of
# them is run weekly (.github/workflows/mutants.yml). The base is
# `FLUX_BASE`, as for the tripwire.
step "mutation tests on the lines changed"
scripts/mutants.sh --changed

# Did a picture change that nobody said would? Rendered before and
# after on this machine, so it needs a GPU, and only the Mac's is
# asked for by name.
scenes=""
if [ "${FLUX_REQUIRE_GPU:-}" = "1" ] && [ "$(uname -s)" = "Darwin" ]; then
    step "scene pictures, before and after"
    scripts/scenes.sh
else
    scenes="gate: scene pictures were NOT compared (that is done on a Mac with FLUX_REQUIRE_GPU=1)"
    not_run "scene pictures, before and after (not a Mac with FLUX_REQUIRE_GPU=1)"
fi

step_ends
printf '\n== what each step took\n%s' "$times"
if [ -n "$scenes" ]; then
    echo "$scenes"
fi
printf '\ngate: passed%s\n' "$skipped"
