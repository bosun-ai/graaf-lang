#!/bin/sh
# Run the program readers copy from the root README against both graph revisions.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
# Keep module lookup inside the installed npm consumer or the extracted Go module.
base=$(cd "${2:-${TMPDIR:-/tmp}}" && pwd)
work=$(mktemp -d "$base/quickstart.XXXXXX")
trap 'rm -rf -- "$work"' EXIT
cd "$work"

block() {
    awk -v fence='```'"$1" '
        /^```/ && printing { exit }
        printing { print }
        $0 == fence { printing = 1 }
    ' "$root/README.md"
}

awk '/^Dag \{$/ { printing = 1 } printing { print } printing && /^}/ { exit }' "$root/README.md" > review.graaf

case "$1" in
    rust)
        cargo init --quiet --bin --name quickstart --vcs none
        cargo add --quiet --offline --path "$root" --features proofs
        cargo add --quiet --offline serde --features derive
        block rust,no_run > src/main.rs
        set -- cargo run --quiet --offline
        ;;
    python)
        block python > main.py
        set -- python main.py
        ;;
    ts)
        block ts > main.mts
        "$root"/bindings/typescript/node_modules/.bin/tsc --ignoreConfig --strict --module NodeNext --target ES2022 main.mts
        set -- node main.mjs
        ;;
    go)
        block go > main.go
        set -- go run main.go
        ;;
    ruby)
        block ruby > main.rb
        set -- ruby main.rb
        ;;
    *) exit 2 ;;
esac

actual=$("$@")
test "$actual" = 'start -> ship'
grep -v '^    start -> ship$' review.graaf > fixed.graaf
mv fixed.graaf review.graaf
actual=$("$@")
test "$actual" = 'proven'
