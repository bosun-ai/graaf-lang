#!/bin/sh
# Use one runner and one fresh Criterion directory for both revisions.
set -eu
base=$(git rev-parse --verify "${1:?Provide a base revision}^{commit}")
out=${2:?Provide a new output directory}
mkdir -p "$(dirname "$out")"
mkdir "$out"
out=$(cd "$out" && pwd)
export CRITERION_HOME="$out/samples"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
work=$(mktemp -d)
trap 'rm -rf -- "${work:?}"' EXIT
git archive "$base" | tar -xf - -C "$work"
{
    echo "base $base"
    echo "checkout $(git rev-parse HEAD)"
    rustc -Vv
} > "$out/revisions.txt"

measure() {
    cargo bench --locked -p graaf-benchmarks --all-features --bench parsers --bench graphs -- \
        '^(checked/handwritten|graph/(open|format-document))/(chain-10000|code-10000)$' \
        --warm-up-time 1 --measurement-time 3 --sample-size 20 --noplot "$@" base
}

# On the first run the base only has the checked reader.
(cd "$work" && measure --save-baseline) > "$out/base.txt"
measure --baseline-lenient > "$out/change.txt"
for case in chain-10000 code-10000; do
    test -s "$CRITERION_HOME/checked/handwritten/$case/change/estimates.json"
done
(cd "$work" && cargo run --release --locked -p graaf-benchmarks --example heap) > "$out/base-heap.csv"
cargo run --release --locked -p graaf-benchmarks --example heap --features edit -- \
    editor chain-10000 code-10000 > "$out/heap.csv"
python3 crates/graaf-benchmarks/report.py "$CRITERION_HOME" < "$out/heap.csv" > "$out/measurements.csv"
awk -F, '
    NR > 1 && (NF != 11 || $4 != 20 || $6 > $5 || $7 < $5 || $11 <= 0 || $11 > $10 || $10 > $9) {
        print "Invalid measurement", $1
        exit 1
    }
    END { if (NR != 7) exit 1 }
' "$out/measurements.csv"
cat "$out/change.txt" "$out/measurements.csv"
