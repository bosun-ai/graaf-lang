#!/bin/sh
# Run the programs readers copy from the README and the schema guide.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
# Keep module lookup inside the installed npm consumer or the extracted Go module.
base=$(cd "${2:-${TMPDIR:-/tmp}}" && pwd)
work=$(mktemp -d "$base/quickstart.XXXXXX")
trap 'rm -rf -- "$work"' EXIT
cd "$work"

language=$1
case "$language" in
    rust)
        cargo init --quiet --bin --name quickstart --vcs none
        cargo add --quiet --offline --path "$root" --features proofs,runtime
        cargo add --quiet --offline serde --features derive
        language=rust,no_run
        program=src/main.rs
        set -- cargo run --quiet --offline
        ;;
    python) program=main.py; set -- python main.py ;;
    ts) program=main.mts; set -- node main.mjs ;;
    go) program=main.go; set -- go run main.go ;;
    ruby) program=main.rb; set -- ruby main.rb ;;
    *) exit 2 ;;
esac

example() {
    awk -v fence='```'"$language" '
        /^```/ && printing { exit }
        printing { print }
        $0 == fence { printing = 1 }
    ' "$1" > "$program"
    if test "$language" = ts; then
        types="$root/bindings/typescript/node_modules"
        "$types"/.bin/tsc --ignoreConfig --strict --module NodeNext --target ES2022 \
            --typeRoots "$types/@types" --types node "$program"
    fi
}

example "$root/README.md"
awk '/^Dag \{$/ { printing = 1 } printing { print } printing && /^}/ { exit }' "$root/README.md" > review.graaf
actual=$("$@")
test "$actual" = 'start -> ship'
grep -v '^    start -> ship$' review.graaf > fixed.graaf
mv fixed.graaf review.graaf
actual=$("$@")
test "$actual" = 'proven'

example "$root/docs/runtime.md"
cp "$root/examples/runtime/"*.graaf .
actual=$("$@")
test "$actual" = 'declares'
# Identical program and document, different schema. No regeneration required.
sed 's/"u32"/"String"/' codebase.schema.graaf > changed.graaf
mv changed.graaf codebase.schema.graaf
if "$@" > output 2>&1; then
    echo "Expected the changed schema to reject the line number" >&2
    exit 1
fi
grep -Fq 'edges[1].relation.declares.line' output
grep -Fq 'example.graaf' output
