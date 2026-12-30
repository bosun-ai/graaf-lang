#!/bin/sh
# Replay the guide with the installed command and a separately registered host.
set -eu
out=${1:?Provide a directory for the example files}
mkdir -p "$out"
cargo run --quiet --locked -p graaf-packages --features cli --example codebase-cli \
    -- check examples/codebase/codebase.graaf > "$out/host.txt"
cp bindings/fixtures/publish.graaf "$out/"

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
