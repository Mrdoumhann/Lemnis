#!/usr/bin/env bash
# The core's tests: its maths, and the compositor used in a headless GNOME Shell.
set -euo pipefail
cd "$(dirname "$0")"
cargo test --quiet
cargo build --quiet
RUST_BACKTRACE=1 ../tools/headless/run.sh "$PWD/tests/shell.js"
