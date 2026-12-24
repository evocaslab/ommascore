"""scripts/release/crates-plan.sh: which crates a release uploads, with a fake `curl` in place of crates.io."""

import os
import shutil
import subprocess
from pathlib import Path

import pytest

SCRIPT = Path(__file__).parent.parent / "scripts" / "release" / "crates-plan.sh"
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


def _plan(work: Path, answers: str) -> tuple[int, str, str, str]:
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


def test_a_present_version_is_skipped_an_old_crate_uploaded_and_a_new_one_named(tmp_path: Path) -> None:
    code, said, outputs, summary = _plan(tmp_path, "a/1.2.0 200\nb/1.2.0 404\nb 200\nc/1.2.0 404\nc 404\n")
    assert code == 0, said
    assert outputs == "upload=b\nuploaded=a\n"
    assert "::warning title=First upload needed::Not on crates.io yet, so not uploaded: c." in said
    assert "cargo publish --locked -p c\n" in summary


def test_a_full_re_run_uploads_nothing(tmp_path: Path) -> None:
    code, said, outputs, summary = _plan(tmp_path, "a/1.2.0 200\nb/1.2.0 200\nc/1.2.0 200\n")
    assert (code, outputs, summary) == (0, "upload=\nuploaded=a b c\n", ""), said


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
    code, said, outputs, _ = _plan(tmp_path, answers)
    assert code == 1, said
    assert outputs == ""
    assert "First upload" not in said
