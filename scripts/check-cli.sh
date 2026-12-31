#!/bin/sh
# Replay the guide with the installed command and a separately registered host.
set -eu
out=${1:?Provide a directory for the example files}
mkdir -p "$out"
cargo run --quiet --locked -p graaf-packages --features cli --example codebase-cli \
    -- check examples/codebase/codebase.graaf > "$out/host.txt"
# A registered-only host rejects file schemas before reading the path.
for schema in examples/codebase/codebase.schema.graaf missing.schema.graaf; do
    if cargo run --quiet --locked -p graaf-packages --features cli --example codebase-cli \
            -- check --schema-file "$schema" examples/codebase/codebase.graaf 2>"$out/host-error.txt"; then
        echo 'A registered-only host accepted a schema file.' >&2
        exit 1
    else
        test "$?" -eq 1
        grep -q 'disabled' "$out/host-error.txt"
    fi
done
cp bindings/fixtures/publish.graaf "$out/"
cp examples/schema/codebase.schema.graaf examples/schema/example.graaf "$out/"

# A graph error has exit code 1. File and command errors must still fail the test.
reject_bypass() {
    if graaf check "$@" bypass.graaf; then
        echo 'The check accepted a route around the review.' >&2
        exit 1
    else
        test "$?" -eq 1
    fi
}

(
    cd "$out"
    sed 's/-fail-> explain$/-fail-> explain -> publish/' publish.graaf > bypass.graaf
    graaf schema Dag > dag.schema.json
    graaf check codebase.schema.graaf > project.txt
    graaf check --schema-file codebase.schema.graaf example.graaf >> project.txt
    {
        echo '$ graaf check publish.graaf'
        graaf check publish.graaf
        echo '$ graaf check bypass.graaf'
        reject_bypass 2>&1
    } > transcript.txt
    reject_bypass --json > diagnostic.json
)
awk '/^```console$/ { show=1; next } /^```$/ && show { exit } show' docs/cli.md |
    diff -u - "$out/transcript.txt"
cat "$out/transcript.txt"
