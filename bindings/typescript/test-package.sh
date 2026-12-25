#!/bin/sh
# Exercise the exact tarball away from the package's own Node resolution paths.
set -eu
cd "$(dirname "$0")"
work=$(mktemp -d)
trap 'rm -rf -- "${work:?}"' EXIT
mkdir "$work/consumer"
cp -R ../fixtures "$work/"
cp package.test.mjs consumer.mts "$work/consumer/"
npm install --prefix "$work/consumer" --no-audit --no-fund --ignore-scripts "$1"
node --test "$work/consumer/package.test.mjs"
node_modules/.bin/tsc --ignoreConfig --strict --noEmit --module NodeNext --target ES2022 "$work/consumer/consumer.mts"
