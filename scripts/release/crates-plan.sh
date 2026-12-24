#!/usr/bin/env bash
# Decide which crates a release uploads to crates.io (docs/RELEASING.md).
# Usage: scripts/release/crates-plan.sh <version> <crate>...
#   A crate with this version there is skipped, so a re-run works. A crate that exists is uploaded. A crate that does
#   not exist yet needs its first upload by the maintainer: it is named in a warning with the commands, not a failure.
#   Any other answer of the registry fails: "cannot tell" is never "does not exist".
# Writes to $GITHUB_OUTPUT (else stdout): upload=<crates to upload>, uploaded=<crates that have this version>.
set -euo pipefail

if [[ "${1:-}" == -h || "${1:-}" == --help || $# -lt 2 ]]; then
    sed -n '3,7s/^# \{0,1\}//p' "${0}" >&2
    exit 2
fi
version="${1}"
shift

# The HTTP status of an API path; crates.io refuses a request without a user agent.
status() {
    curl -sS --retry 3 --max-time 30 -o /dev/null -w '%{http_code}' \
        -A "ommascore release workflow (https://github.com/evocaslab/ommascore)" "https://crates.io/api/v1/crates/${1}"
}

# Whether crates.io has this path: prints yes or no; anything but 200 and 404 fails.
exists() {
    local code
    code="$(status "${1}")" || {
        echo "crates-plan: crates.io is unreachable (${1})" >&2
        return 1
    }
    case "${code}" in
        200) echo yes ;;
        404) echo no ;;
        *)
            echo "crates-plan: crates.io answered ${code} for ${1}" >&2
            return 1
            ;;
    esac
}

upload=()
uploaded=()
new=()
for crate in "$@"; do
    found="$(exists "${crate}/${version}")"
    if [[ "${found}" == yes ]]; then
        echo "${crate} ${version} is already on crates.io: skipped"
        uploaded+=("${crate}")
        continue
    fi
    found="$(exists "${crate}")"
    if [[ "${found}" == yes ]]; then
        echo "${crate} ${version}: to upload"
        upload+=("${crate}")
    else
        new+=("${crate}")
    fi
done

if [[ ${#new[@]} -gt 0 ]]; then
    names="${new[*]}"
    echo "::warning title=First upload needed::Not on crates.io yet, so not uploaded: ${names}. See docs/RELEASING.md."
    {
        echo "### First upload needed: ${names}"
        echo
        echo "Trusted publishing cannot create a crate. After this job, from a clean checkout of the tag"
        echo "(token and trusted publisher: docs/RELEASING.md):"
        echo
        echo '```bash'
        echo "git switch --detach v${version}"
        echo "CARGO_RESOLVER_INCOMPATIBLE_PUBLISH_AGE=allow cargo publish --locked ${new[*]/#/-p }"
        echo '```'
    } | tee -a "${GITHUB_STEP_SUMMARY:-/dev/null}"
fi

{
    echo "upload=${upload[*]:-}"
    echo "uploaded=${uploaded[*]:-}"
} >>"${GITHUB_OUTPUT:-/dev/stdout}"
