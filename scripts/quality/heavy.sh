#!/usr/bin/env bash
# Run a CPU-heavy command (cargo, pnpm) with cargo on PATH, one heavy job at a time on the machine.
# Usage: scripts/quality/heavy.sh <command> [args...]
# Opt in to a machine-wide lock: set HEAVY_LOCK to an executable that takes the command as its arguments.
# Without it the command just runs. Nested calls run at once: such a lock sets HQ_HEAVY_HELD while it holds.
set -euo pipefail

export PATH="${HOME}/.cargo/bin:${PATH}"
lock="${HEAVY_LOCK:-}"
if [[ -z "${HQ_HEAVY_HELD:-}" && -n "${lock}" && -x "${lock}" ]]; then
    exec "${lock}" "$@"
fi
exec "$@"
