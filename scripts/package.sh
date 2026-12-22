#!/usr/bin/env bash
# Build both targets before assembling the local archives.
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/toolchain.sh
cargo build --release --locked --bin piano
./scripts/web.sh
exec python3 scripts/package.py
