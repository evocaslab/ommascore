#!/usr/bin/env bash
# Install an ommascore release without Rust: download the archive for this OS and architecture, check its SHA-256
# against the release, check its build provenance when `gh` is signed in, and put the three binaries (ommascore,
# ommascore-sarif, ommascore-import) in $OMMASCORE_INSTALL_DIR (default ~/.local/bin).
# Usage: scripts/install.sh [VERSION]   (VERSION like v0.4.0; default: the latest release)
# Env: OMMASCORE_INSTALL_DIR; GH_TOKEN or GITHUB_TOKEN (optional, against the API's rate limit).
# Linux and macOS (bash 3.2); needs curl and tar.
set -euo pipefail

repo=evocaslab/ommascore
version=${1:-latest}
dest=${OMMASCORE_INSTALL_DIR:-${HOME}/.local/bin}

die() {
    echo "ommascore install: $*" >&2
    exit 1
}

case "$(uname -s)-$(uname -m)" in
Linux-x86_64) target=x86_64-unknown-linux-musl ;;
Linux-aarch64 | Linux-arm64) target=aarch64-unknown-linux-musl ;;
Darwin-x86_64) target=x86_64-apple-darwin ;;
Darwin-arm64) target=aarch64-apple-darwin ;;
*) die "no release binary for $(uname -s) $(uname -m)" ;;
esac

# The release as the GitHub API gives it: the tag, and the SHA-256 of every file.
api() {
    local token=${GH_TOKEN:-${GITHUB_TOKEN:-}}
    local auth=()
    [[ -n "${token}" ]] && auth=(--header "Authorization: Bearer ${token}")
    # `${auth[@]+...}`: bash 3.2 (macOS) calls an empty array unbound.
    curl -fsSL ${auth[@]+"${auth[@]}"} "https://api.github.com/repos/${repo}/releases/$1"
}

if [[ "${version}" == latest ]]; then
    release=$(api latest) || die "cannot read the latest release"
    version=$(printf '%s\n' "${release}" | sed -n 's/^ *"tag_name": *"\([^"]*\)".*/\1/p' | head -n 1)
    [[ -n "${version}" ]] || die "the latest release names no tag"
else
    release=$(api "tags/${version}") || die "no release ${version}"
fi

archive="ommascore-${version}-${target}.tar.gz"
# In the list of files each `name` comes before its `digest`.
expected=$(printf '%s\n' "${release}" | awk -F'"' -v want="${archive}" '
    $2 == "name" { name = $4 }
    $2 == "digest" && name == want { sub(/^sha256:/, "", $4); print $4; exit }')
[[ -n "${expected}" ]] || die "release ${version} has no ${archive}"

tmp=$(mktemp -d)
trap 'rm -rf "${tmp}"' EXIT
curl -fsSL --output "${tmp}/${archive}" "https://github.com/${repo}/releases/download/${version}/${archive}" ||
    die "cannot download ${archive}"

if command -v sha256sum >/dev/null; then
    actual=$(sha256sum "${tmp}/${archive}")
else
    actual=$(shasum -a 256 "${tmp}/${archive}")
fi
[[ "${actual%% *}" == "${expected}" ]] || die "SHA-256 of ${archive} is not the release's: nothing installed"

if command -v gh >/dev/null && gh auth status >/dev/null 2>&1; then
    gh attestation verify "${tmp}/${archive}" --repo "${repo}" \
        --signer-workflow "${repo}/.github/workflows/release.yml" \
        --source-ref "refs/tags/${version}" >/dev/null ||
        die "the build provenance of ${archive} did not verify: nothing installed"
    checked="SHA-256 and build provenance"
else
    checked="SHA-256 only; no signed-in gh to check the build provenance"
fi

mkdir "${tmp}/out"
tar -xzf "${tmp}/${archive}" -C "${tmp}/out"
mkdir -p "${dest}"
for name in ommascore ommascore-sarif ommascore-import; do
    # Releases up to 0.3.0 hold fewer binaries.
    [[ -f "${tmp}/out/${name}" ]] || continue
    install -m 0755 "${tmp}/out/${name}" "${dest}/${name}"
done
[[ -x "${dest}/ommascore" ]] || die "${archive} holds no ommascore"

echo "installed ommascore ${version} to ${dest} (checked: ${checked})"
case ":${PATH}:" in
*":${dest}:"*) ;;
*) echo "add ${dest} to PATH" ;;
esac
