#!/bin/sh
# Default Rust users and each foreign runtime get exactly their own dependencies.
set -eu

tree() {
    cargo tree --locked --edges normal --prefix none --depth 1 -p graaf-packages "$@" |
        awk 'NR > 1 {print $1}' | LC_ALL=C sort
}

test -z "$(tree)"
common=$(printf '%s\n' graaf-bindings graaf-lang schemars serde serde_json)
test "$(tree --features cli)" = "$common"
cargo run --quiet --locked -p graaf-packages --features cli --example codebase-cli -- check examples/codebase/codebase.graaf
test "$(tree --features go)" = "$(printf '%s\n' "$common" thiserror | LC_ALL=C sort)"
test "$(tree --features ruby)" = "$(tree --features go)"
test "$(tree --features generate)" = "$(printf '%s\n' "$common" syn thiserror | LC_ALL=C sort)"
test "$(tree --features python)" = "$(printf '%s\n' "$common" pyo3 | LC_ALL=C sort)"
test "$(tree --features typescript)" = "$(printf '%s\n' "$common" wasm-bindgen | LC_ALL=C sort)"

cargo run --quiet --locked -p graaf-lang --example schema >/dev/null
cargo check --locked -p graaf-lang --features edit
cargo check --locked -p graaf-lang --features analysis
cargo check --locked -p graaf-lang --features proofs
cargo check --locked -p graaf-lang --features diff
production=$(cargo tree --locked --edges normal --prefix none -p graaf-lang)
if printf '%s\n' "$production" | grep -E '^(graaf-(bindings|packages|benchmarks|edit|analysis|diff)|pyo3|schemars|wasm-bindgen|clap|pest|criterion|dhat) '; then
    echo "Unexpected dependency in the default reader" >&2
    exit 1
fi
