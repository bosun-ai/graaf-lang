#!/bin/sh
# Each package embeds the Rust reader. Both use the same in-memory WASI command.
set -eu
cd "$(dirname "$0")/.."
case "$1" in
    go)
        destination=bindings/go
        # Go compiles methods beside their receivers. Link the source for local builds.
        (cd "$destination" && ln -sf codegen/_api.go codegen.go)
        mkdir -p "$destination/testdata"
        cp bindings/fixtures/* "$destination/testdata/"
        ;;
    ruby) destination=bindings/ruby/lib/graaf ;;
    *) echo "Use go or ruby" >&2; exit 1 ;;
esac
cargo build --locked --release -p graaf-packages --features "$1" --target wasm32-wasip1 --bin graaf-wasi
cp "${CARGO_TARGET_DIR:-target}/wasm32-wasip1/release/graaf-wasi.wasm" "$destination/graaf.wasm"
mkdir -p "bindings/$1/guides"
cp docs/*.md "bindings/$1/guides/"
