"""Tests for scripts/quality/recipe-vocabulary.py (the `just-vocabulary` hook and `just q-vocabulary`)."""

import subprocess
import sys
from pathlib import Path
from typing import Final

_ROOT: Final[Path] = Path(__file__).resolve().parent.parent
_SCRIPT: Final[Path] = _ROOT / "scripts" / "quality" / "recipe-vocabulary.py"


def _run(cwd: Path, *args: str) -> subprocess.CompletedProcess[str]:
    return subprocess.run(  # noqa: S603 - the script under test, no shell
        [sys.executable, str(_SCRIPT), *args],
        cwd=cwd,
        capture_output=True,
        text=True,
        check=False,
    )


def _repo(tmp_path: Path, justfile: str, core: str) -> Path:
    _ = subprocess.run(["git", "init", "-q", str(tmp_path)], check=True)  # noqa: S603, S607 - fixed git argv, no shell
    (tmp_path / "just").mkdir()
    _ = (tmp_path / "justfile").write_text(justfile, encoding="utf-8")
    _ = (tmp_path / "just/core-recipes.yaml").write_text(core, encoding="utf-8")
    _ = (tmp_path / ".repo-template.yaml").write_text("template: true\nshared:\n  - just/x.just\n", encoding="utf-8")
    return tmp_path


def test_template_passes() -> None:
    result = _run(_ROOT, "--offline")
    assert result.returncode == 0, result.stderr


def test_missing_recipe_is_reported(tmp_path: Path) -> None:
    repo = _repo(tmp_path, "[group('quality')]\nq-check:\n    true\n", "q-check: quality\nq-test: quality\n")
    result = _run(repo, "--offline")
    assert result.returncode == 1
    assert "missing core recipe `q-test`" in result.stderr


def test_wrong_group_is_reported(tmp_path: Path) -> None:
    repo = _repo(tmp_path, "[group('other')]\nq-check:\n    true\n", "q-check: quality\n")
    result = _run(repo, "--offline")
    assert result.returncode == 1
    assert "missing core recipe `q-check` in group quality" in result.stderr


def test_alias_does_not_count_and_old_alias_warns(tmp_path: Path) -> None:
    justfile = "# remove after 2020-01-01\nalias q-test := q-check\n[group('quality')]\nq-check:\n    true\n"
    repo = _repo(tmp_path, justfile, "q-check: quality\nq-test: quality\n")
    result = _run(repo, "--offline")
    assert result.returncode == 1
    assert "missing core recipe `q-test`" in result.stderr
    assert "warning: justfile:1: alias past its remove-after date 2020-01-01" in result.stderr
