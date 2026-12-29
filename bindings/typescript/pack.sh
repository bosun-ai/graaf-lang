#!/bin/sh
# Use Cargo's release version for local archives and CI alike.
set -eu
cd "$(dirname "$0")"
version=$(cargo metadata --locked --no-deps --format-version 1 | jq -er '.packages[] | select(.name == "graaf-packages").version')
npm version --allow-same-version --no-git-tag-version --ignore-scripts "$version"
npm pack --pack-destination ./dist
