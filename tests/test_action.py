"""The GitHub Action (action.yml): its default release and the script that judges the records.

The command is built once per session with cargo; the script then runs it from PATH, as on a runner.
"""

import os
import re
import shutil
import subprocess
import tomllib
from pathlib import Path

import pytest

ROOT = Path(__file__).parent.parent
TODAY = "2026-12-06"
KEPT = '{"subject":"r","check":"a","outcome":"pass","weight":50,"confidence":100}\n'
BROKEN = '{"subject":"r","check":"b","outcome":"fail","weight":80,"confidence":100}\n'


@pytest.fixture(scope="session")
def bin_dir() -> Path:
    cargo = shutil.which("cargo")
    assert cargo is not None, "cargo is needed to build the command the action runs"
    _ = subprocess.run([cargo, "build", "-q", "--locked", "-p", "ommascore"], cwd=ROOT, check=True)  # noqa: S603 - cargo
    target = Path(os.environ.get("CARGO_TARGET_DIR", ROOT / "target"))
    return (ROOT / target / "debug").resolve()


def _judge(bin_dir: Path, work: Path, **env: str) -> tuple[int, str, str]:
    """Run judge.sh in `work`; give the exit code, its outputs file and the job summary."""
    outputs, summary = work / "outputs", work / "summary"
    bash = shutil.which("bash")
    assert bash is not None
    run = subprocess.run(  # noqa: S603 - the repository's own script
        [bash, str(ROOT / "scripts" / "action" / "judge.sh")],
        cwd=work,
        env={
            "PATH": f"{bin_dir}{os.pathsep}{os.environ['PATH']}",
            "GITHUB_OUTPUT": str(outputs),
            "GITHUB_STEP_SUMMARY": str(summary),
            "TODAY": TODAY,
            **env,
        },
        capture_output=True,
        check=False,
    )
    return run.returncode, outputs.read_text(encoding="utf-8"), summary.read_text(encoding="utf-8")


@pytest.mark.parametrize(
    ("records", "code", "verdict"),
    [(KEPT, 0, "accept"), (KEPT + BROKEN, 1, "reject"), ("not json\n", 2, "undecidable")],
)
def test_the_job_fails_unless_the_verdict_is_accept(
    bin_dir: Path, tmp_path: Path, records: str, code: int, verdict: str
) -> None:
    _ = (tmp_path / "r.jsonl").write_text(records, encoding="utf-8")
    got, outputs, summary = _judge(bin_dir, tmp_path, RECORDS="r.jsonl")
    assert got == code, summary
    assert outputs == f"verdict={verdict}\nexit-code={code}\n"
    assert summary.startswith(f"### OmmaScore: {verdict}\n\n    ")


def test_a_baseline_lets_known_debt_pass(bin_dir: Path, tmp_path: Path) -> None:
    _ = (tmp_path / "old.jsonl").write_text(KEPT + BROKEN, encoding="utf-8")
    _ = (tmp_path / "new.jsonl").write_text(KEPT + BROKEN, encoding="utf-8")
    code, _, summary = _judge(bin_dir, tmp_path, RECORDS="new.jsonl", BASELINE="old.jsonl")
    assert code == 0, summary
    assert "diff: accept" in summary


def test_the_default_release_is_the_workspace_version() -> None:
    workspace = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))
    action = (ROOT / "action.yml").read_text(encoding="utf-8")
    default = re.search(r"^  version:\n(?:    .*\n)*?    default: (\S+)\n", action, re.MULTILINE)
    assert default is not None
    assert default[1] == f"v{workspace['workspace']['package']['version']}"


def test_the_release_command_moves_the_action_default(tmp_path: Path) -> None:
    """`release-cut.toml` `after-bump`: a release commit keeps the Action on the version it releases."""
    settings: dict[str, object] = tomllib.loads((ROOT / "release-cut.toml").read_text(encoding="utf-8"))
    script = "scripts/release/bump_action.sh"
    assert settings == {"after-bump": [script]}
    before = (ROOT / "action.yml").read_text(encoding="utf-8")
    _ = (tmp_path / "action.yml").write_text(before, encoding="utf-8")
    _ = (tmp_path / "Cargo.toml").write_text('[workspace.package]\nversion = "9.8.7"\n', encoding="utf-8")
    done = subprocess.run([ROOT / script], cwd=tmp_path, capture_output=True, text=True, check=False)  # noqa: S603
    assert done.returncode == 0, done.stderr
    changed = (tmp_path / "action.yml").read_text(encoding="utf-8")
    assert "    default: v9.8.7\n" in changed
    assert len(set(before.splitlines()) - set(changed.splitlines())) == 1
