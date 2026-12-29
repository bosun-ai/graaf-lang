#!/bin/sh
# Exercise the exact tarball away from the package's own Node resolution paths.
set -eu
cd "$(dirname "$0")"
work=$(mktemp -d)
trap 'rm -rf -- "${work:?}"' EXIT
mkdir "$work/consumer"
cp -R ../fixtures "$work/"
cp package.test.mjs consumer.mts example.mts "$work/consumer/"
npm install --prefix "$work/consumer" --no-audit --no-fund --ignore-scripts "$1"
cp "$work/consumer/node_modules/@bosun-ai/graaf-lang/README.md" "$work/consumer/"
sh ../../scripts/check-quickstart.sh ts "$work/consumer"
node --test "$work/consumer/package.test.mjs"
node_modules/.bin/tsc --ignoreConfig --strict --module NodeNext --target ES2022 \
    "$work/consumer/consumer.mts" "$work/consumer/example.mts"
test "$(node "$work/consumer/example.mjs")" = "$(printf 'start -> ship\nproven')"
