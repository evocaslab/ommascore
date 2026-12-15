#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.14"
# dependencies = []
# ///
"""The OmmaScore conformance kit: run an implementation against the golden cases.

    conformance/run.py --adapter "my-adapter --flag" [--golden golden]

The implementation is reached through an adapter: any command that reads one golden case (JSON, as in
`golden/*.json`, the `expect` key left out) on stdin and prints one JSON object on stdout:

- judged:  {"health", "uncapped", "coverage", "capped", "accept", "failed_rules"} (the keys of `expect`);
- refused: {"refused": "<the reason, in the implementation's words>"}.

The kit passes a case when every key of `expect` is equal, or, for a refusal, when the reason contains the text the
case names. It prints one line per failed case and a summary, and exits 0 when all pass, 1 when any case fails, 2 on a
usage error. Standard library only; the contract is `golden/README.md` and `docs/conformance.md`.
"""

import json
import shlex
import subprocess
import sys
from collections.abc import Callable
from pathlib import Path
from typing import Final, TypeIs

EXIT_FAIL: Final = 1
EXIT_USAGE: Final = 2
TIMEOUT_SECONDS: Final = 30
USAGE: Final = "usage: run.py --adapter COMMAND [--golden DIR]\n"

type Json = dict[str, object]

_LOADS: Callable[[str], object] = json.loads


def is_object(value: object) -> TypeIs[Json]:
    """A JSON object (its keys are strings by construction)."""
    return isinstance(value, dict)


def load_cases(golden: Path) -> list[tuple[str, Json]]:
    """Every `*.json` of the directory (the report and diff sub-folders are not part of the base kit), by name."""
    cases: list[tuple[str, Json]] = []
    for path in sorted(golden.glob("*.json")):
        case = _LOADS(path.read_text(encoding="utf-8"))
        if not is_object(case):
            message = f"{path}: a case is a JSON object"
            raise TypeError(message)
        cases.append((path.name, case))
    return cases


def ask(adapter: list[str], case: Json) -> Json:
    """Give the adapter the case without its answer; its output must be one JSON object."""
    question = {key: value for key, value in case.items() if key != "expect"}
    done = subprocess.run(  # noqa: S603  # the adapter is the command the user chose to test
        adapter,
        input=json.dumps(question),
        capture_output=True,
        text=True,
        check=False,
        timeout=TIMEOUT_SECONDS,
    )
    if done.returncode != 0:
        message = f"adapter exit {done.returncode}: {done.stderr.strip()}"
        raise ValueError(message)
    answer = _LOADS(done.stdout)
    if not is_object(answer):
        message = "adapter output is not a JSON object"
        raise TypeError(message)
    return answer


def differences(expect: Json, answer: Json) -> list[str]:
    """What the answer gets wrong, one text per key; empty when the case passes."""
    refused = expect.get("refused")
    if isinstance(refused, str):
        reason = answer.get("refused")
        if not isinstance(reason, str):
            return [f"should refuse ({refused!r}) but judged it"]
        return [] if refused in reason else [f"refused for {reason!r}, which lacks {refused!r}"]
    if "refused" in answer:
        return [f"refused ({answer['refused']!r}) a case that is judged"]
    return [
        f"{key}: expected {want!r}, got {answer.get(key, '<missing>')!r}"
        for key, want in expect.items()
        if key not in answer or answer[key] != want
    ]


def run(adapter: list[str], golden: Path) -> int:
    """Run every case; print the failures and a summary; return the exit code."""
    cases = load_cases(golden)
    if not cases:
        _ = sys.stderr.write(f"conformance: no cases in {golden}\n")
        return EXIT_USAGE
    failed = 0
    for file, case in cases:
        expect = case.get("expect")
        if not is_object(expect):
            _ = sys.stderr.write(f"conformance: {file} has no expect object\n")
            return EXIT_USAGE
        try:
            problems = differences(expect, ask(adapter, case))
        except (ValueError, TypeError, subprocess.TimeoutExpired) as error:
            problems = [str(error)]
        if problems:
            failed += 1
            _ = sys.stdout.write(f"FAIL {file}: {'; '.join(problems)}\n")
    total = len(cases)
    _ = sys.stdout.write(f"conformance: {total - failed}/{total} golden cases pass\n")
    return EXIT_FAIL if failed else 0


def main(argv: list[str]) -> int:
    """Read `--adapter` and `--golden`, then run the kit."""
    default = Path(__file__).resolve().parent.parent / "golden"
    adapter: str | None = None
    golden = default
    rest = iter(argv)
    for arg in rest:
        value = next(rest, None)
        if arg == "--adapter" and value is not None:
            adapter = value
        elif arg == "--golden" and value is not None:
            golden = Path(value)
        else:
            _ = sys.stderr.write(USAGE)
            return EXIT_USAGE
    if adapter is None:
        _ = sys.stderr.write(USAGE)
        return EXIT_USAGE
    return run(shlex.split(adapter), golden)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
