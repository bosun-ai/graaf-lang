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
# Reuse the exact guide blobs from the checked release commit.
for guide in docs/*.md; do
    blob=$(git rev-parse "HEAD:$guide")
    git update-index --add --cacheinfo "100644,$blob,bindings/go/guides/${guide##*/}"
done
git -c user.name='github-actions[bot]' -c user.email='41898282+github-actions[bot]@users.noreply.github.com' \
    commit-tree "$(git write-tree)" -p HEAD -m "chore(go): embed the tested Graaf reader and guides"
