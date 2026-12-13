#!/usr/bin/env bash
# Check the docs site with axe (WCAG 2.2 AA) in a real browser.
#
# Usage: scripts/docs/site-a11y.sh   (also part of `just docs-site-check`)
#
# Installs the pinned playwright-core and axe-core of scripts/docs/a11y/, then runs the test there.
# The browser is CHROME_BIN, else Google Chrome, else a chromium on PATH.
set -euo pipefail

cd "$(dirname "$0")/../.."
npm ci --prefix scripts/docs/a11y --silent --ignore-scripts --no-audit --no-fund
node --test scripts/docs/a11y/*.test.mjs
