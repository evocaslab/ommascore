#!/usr/bin/env bash
# Decide which crates a release uploads to crates.io (docs/RELEASING.md).
# Usage: scripts/release/crates-plan.sh <version> <crate>...
#   A crate with this version there is skipped, so a re-run works. A crate that exists is uploaded by trusted
#   publishing. A crate that does not exist yet needs the temporary token of its first upload: HAS_TOKEN=true says the
#   job has it (never the token itself). With a new crate and no token nothing is uploaded and the exit code is 1.
#   Any answer of the registry but yes or no fails too: "cannot tell" is never "does not exist".
# Writes to $GITHUB_OUTPUT (else stdout): upload=<existing crates to upload>, new=<crates to create>,
#   uploaded=<crates that have this version>.
set -euo pipefail

if [[ "${1:-}" == -h || "${1:-}" == --help || $# -lt 2 ]]; then
    sed -n '3,9s/^# \{0,1\}//p' "${0}" >&2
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

if [[ ${#new[@]} -gt 0 && "${HAS_TOKEN:-}" != true ]]; then
    names="${new[*]}"
    echo "::error title=First upload needs a token::Not on crates.io yet: ${names}. Nothing was uploaded."
    {
        echo "### Nothing was uploaded: ${names} not on crates.io yet"
        echo
        echo "Trusted publishing cannot create a crate. Store the temporary token (docs/RELEASING.md, 'First upload"
        echo "of a new crate'), then use 'Re-run failed jobs':"
        echo
        echo '```bash'
        echo "gh secret set CARGO_REGISTRY_TOKEN --env crates-io -R evocaslab/ommascore"
        echo '```'
    } | tee -a "${GITHUB_STEP_SUMMARY:-/dev/null}"
    exit 1
fi

{
    echo "upload=${upload[*]:-}"
    echo "new=${new[*]:-}"
    echo "uploaded=${uploaded[*]:-}"
} >>"${GITHUB_OUTPUT:-/dev/stdout}"
