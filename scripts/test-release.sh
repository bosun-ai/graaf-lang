#!/bin/sh
# Exercise the release gate in a local repository. No GitHub or registry writes.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
# release-plz orders normal dependencies, but Cargo also resolves versioned dev-dependencies.
cargo metadata --locked --no-deps --format-version 1 | jq -e '
    [.packages[].name] | index("graaf-schemars") as $schema | $schema != null and $schema < index("graaf-lang")
' >/dev/null || { echo "Ship graaf-schemars before the examples that import it" >&2; exit 1; }

work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
cd "$work"
git init -q -b main
mkdir src
touch src/lib.rs
printf '[package]\nname = "graaf-lang"\nversion = "1.2.3"\nedition = "2024"\n' > Cargo.toml
cargo generate-lockfile --offline
git add .
git -c user.name=Test -c user.email=test@example.invalid commit -qm "feat(release): test release"
git update-ref refs/remotes/origin/main HEAD
git tag v1.2.3

export GITHUB_REPOSITORY=bosun-ai/graaf-lang
GITHUB_SHA=$(git rev-parse HEAD)
export GITHUB_SHA
export GITHUB_EVENT_NAME=release GITHUB_REF=refs/tags/v1.2.3
unset GRAAF_REGISTRATION_TAG
published='{"tag_name":"v1.2.3","draft":false,"prerelease":false,"published_at":"2026-01-01"}'

plan() {
    printf '%s\n' "$1" | sh "$root/scripts/release-plan.sh"
}
reject() {
    if plan "$1" >/dev/null 2>&1; then
        echo "Unexpected release for $GITHUB_REF with $1" >&2
        exit 1
    fi
}

expect_targets() {
    actual=$(plan "$1")
    if [ "$actual" != "$(printf 'version=1.2.3\ntargets=%s' "$2")" ]; then
        echo "Expected $2 for $GITHUB_REF, got $actual" >&2
        exit 1
    fi
}

all='["crates","python","typescript","go","ruby"]'
first='["python","go","ruby"]'
GRAAF_REGISTRATION_TAG=v1.2.3 expect_targets "$published" "$first"
GRAAF_REGISTRATION_TAG=v1.2.2 expect_targets "$published" "$all"
expect_targets "$published" "$all"
reject '{}'
reject "$(echo "$published" | jq '.published_at = null')"
reject "$(echo "$published" | jq '.draft = true')"
reject "$(echo "$published" | jq '.prerelease = true')"
reject "$(echo "$published" | jq '.tag_name = "v1.2.4"')"
(GITHUB_REF=refs/tags/v1.2.4 reject "$published")
(GITHUB_REF=refs/heads/main reject "$published")
(GITHUB_SHA=wrong reject "$published")
git update-ref -d refs/remotes/origin/main
reject "$published"
git update-ref refs/remotes/origin/main HEAD
export GITHUB_EVENT_NAME=workflow_dispatch
RETRY=all expect_targets "$published" "$all"
for channel in crates python typescript go ruby; do
    RETRY=$channel expect_targets "$published" "[\"$channel\"]"
done
(
    export GRAAF_REGISTRATION_TAG=v1.2.3
    RETRY=all expect_targets "$published" "$first"
    RETRY=python expect_targets "$published" '["python"]'
    RETRY=crates reject "$published"
    RETRY=typescript reject "$published"
    RETRY=all reject "$(echo "$published" | jq '.draft = true')"
)
(RETRY=github reject "$published")
(RETRY=crates GITHUB_REF=refs/heads/main reject "$published")

export GITHUB_EVENT_NAME=push GITHUB_REF=refs/heads/main
pr='[{"merged_at":"2026-01-01","base":{"ref":"main"},"head":{"repo":{"full_name":"bosun-ai/graaf-lang"},"ref":"release-plz-123"}}]'
expect_targets "$pr" '["github"]'
expect_targets '[]' '["pr"]'
expect_targets "$(echo "$pr" | jq '.[0].head.repo.full_name = "fork/graaf-lang"')" '["pr"]'
echo "Verified release selection, registration, tag identity and channel retries."
