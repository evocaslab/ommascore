#!/usr/bin/env bash
# Run `ommascore verdict` (or `diff` against a baseline) and report it to the job (action.yml).
# Usage: scripts/action/judge.sh
# Env: RECORDS; optional BASELINE, POLICY, POLICY_FILE, BY, TODAY; GITHUB_OUTPUT, GITHUB_STEP_SUMMARY.
# Exits as the command does: 0 accept, 1 reject, 2 undecidable.
set -euo pipefail

: "${RECORDS:?the records input is empty}"

args=()
[[ -n "${POLICY:-}" ]] && args+=(--policy "${POLICY}")
[[ -n "${POLICY_FILE:-}" ]] && args+=(--policy-file "${POLICY_FILE}")
[[ -n "${TODAY:-}" ]] && args+=(--today "${TODAY}")
[[ -n "${BY:-}" ]] && args+=(--by "${BY}")

if [[ -n "${BASELINE:-}" ]]; then
    command=(diff)
    files=("${BASELINE}" "${RECORDS}")
else
    command=(verdict)
    files=("${RECORDS}")
fi

code=0
# `${args[@]+...}`: bash 3.2 (macOS) calls an empty array unbound.
out=$(ommascore "${command[@]}" ${args[@]+"${args[@]}"} "${files[@]}" 2>&1) || code=$?
printf '%s\n' "${out}"

case "${code}" in
0) verdict=accept ;;
1) verdict=reject ;;
*) verdict=undecidable ;;
esac

{
    echo "verdict=${verdict}"
    echo "exit-code=${code}"
} >>"${GITHUB_OUTPUT:-/dev/null}"
{
    echo "### OmmaScore: ${verdict}"
    echo
    # Indented, so nothing from a record is read as Markdown.
    printf '    %s\n' "${out//$'\n'/$'\n    '}"
} >>"${GITHUB_STEP_SUMMARY:-/dev/null}"

exit "${code}"
