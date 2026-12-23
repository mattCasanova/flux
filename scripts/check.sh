#!/usr/bin/env bash
# Every warning is an error here; a build in progress only warns.
# One exception: a file is told it is getting long before it is too
# long, so the split is planned and not forced.
set -euo pipefail

long_file=400
longest_file=500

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

step file_lengths
step cargo fmt --all --check
step cargo clippy --workspace --all-targets --locked -- -D warnings
step cargo test --workspace --locked --quiet

if [ "$mode" = commit ]; then
    exit 0
fi

step cargo clippy --workspace --all-targets --locked --target x86_64-unknown-linux-gnu -- -D warnings
# The pixel tests skip where there is no GPU; here a missing GPU fails.
step env FLUX_REQUIRE_GPU=1 cargo test --workspace --test capture --locked --quiet
# The tests that start a shell skip where no PTY opens; here that fails.
step env FLUX_REQUIRE_PTY=1 cargo test --workspace --test pty --locked --quiet
step cargo machete
# Reads the advisory list from the network: outside Claude Code's sandbox.
step cargo deny --locked check
echo "==> all checks passed"
