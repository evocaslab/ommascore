#!/usr/bin/env bash
# Check the Vue binding (bindings/vue/): eslint with the accessibility rules as errors, vue-tsc, and vitest, which runs
# the component on every golden report case (golden/report/) with axe (WCAG 2.2 AA tags).
#
# Usage: scripts/vue/check.sh   (the `vue-binding` commit hook and `just q-vue` run it)
#
# Installs the locked dependencies first (`--frozen-lockfile`, no package scripts, 7-day release cooldown in
# bindings/vue/pnpm-workspace.yaml). Uses `pnpm` from PATH, else the version pinned in package.json through npx.
set -euo pipefail

cd "$(dirname "$0")/../../bindings/vue"

if command -v pnpm >/dev/null 2>&1; then
  pnpm_cmd=(pnpm)
else
  version="$(sed -n 's/.*"packageManager": "pnpm@\([0-9.]*\)".*/\1/p' package.json)"
  pnpm_cmd=(npx --yes "pnpm@${version}")
fi

"${pnpm_cmd[@]}" install --frozen-lockfile --silent
"${pnpm_cmd[@]}" run lint
"${pnpm_cmd[@]}" run types
"${pnpm_cmd[@]}" run test
