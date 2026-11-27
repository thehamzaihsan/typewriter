#!/usr/bin/env bash
# Build (release) and run Typewriter from the source tree.
set -euo pipefail
cd "$(dirname "$(readlink -f "${BASH_SOURCE[0]}")")"
exec cargo run --release -- "$@"
