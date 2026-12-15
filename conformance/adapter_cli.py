#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.14"
# dependencies = []
# ///
"""The reference adapter: the `ommascore` command seen through the conformance kit's protocol.

    conformance/run.py --adapter "conformance/adapter_cli.py ./target/debug/ommascore"

It reads one golden case on stdin, runs `ommascore verdict --json` on its records and prints the answer the kit
compares. A third party copies this file as the starting point for its own implementation.
"""

import json
import subprocess
import sys
from typing import Final

REFUSED: Final = 2


def answer(command: str, case: dict[str, object]) -> dict[str, object]:
    """Judge the case with the command; exit 2 of the command is a refusal."""
    records = case["results"]
    lines = "\n".join(json.dumps(r) for r in records) if isinstance(records, list) else ""
    done = subprocess.run(  # noqa: S603  # the command under test is the first argument
        [command, "verdict", "--json", "--policy", str(case["policy"]), "--today", str(case["today"])],
        input=lines,
        capture_output=True,
        text=True,
        check=False,
    )
    if done.returncode == REFUSED:
        return {"refused": done.stderr.strip()}
    report = json.loads(done.stdout)
    return {
        "health": report["health"],
        "uncapped": report["health_uncapped"],
        "coverage": report["coverage"],
        "capped": report["cap"] is not None,
        "accept": report["verdict"] == "accept",
        "failed_rules": [f["rule"] for f in report["failed"]],
    }


def main() -> int:
    """Read the case from stdin, print the answer."""
    case = json.load(sys.stdin)
    sys.stdout.write(json.dumps(answer(sys.argv[1], case)) + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
