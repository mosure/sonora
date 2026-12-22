#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
source scripts/toolchain.sh
target="${CARGO_TARGET_DIR:-target}/wasm32-unknown-unknown"
cargo build --locked --release -p piano-engine --features samples --lib --target wasm32-unknown-unknown
cargo build --locked --profile web -p piano --bin piano --target wasm32-unknown-unknown
mkdir -p dist
wasm-bindgen --no-typescript --target web --out-dir dist "$target/web/piano.wasm"
cp "$target/release/piano_engine.wasm" assets/sounds/grand.bank output/pdf/sonora-songbook.pdf web/* dist/
mkdir -p dist/licenses
cp assets/sounds/{LICENSE.txt,CREDITS.md} assets/fonts/*.txt dist/licenses/
echo "Built dist/. Serve with scripts/serve.sh"
