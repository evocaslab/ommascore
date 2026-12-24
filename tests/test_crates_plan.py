"""scripts/release/crates-plan.sh: which crates a release uploads, with a fake `curl` in place of crates.io."""

import os
import shutil
import subprocess
from pathlib import Path

import pytest

ROOT = Path(__file__).parent.parent
SCRIPT = ROOT / "scripts" / "release" / "crates-plan.sh"
ONE_OF_EACH = "a/1.2.0 200\nb/1.2.0 404\nb 200\nc/1.2.0 404\nc 404\n"
# Answers from the file named by $ANSWERS, lines of "<path> <status>"; a path without a line cannot be reached.
CURL = """#!/usr/bin/env bash
for url in "$@"; do :; done
while read -r path status; do
    if [[ "${url}" == "https://crates.io/api/v1/crates/${path}" ]]; then
        printf '%s' "${status}"
        exit 0
    fi
done <"${ANSWERS}"
printf '000'
exit 7
"""


def _plan(work: Path, answers: str, *, token: bool = False) -> tuple[int, str, str, str]:
    """Plan crates a, b and c in version 1.2.0; give the exit code, the output, the step outputs and the summary."""
    curl = work / "curl"
    _ = curl.write_text(CURL, encoding="utf-8")
    curl.chmod(0o755)
    _ = (work / "answers").write_text(answers, encoding="utf-8")
    outputs, summary = work / "outputs", work / "summary"
    outputs.touch()
    summary.touch()
    bash = shutil.which("bash")
    assert bash is not None
    run = subprocess.run(  # noqa: S603 - the repository's own script
        [bash, str(SCRIPT), "1.2.0", "a", "b", "c"],
        env={
            "PATH": f"{work}{os.pathsep}{os.environ['PATH']}",
            "HAS_TOKEN": str(token).lower(),
            "ANSWERS": str(work / "answers"),
            "GITHUB_OUTPUT": str(outputs),
            "GITHUB_STEP_SUMMARY": str(summary),
        },
        capture_output=True,
        text=True,
        check=False,
    )
    return (
        run.returncode,
        run.stdout + run.stderr,
        outputs.read_text(encoding="utf-8"),
        summary.read_text(encoding="utf-8"),
    )


def test_with_the_token_a_new_crate_is_uploaded_apart_from_the_old_ones(tmp_path: Path) -> None:
    code, said, outputs, summary = _plan(tmp_path, ONE_OF_EACH, token=True)
    assert (code, outputs, summary) == (0, "upload=b\nnew=c\nuploaded=a\n", ""), said


def test_a_new_crate_without_the_token_stops_every_upload(tmp_path: Path) -> None:
    code, said, outputs, summary = _plan(tmp_path, ONE_OF_EACH)
    assert (code, outputs) == (1, ""), said
    assert "::error title=First upload needs a token::Not on crates.io yet: c. Nothing was uploaded." in said
    assert "gh secret set CARGO_REGISTRY_TOKEN --env crates-io" in summary


def test_a_full_re_run_uploads_nothing(tmp_path: Path) -> None:
    code, said, outputs, summary = _plan(tmp_path, "a/1.2.0 200\nb/1.2.0 200\nc/1.2.0 200\n")
    assert (code, outputs, summary) == (0, "upload=\nnew=\nuploaded=a b c\n", ""), said


@pytest.mark.parametrize(
    "answers",
    [
        "",
        "a/1.2.0 503\n",
        "a/1.2.0 403\n",
        "a/1.2.0 200\nb/1.2.0 404\n",
        "a/1.2.0 200\nb/1.2.0 404\nb 429\n",
    ],
)
def test_a_registry_that_does_not_answer_is_not_a_missing_crate(tmp_path: Path, answers: str) -> None:
    code, said, outputs, _ = _plan(tmp_path, answers, token=True)
    assert code == 1, said
    assert outputs == ""
    assert "First upload" not in said


def test_only_the_last_step_of_the_tag_workflow_gets_the_token() -> None:
    workflows = {path.name: path.read_text(encoding="utf-8") for path in (ROOT / ".github/workflows").glob("*.y*ml")}
    naming = [name for name, text in workflows.items() if "secrets.CARGO_REGISTRY_TOKEN" in text]
    assert naming == ["release.yml"]
    release = workflows["release.yml"]
    assert 'on:\n  push:\n    tags: ["v*"]\n\npermissions: {}\n' in release
    before, last_step = release.split("      - name: Upload the new crates\n")
    assert before.count("secrets.CARGO_REGISTRY_TOKEN") == 1
    assert "HAS_TOKEN: ${{ secrets.CARGO_REGISTRY_TOKEN != '' }}\n" in before
    assert last_step.count("secrets.CARGO_REGISTRY_TOKEN") == 1
    assert "      - " not in last_step


def test_the_job_that_can_upload_compiles_nothing() -> None:
    release = (ROOT / ".github" / "workflows" / "release.yml").read_text(encoding="utf-8")
    rest, publish = release.split("\n  publish:\n")
    assert "needs: [release, verify-crates]" in publish
    commands = [line.strip() for line in publish.splitlines() if line.strip().startswith("cargo ")]
    assert len(commands) == 2
    assert all(command.startswith("cargo publish --locked --no-verify ") for command in commands)
    verify = rest.split("\n  verify-crates:\n")[1]
    assert "    permissions:\n      contents: read\n    steps:\n" in verify
    assert "environment:" not in verify
    assert "secrets." not in verify
