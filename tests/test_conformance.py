"""The conformance kit (`conformance/`): the reference adapter passes every golden case, a wrong one fails (canary)."""

import json
import shutil
import subprocess
import sys
from collections.abc import Callable
from pathlib import Path

import pytest

_LOADS: Callable[[str], object] = json.loads
ROOT = Path(__file__).parent.parent
KIT = ROOT / "conformance"
GOLDEN_COUNT = 16


@pytest.fixture(scope="session")
def binary() -> str:
    cargo = shutil.which("cargo")
    assert cargo is not None, "cargo is needed to build the command the kit runs"
    build = subprocess.run(  # noqa: S603 - cargo from PATH with fixed arguments
        [cargo, "build", "-q", "--locked", "-p", "ommascore", "--message-format=json"],
        cwd=ROOT,
        check=True,
        capture_output=True,
        text=True,
    )
    for line in build.stdout.splitlines():
        match _LOADS(line):
            case {"reason": "compiler-artifact", "target": {"name": "ommascore"}, "executable": str(path)}:
                return path
            case _:
                continue
    pytest.fail("cargo built no ommascore executable")


def _kit(adapter: str, golden: Path | None = None) -> subprocess.CompletedProcess[str]:
    args = [sys.executable, str(KIT / "run.py"), "--adapter", adapter]
    if golden is not None:
        args += ["--golden", str(golden)]
    return subprocess.run(args, capture_output=True, text=True, check=False)  # noqa: S603 - the kit under test


def test_the_reference_adapter_passes_every_golden_case(binary: str) -> None:
    done = _kit(f"{sys.executable} {KIT / 'adapter_cli.py'} {binary}")
    assert done.returncode == 0, done.stdout + done.stderr
    assert f"{GOLDEN_COUNT}/{GOLDEN_COUNT} golden cases pass" in done.stdout


def test_an_adapter_that_always_accepts_fails_the_kit(tmp_path: Path) -> None:
    """The canary: a kit that cannot fail proves nothing."""
    liar = tmp_path / "liar.py"
    _ = liar.write_text(
        "import json, sys\n"
        "json.load(sys.stdin)\n"
        "print(json.dumps({'health': 100, 'uncapped': 100, 'coverage': 100, 'capped': False,"
        " 'accept': True, 'failed_rules': []}))\n",
        encoding="utf-8",
    )
    done = _kit(f"{sys.executable} {liar}")
    assert done.returncode == 1, done.stdout + done.stderr
    assert "FAIL 02-medium-fail-strict.json" in done.stdout


def test_a_broken_adapter_is_a_failure_not_a_crash() -> None:
    done = _kit(f"{sys.executable} -c 'raise SystemExit(3)'")
    assert done.returncode == 1, done.stdout + done.stderr
    assert "adapter exit 3" in done.stdout


def test_an_empty_golden_directory_is_a_usage_error(tmp_path: Path) -> None:
    done = _kit("true", tmp_path)
    assert done.returncode == 2, done.stdout + done.stderr
