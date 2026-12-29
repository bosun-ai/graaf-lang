#!/bin/sh
# release-plz skips versions already published. A first release can exhaust
# crates.io's allowance for new names before all crates are registered.
set -eu
: "${GITHUB_REPOSITORY:?}" "${GIT_TOKEN:?}"
if [ -z "${CARGO_REGISTRY_TOKEN:-}" ]; then
    unset CARGO_REGISTRY_TOKEN
fi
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
