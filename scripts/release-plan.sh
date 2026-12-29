#!/bin/sh
# Read the associated pull requests or the published release from GitHub's API.
set -eu
version=$(cargo metadata --locked --no-deps --format-version 1 | jq -er '
    [.packages[].version] | unique |
    if length == 1 then .[0] else error("Expected one Graaf workspace version") end')
tag="v$version"
case "$GITHUB_EVENT_NAME" in
    push)
        test "$GITHUB_REF" = refs/heads/main
        targets=$(jq -ce --arg repo "$GITHUB_REPOSITORY" '
            if any(.[]; .merged_at and .base.ref == "main" and
                .head.repo.full_name == $repo and (.head.ref | startswith("release-plz-")))
            then ["github"] else ["pr"] end')
        ;;
    release|workflow_dispatch)
        test "$GITHUB_REF" = "refs/tags/$tag"
        test "$(git rev-parse HEAD)" = "$GITHUB_SHA"
        test "$(git rev-parse "$GITHUB_REF^{commit}")" = "$GITHUB_SHA"
        git merge-base --is-ancestor HEAD origin/main
        jq -e --arg tag "$tag" '
            .tag_name == $tag and (.tag_name | test("^v[0-9]+\\.[0-9]+\\.[0-9]+$")) and
            .draft == false and .prerelease == false and .published_at != null
        ' >/dev/null

        targets='["crates","python","typescript","go","ruby"]'
        if [ "$tag" = "${GRAAF_REGISTRATION_TAG:-}" ]; then
            # npm and crates.io need the owner to register each new name.
            targets='["python","go","ruby"]'
        fi
        if [ "$GITHUB_EVENT_NAME" = workflow_dispatch ] && [ "$RETRY" != all ]; then
            targets=$(printf '%s\n' "$targets" | jq -ce --arg channel "$RETRY" '
                if index($channel) then [$channel] else error("Channel unavailable for this release") end')
        fi
        ;;
    *) exit 1 ;;
esac
printf 'version=%s\ntargets=%s\n' "$version" "$targets"
