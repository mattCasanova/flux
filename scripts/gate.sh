#!/usr/bin/env bash
# The gate: what a change must pass to be committed or merged.
#
#   scripts/gate.sh           everything (run before a merge, and by CI)
#   scripts/gate.sh --quick   what the pre-commit hook runs: all but
#                             Flux's own tests, the docs build and
#                             the checks on dependencies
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
#   FLUX_BASE=<sha>   the commit to compare with, for the rule that
#                     nothing is loosened quietly (CI sets it; here
#                     it is where the branch left origin/master)
#   FLUX_OFFLINE=1    leave out the one step that needs the network
#                     (known advisories), and say so
set -euo pipefail
cd "$(dirname "$0")/.."

quick=false
[ "${1:-}" = "--quick" ] && quick=true

step() {
    printf '\n== %s\n' "$1"
}

step "format"
cargo fmt --all --check

step "lints, every target, warnings are errors"
cargo clippy --locked --workspace --all-targets -- -D warnings

# The other system Flux must build for. On a Mac this checks the
# Linux build; CI's Linux runner checks it natively above.
other=x86_64-unknown-linux-gnu
if [ "$(uname -s)" = "Darwin" ]; then
    if rustup target list --installed | grep -qx "$other"; then
        step "lints for Linux"
        cargo clippy --locked --workspace --all-targets --target "$other" -- -D warnings
    elif [ -n "${CI:-}" ]; then
        # CI's Linux runner does this natively.
        echo "gate: no $other target on this runner; the Linux runner checks it"
    else
        echo "gate: the $other target is not installed (rustup target add $other)" >&2
        exit 1
    fi
fi

# The tab and pane model must build with no window or GPU package
# anywhere beneath it, direct or not.
step "the model crate stays free of the GUI"
if cargo tree --locked -p flux-mux -e normal | grep -E 'winit|wgpu|cosmic-text|arboard|flux-renderer|flux-app'; then
    echo "gate: flux-mux must not depend on a window or GPU package" >&2
    exit 1
fi

# What clippy cannot check (file length, what shipped code may
# hold, and that no rule was loosened without saying so) is a crate
# of tests that read the source.
step "rules on the source tree"
cargo test --locked -p flux-rules --quiet

if $quick; then
    printf '\ngate (quick): passed\n'
    exit 0
fi

step "docs build with no warning"
RUSTDOCFLAGS="-D warnings" cargo doc --locked --workspace --no-deps --document-private-items --quiet

step "tests"
cargo test --locked --workspace --quiet

# The two tools below are not part of cargo. CI installs the same
# versions (.github/workflows/ci.yml).
need() {
    if ! cargo "$1" --version >/dev/null 2>&1; then
        echo "gate: cargo-$1 is not installed (cargo install --locked cargo-$1@$2)" >&2
        exit 1
    fi
}

step "no dependency is declared and unused"
need machete 0.9.1
cargo machete

# Licences, where packages come from, and known advisories: the
# rules are in deny.toml. The list of advisories is fetched, so that
# one check needs the network.
need deny 0.21.0
skipped=""
if [ "${FLUX_OFFLINE:-}" = "1" ]; then
    step "dependencies: licences and sources (FLUX_OFFLINE=1)"
    cargo deny --locked --offline check bans licenses sources
    skipped=" EXCEPT known advisories, NOT CHECKED (FLUX_OFFLINE=1)"
    echo "gate: FLUX_OFFLINE=1, so known advisories were NOT checked" >&2
else
    step "dependencies: advisories, licences and sources"
    cargo deny --locked check
fi

printf '\ngate: passed%s\n' "$skipped"
