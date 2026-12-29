#!/bin/sh
# Each retry starts release-plz with fresh OIDC credentials and skips published versions.
set -eu
: "${GITHUB_REPOSITORY:?}" "${GIT_TOKEN:?}"
log=$(mktemp)
trap 'rm -f -- "$log"' EXIT
for attempt in 1 2 3 4; do
    if release-plz release --config .github/crates.toml --forge github --repo-url "https://github.com/$GITHUB_REPOSITORY" 2>"$log"; then
        cat "$log" >&2
        exit 0
    fi
    cat "$log" >&2
    if [ "$attempt" -eq 4 ] || ! grep -Eq '429|Too Many Requests' "$log" || ! grep -q 'crates.io' "$log"; then
        exit 1
    fi
    echo "crates.io throttled the release. Retrying in ten minutes." >&2
    sleep 610
done
