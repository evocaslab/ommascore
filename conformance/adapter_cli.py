#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.14"
# dependencies = []
# ///
"""The reference adapter: the `ommascore` command seen through the conformance kit's protocol.

    conformance/run.py --adapter "conformance/adapter_cli.py target/debug/ommascore"

It reads one golden case on stdin, runs `ommascore verdict --json` on its records and prints the answer the kit
compares. A third party copies this file as the starting point for its own implementation.
"""

import json
import subprocess
import sys
import tempfile
from collections.abc import Callable
from pathlib import Path
from typing import Final, TypeIs

REFUSED: Final = 2

type Json = dict[str, object]

_LOADS: Callable[[str], object] = json.loads


def is_object(value: object) -> TypeIs[Json]:
    """A JSON object."""
    return isinstance(value, dict)


def is_list(value: object) -> TypeIs[list[object]]:
    """A JSON array."""
    return isinstance(value, list)


def answer(command: str, case: Json) -> Json:
    """Judge the case with the command; exit 2 of the command is a refusal."""
    records = case["results"]
    lines = "\n".join(json.dumps(r) for r in records) if is_list(records) else ""
    with tempfile.TemporaryDirectory() as folder:
        if "policy_text" in case:
            policy_file = Path(folder) / "policy.toml"
            _ = policy_file.write_bytes(str(case["policy_text"]).encode())
            policy = ["--policy-file", str(policy_file)]
        else:
            policy = ["--policy", str(case["policy"])]
        done = subprocess.run(  # noqa: S603 - the command under test is the first argument
            [command, "verdict", "--json", *policy, "--today", str(case["today"])],
            input=lines,
            capture_output=True,
            text=True,
            check=False,
        )
    if done.returncode == REFUSED:
        return {"refused": done.stderr.strip()}
    report = _LOADS(done.stdout)
    if not is_object(report):
        message = "the command printed no JSON object"
        raise TypeError(message)
    failed = report["failed"]
    return {
        "health": report["health"],
        "uncapped": report["health_uncapped"],
        "coverage": report["coverage"],
        "certainty": report["certainty"],
        "capped": report["cap"] is not None,
        "accept": report["verdict"] == "accept",
        "failed_rules": [f["rule"] for f in failed if is_object(f)] if is_list(failed) else [],
    }


def main(argv: list[str]) -> int:
    """Read the case from stdin, print the answer."""
    case = _LOADS(sys.stdin.read())
    if not is_object(case) or not argv:
        _ = sys.stderr.write("usage: adapter_cli.py PATH-TO-OMMASCORE < case.json\n")
        return 2
    _ = sys.stdout.write(json.dumps(answer(argv[0], case)) + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
