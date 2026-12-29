#!/bin/sh
# Build the Go module's tag commit without touching the checkout or main.
set -eu
test -s bindings/go/graaf.wasm
work=$(mktemp -d)
trap 'rm -rf -- "${work:?}"' EXIT
export GIT_INDEX_FILE="$work/index"
git read-tree HEAD
git add -f bindings/go/graaf.wasm
test "$(git diff --cached --name-only)" = "bindings/go/graaf.wasm"
# Go module archives omit symlinks. Place the same source blob next to its receivers.
api=$(git rev-parse HEAD:bindings/go/codegen/_api.go)
git update-index --add --cacheinfo "100644,$api,bindings/go/codegen.go"
git update-index --force-remove -- bindings/go/codegen/_api.go
# Use the same tracked guides and test inputs as the rest of the packages.
git read-tree --prefix=bindings/go/guides/ HEAD:docs
git read-tree --prefix=bindings/go/testdata/ HEAD:bindings/fixtures
git -c user.name='github-actions[bot]' -c user.email='41898282+github-actions[bot]@users.noreply.github.com' \
    commit-tree "$(git write-tree)" -p HEAD -m "chore(go): embed the tested Graaf reader and guides"
