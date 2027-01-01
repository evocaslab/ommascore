#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.14"
# dependencies = []
# ///
"""Check the justfile against the core recipe vocabulary, and the shared files against the template.

Usage:
    recipe-vocabulary.py [--offline] [--update]

Vocabulary: `just --dump --dump-format json` against `just/core-recipes.yaml` (name -> group); a missing core
recipe or a different group fails. Aliases do not count; an alias past its `# remove after YYYY-MM-DD` date warns.
Drift: the files listed under `shared:` in `.repo-template.yaml` against the template at `ref:` (skipped for the
template itself and with --offline). --update copies the template's files in and bumps `ref:` to its default
branch head; it never commits. Exit 1 lists one problem per line on stderr.
HQ practices/just-recipe-vocabulary.md.
"""

import datetime as dt
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import Final

_REMOVE_AFTER: Final[re.Pattern[str]] = re.compile(r"#\s*remove after (\d{4}-\d{2}-\d{2})")


def parse_simple_yaml(text: str) -> dict[str, str | list[str]]:
    """Parse the flat subset used here: `key: value` lines and `key:` followed by `- item` lines."""
    result: dict[str, str | list[str]] = {}
    current: list[str] | None = None
    for raw in text.splitlines():
        line = raw.split(" #", 1)[0].rstrip() if not raw.lstrip().startswith("#") else ""
        if not line.strip():
            continue
        if line.lstrip().startswith("- ") and current is not None:
            current.append(line.lstrip()[2:].strip())
            continue
        key, _, value = line.partition(":")
        value = value.strip()
        if value:
            result[key.strip()] = value
            current = None
        else:
            current = []
            result[key.strip()] = current
    return result


def _group_members(root: Path, group: str) -> set[str]:
    """Names of the recipes `just --list` shows under one group (aliases are not listed as recipes)."""
    argv = ["just", "--list", "--unsorted", "--list-heading", "", "--list-prefix", "", "--group", group]
    listed = subprocess.run(  # noqa: S603 - fixed just argv, no shell
        argv,
        cwd=root,
        capture_output=True,
        text=True,
        check=False,
    )
    return {
        line.split()[0] for line in listed.stdout.splitlines() if line.strip() and "alias" not in line.split("#")[0]
    }


def vocabulary_problems(root: Path) -> list[str]:
    """Core recipes missing from the justfile or in another group."""
    core = parse_simple_yaml((root / "just/core-recipes.yaml").read_text())
    members = {group: _group_members(root, str(group)) for group in set(core.values())}
    problems: list[str] = []
    for name, group in core.items():
        if name not in members[group]:
            problems.append(
                f"missing core recipe `{name}` in group {group} (missing, in another group, or only an alias)"
            )
    return problems


def alias_warnings(root: Path, today: dt.date) -> list[str]:
    """Aliases whose `remove after` date has passed."""
    out: list[str] = []
    for path in (root / "justfile", *sorted(root.glob("just/*.just"))):
        for number, line in enumerate(path.read_text().splitlines(), 1):
            match = _REMOVE_AFTER.search(line)
            if match and dt.date.fromisoformat(match.group(1)) < today:
                out.append(f"{path.relative_to(root)}:{number}: alias past its remove-after date {match.group(1)}")
    return out


def _files(base: Path, entries: list[str]) -> dict[str, Path]:
    found: dict[str, Path] = {}
    for entry in entries:
        path = base / entry
        if path.is_dir():
            found.update({str(p.relative_to(base)): p for p in sorted(path.rglob("*")) if p.is_file()})
        elif path.is_file():
            found[entry] = path
    return found


def _git(*args: str, cwd: Path | None = None) -> str:
    command = ["git", "-c", "core.fsmonitor=false", *args]
    done = subprocess.run(command, cwd=cwd, capture_output=True, text=True, check=True)  # noqa: S603 - fixed git argv, no shell
    return done.stdout.strip()


def drift(root: Path, config: dict[str, str | list[str]], *, update: bool) -> list[str]:
    """Shared files that differ from the template at `ref`; with `update` copy them in and bump `ref`."""
    shared = config.get("shared", [])
    source, ref = str(config["source"]), str(config["ref"])
    problems: list[str] = []
    with tempfile.TemporaryDirectory() as tmp:
        clone = Path(tmp) / "template"
        _ = _git("clone", "-q", "--no-checkout", source, str(clone))
        _ = _git("checkout", "-q", "HEAD" if update else ref, cwd=clone)
        theirs = _files(clone, list(shared))
        ours = _files(root, list(shared))
        for rel in sorted(theirs.keys() | ours.keys()):
            if rel not in ours:
                problems.append(f"shared file missing: {rel}")
            elif rel not in theirs:
                problems.append(f"shared file not in the template at {ref}: {rel}")
            elif theirs[rel].read_bytes() != ours[rel].read_bytes():
                problems.append(f"shared file changed: {rel}")
        if update:
            for rel, path in theirs.items():
                _ = (root / rel).parent.mkdir(parents=True, exist_ok=True)
                _ = shutil.copy2(path, root / rel)
            head = _git("rev-parse", "HEAD", cwd=clone)
            cfg = root / ".repo-template.yaml"
            _ = cfg.write_text(re.sub(r"(?m)^ref:.*$", f"ref: {head}", cfg.read_text()))
            return []
    return problems


def main() -> int:
    """Run both checks; return the exit code."""
    flags = set(sys.argv[1:])
    if flags - {"--offline", "--update"}:
        print(__doc__, file=sys.stderr)  # noqa: T201 - CLI output
        return 2
    update = "--update" in flags
    root = Path(_git("rev-parse", "--show-toplevel"))
    problems = vocabulary_problems(root)
    for warning in alias_warnings(root, dt.datetime.now(tz=dt.UTC).date()):
        print(f"warning: {warning}", file=sys.stderr)  # noqa: T201 - CLI output
    config = parse_simple_yaml((root / ".repo-template.yaml").read_text())
    if config.get("template") != "true" and (update or "--offline" not in flags):
        problems += drift(root, config, update=update)
    for problem in problems:
        print(problem, file=sys.stderr)  # noqa: T201 - CLI output
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
