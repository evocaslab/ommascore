"""Checks on repo files no other gate stage reads: the workflows' hardening and leftovers of the template."""

import re
import shutil
import subprocess
from pathlib import Path
from typing import Final

import pytest

_ROOT: Final[Path] = Path(__file__).resolve().parent.parent
_GATE_WORKFLOWS: Final[tuple[str, ...]] = ("workflows/ci.yml", "workflows/nightly.yml")
_WORKFLOWS: Final[tuple[str, ...]] = (
    *_GATE_WORKFLOWS,
    "workflows/autofix.yml",
    "workflows/dev-flow.yml",
    "workflows/pages.yml",
    "workflows/release-build.yml",
    "workflows/release.yml",
    "workflows/scan.yml",
)


_MATRIX_RUNNER: Final[str] = "${{ matrix.runner }}"
# The GitHub-hosted labels a matrix may name; the release binaries need one runner per platform.
_HOSTED_MATRIX_RUNNERS: Final[frozenset[str]] = frozenset(
    {"ubuntu-24.04", "ubuntu-24.04-arm", "windows-2025"},
)


def _workflow(name: str) -> str:
    return (_ROOT / ".github" / name).read_text(encoding="utf-8")


def _runners(text: str) -> list[str]:
    """Return the value of every `runs-on` key; the multi-line form gives an empty value."""
    return re.findall(r"^[ \t]*runs-on:[ \t]*(.*?)[ \t]*$", text, flags=re.MULTILINE)


def _not_hosted(text: str) -> list[str]:
    """Return the runners that are not GitHub-hosted; a matrix runner counts by every `runner:` label it names."""
    matrix: list[str] = re.findall(r"\brunner:[ \t]*([^\s,}]*)", text)
    bad: list[str] = []
    for runner in _runners(text):
        if runner == _MATRIX_RUNNER and matrix:
            bad.extend(label for label in matrix if label not in _HOSTED_MATRIX_RUNNERS)
        elif runner != "ubuntu-latest":
            bad.append(runner)
    return bad


def test_every_workflow_is_checked() -> None:
    folder = _ROOT / ".github" / "workflows"
    found = {f"workflows/{path.name}" for path in folder.iterdir() if path.suffix in {".yml", ".yaml"}}
    assert found == set(_WORKFLOWS)


@pytest.mark.parametrize("name", _WORKFLOWS)
def test_workflow_runs_on_a_github_hosted_runner(name: str) -> None:
    text = _workflow(name)
    assert _runners(text)
    assert _not_hosted(text) == []


def test_a_matrix_runner_is_judged_by_its_labels() -> None:
    job = "    runs-on: ${{ matrix.runner }}\n"
    hosted = "          - { runner: windows-2025 }\n"
    assert _not_hosted(hosted + job) == []
    assert _not_hosted(hosted + "          - runner: self-hosted\n" + job) == ["self-hosted"]
    assert _not_hosted(job) == ["${{ matrix.runner }}"]


def test_a_multi_line_runner_is_not_taken_for_a_hosted_one() -> None:
    text = "  a:\n    runs-on: ubuntu-latest\n  b:\n    runs-on:\n      - self-hosted\n      - linux\n"
    assert _runners(text) == ["ubuntu-latest", ""]


@pytest.mark.parametrize("name", _WORKFLOWS)
def test_workflow_pins_every_action_to_a_commit_sha(name: str) -> None:
    steps = [line.strip() for line in _workflow(name).splitlines()]
    uses = [step.removeprefix("- uses: ") for step in steps if step.startswith("- uses: ")]
    assert uses
    unpinned = [line for line in uses if not re.fullmatch(r"[\w./-]+@[0-9a-f]{40} # v[\d.]+", line)]
    assert unpinned == []


@pytest.mark.parametrize("name", _WORKFLOWS)
def test_workflow_keeps_no_git_credentials_and_bounds_the_job(name: str) -> None:
    text = _workflow(name)
    assert "persist-credentials: false" in text
    assert re.search(r"^ {4}timeout-minutes: \d+$", text, flags=re.MULTILINE)
    assert re.search(r"^permissions: \{\}$", text, flags=re.MULTILINE)


@pytest.mark.parametrize("name", _GATE_WORKFLOWS)
def test_workflow_installs_from_the_lock_only(name: str) -> None:
    syncs = [line for line in _workflow(name).splitlines() if "uv sync" in line]
    assert syncs
    assert all("--locked" in line for line in syncs)


def test_nightly_runs_the_full_gate_daily() -> None:
    text = _workflow("workflows/nightly.yml")
    assert re.search(r'^ {4}- cron: "\d+ \d+ \* \* \*"', text, flags=re.MULTILINE)
    assert "- run: uv run just q-check\n" in text


def test_workflows_pin_the_same_cargo_tool_versions() -> None:
    pin = r"cargo-(?:nextest|deny)@\d+\.\d+\.\d+"
    nightly: list[str] = re.findall(pin, _workflow("workflows/nightly.yml"))
    ci: list[str] = re.findall(pin, _workflow("workflows/ci.yml"))
    assert sorted(found.partition("@")[0] for found in nightly) == ["cargo-deny", "cargo-nextest"]
    assert sorted(ci) == sorted(nightly)


def test_no_backlog_item_is_about_the_template_variants() -> None:
    about_variants = [
        path.name
        for path in sorted((_ROOT / "docs" / "backlog").glob("B-*.md"))
        if re.search(r"variants?/|\bvariants?\b", path.read_text(encoding="utf-8"))
    ]
    assert about_variants == []


def test_backup_manifest_points_at_no_other_repo() -> None:
    manifest = (_ROOT / "backup.yaml").read_text(encoding="utf-8")
    assert re.findall(r"[\w.-]+/[\w.-]+ `backup\.yaml`", manifest) == []


@pytest.mark.parametrize("app", ["web", "bindings/vue"])
def test_setup_check_requires_node_and_pnpm_for_a_vue_app(tmp_path: Path, app: str) -> None:
    bin_dir = tmp_path / "bin"
    bin_dir.mkdir()
    for cmd in ("basename", "dirname", "grep", "head", "uname"):
        found = shutil.which(cmd)
        assert found is not None
        (bin_dir / cmd).symlink_to(found)
    git = bin_dir / "git"
    _ = git.write_text('#!/bin/sh\nprintf "%s\\n" "$PWD"\n', encoding="utf-8")
    git.chmod(0o755)
    manifest = tmp_path / app / "package.json"
    manifest.parent.mkdir(parents=True)
    _ = manifest.write_text("{}", encoding="utf-8")
    bash = shutil.which("bash")
    assert bash is not None

    result = subprocess.run(  # noqa: S603 - the repository's own script with local stand-ins
        [bash, str(_ROOT / "scripts/setup/setup-check.sh")],
        cwd=tmp_path,
        env={"PATH": str(bin_dir)},
        capture_output=True,
        text=True,
        check=False,
    )
    assert result.returncode == 1, result.stderr
    assert re.search(r"^MISS +node +", result.stdout, re.MULTILINE)
    assert re.search(r"^MISS +pnpm +", result.stdout, re.MULTILINE)
