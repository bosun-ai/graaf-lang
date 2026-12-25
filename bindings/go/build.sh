#!/bin/sh
set -eu
cd "$(dirname "$0")/../.."
cargo build --locked --release -p graaf-packages --features go --target wasm32-wasip1 --bin graaf-go
cp "${CARGO_TARGET_DIR:-target}/wasm32-wasip1/release/graaf-go.wasm" bindings/go/graaf.wasm
