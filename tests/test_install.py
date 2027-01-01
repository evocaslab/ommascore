"""scripts/install.sh: it installs what the release lists, and nothing that does not match it.

`curl`, `uname` and `gh` are stand-ins on PATH, so the tests run offline.
"""

import hashlib
import io
import os
import shutil
import subprocess
import tarfile
from pathlib import Path

import pytest

ROOT = Path(__file__).parent.parent
ARCHIVE = "ommascore-v9.9.9-x86_64-unknown-linux-musl.tar.gz"

# `curl ... URL`: the release from api.github.com, the archive from the download URL (to the `--output` file).
CURL = """#!/usr/bin/env bash
out=""
while [[ $# -gt 1 ]]; do
    [[ "$1" == --output ]] && out="$2"
    shift
done
case "$1" in
*/releases/latest | */releases/tags/v9.9.9) cat "${FIXTURE}/release.json" ;;
*/releases/download/v9.9.9/*) cp "${FIXTURE}/${1##*/}" "${out}" ;;
*) exit 22 ;;
esac
"""


def _stand_in(folder: Path, name: str, text: str) -> None:
    path = folder / name
    _ = path.write_text(text, encoding="utf-8")
    path.chmod(0o755)


def _install(work: Path, *args: str, digest: str | None = None, signed_in: bool = False) -> tuple[int, str, Path]:
    """Run the installer against a made-up release; give the exit code, what it said and the install folder."""
    fixture, stubs, dest = work / "release", work / "bin", work / "installed"
    fixture.mkdir()
    stubs.mkdir()
    with tarfile.open(fixture / ARCHIVE, "w:gz") as archive:
        content = b"#!/bin/sh\necho ommascore 9.9.9\n"
        info = tarfile.TarInfo("./ommascore")
        info.size, info.mode = len(content), 0o755
        archive.addfile(info, io.BytesIO(content))
    real = hashlib.sha256((fixture / ARCHIVE).read_bytes()).hexdigest()
    _ = (fixture / "release.json").write_text(
        f"""{{
  "tag_name": "v9.9.9",
  "name": "v9.9.9",
  "assets": [
    {{
      "name": "other.tar.gz",
      "digest": "sha256:0"
    }},
    {{
      "name": "{ARCHIVE}",
      "digest": "sha256:{digest or real}"
    }}
  ]
}}
""",
        encoding="utf-8",
    )
    _stand_in(stubs, "curl", CURL)
    _stand_in(stubs, "uname", '#!/bin/sh\n[ "$1" = -s ] && echo Linux || echo x86_64\n')
    gh = '#!/bin/sh\n[ "$1" = auth ] && [ "$2" = status ]\n' if signed_in else "#!/bin/sh\nexit 1\n"
    _stand_in(stubs, "gh", gh)
    bash = shutil.which("bash")
    assert bash is not None
    run = subprocess.run(  # noqa: S603 - the repository's own script
        [bash, str(ROOT / "scripts" / "install.sh"), *args],
        env={
            "PATH": f"{stubs}{os.pathsep}{os.environ['PATH']}",
            "FIXTURE": str(fixture),
            "OMMASCORE_INSTALL_DIR": str(dest),
            "HOME": str(work),
        },
        capture_output=True,
        text=True,
        check=False,
    )
    return run.returncode, run.stdout + run.stderr, dest


@pytest.mark.parametrize("args", [(), ("v9.9.9",)])
def test_it_installs_the_archive_of_the_release(tmp_path: Path, args: tuple[str, ...]) -> None:
    code, said, dest = _install(tmp_path, *args)
    assert code == 0, said
    assert os.access(dest / "ommascore", os.X_OK)
    assert "SHA-256 only" in said


def test_an_archive_that_does_not_match_the_release_is_not_installed(tmp_path: Path) -> None:
    code, said, dest = _install(tmp_path, digest="0" * 64)
    assert code == 1, said
    assert "nothing installed" in said
    assert not dest.exists()


def test_an_unknown_version_fails(tmp_path: Path) -> None:
    code, said, dest = _install(tmp_path, "v0.0.0")
    assert code == 1, said
    assert not dest.exists()


def test_failed_attestation_prevents_installation(tmp_path: Path) -> None:
    code, said, dest = _install(tmp_path, signed_in=True)
    assert code == 1, said
    assert "did not verify: nothing installed" in said
    assert not dest.exists()
