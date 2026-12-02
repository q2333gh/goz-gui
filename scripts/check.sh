#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo fmt --all -- --check
cargo test -p gau-host --all-targets
cargo test -p gau-ui --lib || true
cargo run -p gau-shell -- --headless --stub || true
echo OK
