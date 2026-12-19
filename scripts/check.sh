#!/usr/bin/env bash
# Every warning is an error here; a build in progress only warns.
set -euo pipefail

cd "$(git rev-parse --show-toplevel)"

mode=all
case "${1:-}" in
    "") ;;
    --commit) mode=commit ;;
    *)
        echo "check: \`$1\` is not a way to run the checks (--commit, or nothing for all of them)" >&2
        exit 2
        ;;
esac

step() {
    echo "==> $*"
    "$@"
}

step cargo fmt --all --check
step cargo clippy --workspace --all-targets --locked -- -D warnings
step cargo test --workspace --locked --quiet

if [ "$mode" = commit ]; then
    exit 0
fi

step cargo clippy --workspace --all-targets --locked --target x86_64-unknown-linux-gnu -- -D warnings
# The pixel tests skip where there is no GPU; here a missing GPU fails.
step env FLUX_REQUIRE_GPU=1 cargo test -p flux-renderer --test capture --locked --quiet
step cargo machete
# Reads the advisory list from the network: outside Claude Code's sandbox.
step cargo deny --locked check
echo "==> all checks passed"
