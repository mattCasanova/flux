#!/usr/bin/env bash
# Builds the trained Flux where the source has changed since it was
# last built, and runs it: `cargo run --release` for the Flux of
# `build-trained.sh`. A build takes about two minutes and opens a
# window of its own for a while; with nothing changed, Flux starts at
# once. What follows the script's name is handed to Flux.
#
#   scripts/run-trained.sh
set -euo pipefail

# Flux's shell starts in the folder this was run from, as with
# `cargo run`: only the build is run from the repository's root.
root=$(cd "$(dirname "$0")/.." && pwd)
(cd "$root" && scripts/build-trained.sh --if-changed)
exec "$root/target/trained/flux" "$@"
