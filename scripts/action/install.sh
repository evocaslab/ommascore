#!/usr/bin/env bash
# Put the released ommascore binaries on PATH (action.yml, on a GitHub runner).
# Usage: scripts/action/install.sh
# Env: OMMASCORE_VERSION (vX.Y.Z), GH_TOKEN, RUNNER_OS, RUNNER_ARCH, RUNNER_TEMP, GITHUB_PATH.
# The archive must carry a build provenance attestation from this repository's release workflow.
set -euo pipefail

: "${OMMASCORE_VERSION:?}" "${RUNNER_OS:?}" "${RUNNER_ARCH:?}" "${RUNNER_TEMP:?}" "${GITHUB_PATH:?}"
repo=evocaslab/ommascore

case "${RUNNER_OS}-${RUNNER_ARCH}" in
Linux-X64) target=x86_64-unknown-linux-musl ;;
Linux-ARM64) target=aarch64-unknown-linux-musl ;;
macOS-ARM64) target=aarch64-apple-darwin ;;
macOS-X64) target=x86_64-apple-darwin ;;
Windows-X64) target=x86_64-pc-windows-msvc ;;
*)
    echo "ommascore: no release binary for ${RUNNER_OS} ${RUNNER_ARCH}" >&2
    exit 1
    ;;
esac

dir=$(mktemp -d "${RUNNER_TEMP}/ommascore.XXXXXX")
archive="ommascore-${OMMASCORE_VERSION}-${target}.tar.gz"
gh release download "${OMMASCORE_VERSION}" --repo "${repo}" --pattern "${archive}" --dir "${dir}"
gh attestation verify "${dir}/${archive}" --repo "${repo}" \
    --signer-workflow "${repo}/.github/workflows/release.yml" \
    --source-ref "refs/tags/${OMMASCORE_VERSION}"
# From inside the folder: GNU tar on Windows reads `D:\...` as a remote host.
(cd "${dir}" && tar -xzf "${archive}")
echo "${dir}" >>"${GITHUB_PATH}"
