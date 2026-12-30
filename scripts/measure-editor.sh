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

readers() {
    cargo bench --locked -p graaf-benchmarks --bench parsers -- \
        '^checked/handwritten/(chain-10000|code-10000)$' \
        --warm-up-time 1 --measurement-time 3 --sample-size 20 --noplot "$@"
}

# Compare default builds in both orders before running anything with the editor enabled.
(cd "$work" && readers --save-baseline base) > "$out/base.txt"
readers --baseline base > "$out/change.txt"
CRITERION_HOME="$out/reverse" readers --save-baseline checkout > "$out/checkout.txt"
(cd "$work" && CRITERION_HOME="$out/reverse" readers --baseline checkout) > "$out/reverse.txt"
for case in chain-10000 code-10000; do
    test -s "$CRITERION_HOME/checked/handwritten/$case/change/estimates.json"
    test -s "$out/reverse/checked/handwritten/$case/change/estimates.json"
done
cargo bench --locked -p graaf-benchmarks --features edit --bench graphs -- \
    '^graph/(open|format-document)/(chain-10000|code-10000)$' \
    --warm-up-time 1 --measurement-time 3 --sample-size 20 --noplot > "$out/editor.txt"

heap() {
    cargo run --release --locked -p graaf-benchmarks --example heap "$@"
}
(cd "$work" && heap) > "$out/base-heap.csv"
heap -- checked chain-10000 code-10000 > "$out/heap.csv"
heap --features edit -- editor chain-10000 code-10000 > "$work/editor.csv"
tail -n +2 "$work/editor.csv" >> "$out/heap.csv"
python3 crates/graaf-benchmarks/report.py "$CRITERION_HOME" < "$out/heap.csv" > "$out/measurements.csv"
awk -F, '
    NR > 1 && (NF != 11 || $4 != 20 || $6 > $5 || $7 < $5 || $11 <= 0 || $11 > $10 || $10 > $9) {
        print "Invalid measurement", $1
        exit 1
    }
    END { if (NR != 7) exit 1 }
' "$out/measurements.csv"
cat "$out/change.txt" "$out/reverse.txt" "$out/measurements.csv"
