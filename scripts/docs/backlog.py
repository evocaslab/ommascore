#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.14"
# dependencies = []
# ///
"""List or check the open backlog items in docs/backlog/ (one Markdown file per item).

Usage:
    uv run --script scripts/docs/backlog.py [--check] [--status STATUS] [--dir DIR] [--migrate-priority]

Without --check it prints the items grouped by status, highest priority first. With --check it only validates
the files (frontmatter fields, known status, priority, depends_on, id matching the file name, a title) and exits 1
on problems. `priority` is a signed integer (default 0); the words high, normal, low are rejected
(--migrate-priority rewrites them to 10, 0, -10). `depends_on` lists open item ids; an unknown id or a cycle fails.
The rule is HQ's (practices/docs-backlog-changelog.md, "Priority is a number"), without the tie-break score;
tests/backlog-priority-cases.json is HQ's shared test table.
"""

import argparse
import datetime as dt
import re
import sys
from dataclasses import dataclass
from pathlib import Path
from typing import Final

_ROOT: Final[Path] = Path(__file__).resolve().parent.parent.parent
_DEFAULT_DIR: Final[Path] = _ROOT / "docs" / "backlog"

# Order in which the listing shows the statuses; "done" is not a status: a done item is deleted.
STATUSES: Final[tuple[str, ...]] = ("in-progress", "review", "blocked", "todo", "design", "idea", "later")
_REQUIRED: Final[tuple[str, ...]] = ("id", "status", "requested", "area")
_NUMBER_RE: Final[re.Pattern[str]] = re.compile(r"^[+-]?[0-9]+$", re.ASCII)
PRIORITY_LIMIT: Final[int] = 1_000_000
LEGACY_PRIORITIES: Final[dict[str, int]] = {"high": 10, "normal": 0, "low": -10}
# (band, lowest priority in it); the last band has no floor.
BANDS: Final[tuple[tuple[str, int | None], ...]] = (
    ("urgent", 30),
    ("high", 10),
    ("normal", -9),
    ("low", -29),
    ("someday", None),
)
_ID_RE: Final[re.Pattern[str]] = re.compile(r"^B-\d{6}-[a-z0-9]+(?:-[a-z0-9]+)*$")


@dataclass(frozen=True)
class Item:
    """One backlog file."""

    path: Path
    fields: dict[str, str]
    title: str


def parse_priority(value: str) -> tuple[int, str]:
    """Return (number, form) for a `priority` value; form is `number`, `legacy` or `invalid`."""
    if not value:
        return 0, "number"
    if value in LEGACY_PRIORITIES:
        return LEGACY_PRIORITIES[value], "legacy"
    if _NUMBER_RE.match(value) and abs(int(value)) <= PRIORITY_LIMIT:
        return int(value), "number"
    return 0, "invalid"


def band_of(priority: int) -> str:
    """Return the band a priority number falls in."""
    for name, floor in BANDS:
        if floor is None or priority >= floor:
            return name
    return BANDS[-1][0]


def depends_on(item: Item) -> list[str]:
    """Return the ids in `depends_on` (`B-a, B-b` or `[B-a, B-b]`)."""
    value = item.fields.get("depends_on", "").strip().removeprefix("[").removesuffix("]")
    return [dep.strip() for dep in value.split(",") if dep.strip()]


def _cycle_problems(by_id: dict[str, Item]) -> list[str]:
    cycles: set[tuple[str, ...]] = set()
    done: set[str] = set()

    def walk(node: str, path: list[str]) -> None:
        if node in path:
            cycle = path[path.index(node) :]
            first = cycle.index(min(cycle))
            cycles.add(tuple(cycle[first:] + cycle[:first]))
            return
        if node in done:
            return
        done.add(node)
        path.append(node)
        for dep in sorted(d for d in depends_on(by_id[node]) if d in by_id):
            walk(dep, path)
        _ = path.pop()

    for start in sorted(by_id):
        walk(start, [])
    return [f"{cycle[0]}.md: `depends_on` cycle {' -> '.join((*cycle, cycle[0]))}" for cycle in sorted(cycles)]


def dependency_problems(items: list[Item]) -> list[str]:
    """Unknown ids and cycles in `depends_on`."""
    by_id = {item.path.stem: item for item in items}
    unknown = [
        f"{item.path.name}: `depends_on` names `{dep}`, which is not an open item (finished: remove it)"
        for item in items
        for dep in depends_on(item)
        if dep not in by_id
    ]
    return unknown + _cycle_problems(by_id)


def migrate_priority(directory: Path) -> list[Path]:
    """Rewrite the old priority words to numbers in the front matter; nothing else changes."""
    changed: list[Path] = []
    for path in sorted(directory.glob("B-*.md")):
        text = path.read_text(encoding="utf-8")
        head, sep, rest = text[4:].partition("\n---\n") if text.startswith("---\n") else ("", "", "")
        lines = head.split("\n")
        for index, line in enumerate(lines):
            key, colon, value = line.partition(":")
            word = value.split("#", 1)[0].strip()
            if colon and key.strip() == "priority" and word in LEGACY_PRIORITIES:
                lines[index] = f"{key}:{value.replace(word, str(LEGACY_PRIORITIES[word]), 1)}"
        new = "---\n" + "\n".join(lines) + sep + rest
        if sep and new != text:
            _ = path.write_text(new, encoding="utf-8")
            changed.append(path)
    return changed


def _parse(path: Path) -> Item:
    text = path.read_text(encoding="utf-8")
    fields: dict[str, str] = {}
    body = text
    if text.startswith("---\n"):
        head, sep, rest = text[4:].partition("\n---\n")
        if sep:
            body = rest
            for line in head.splitlines():
                key, colon, value = line.partition(":")
                if colon:
                    fields[key.strip()] = value.strip()
    title = next((line[2:].strip() for line in body.splitlines() if line.startswith("# ")), "")
    return Item(path=path, fields=fields, title=title)


def _problems(item: Item) -> list[str]:
    name = item.path.name
    problems = [f"{name}: missing `{key}`" for key in _REQUIRED if not item.fields.get(key)]
    item_id = item.fields.get("id", "")
    if item_id and item_id != item.path.stem:
        problems.append(f"{name}: id `{item_id}` does not match the file name")
    if item_id and not _ID_RE.match(item_id):
        problems.append(f"{name}: id `{item_id}` is not B-YYMMDD-<kebab-slug>")
    status = item.fields.get("status", "")
    if status and status not in STATUSES:
        hint = " (delete the file when an item is done)" if status == "done" else ""
        problems.append(f"{name}: unknown status `{status}`{hint}")
    requested = item.fields.get("requested", "")
    if requested:
        try:
            _ = dt.date.fromisoformat(requested)
        except ValueError:
            problems.append(f"{name}: `requested` is not a YYYY-MM-DD date")
    raw = item.fields.get("priority", "").split("#", 1)[0].strip()
    _, form = parse_priority(raw)
    if form != "number":
        problems.append(f"{name}: `priority` `{raw}` is not an integer (words are gone: --migrate-priority)")
    if not item.title:
        problems.append(f"{name}: no `# Title` heading")
    return problems


def load(directory: Path) -> list[Item]:
    """Parse every backlog file in the directory, sorted by file name."""
    return [_parse(path) for path in sorted(directory.glob("B-*.md"))]


def check(items: list[Item]) -> list[str]:
    """Return a problem line per invalid field."""
    return [problem for item in items for problem in _problems(item)] + dependency_problems(items)


def render(items: list[Item], status: str | None) -> str:
    """Render the items as a Markdown list grouped by status."""
    lines: list[str] = []
    for current in STATUSES:
        if status is not None and current != status:
            continue
        group = sorted(
            (item for item in items if item.fields.get("status") == current),
            key=lambda item: (
                -parse_priority(item.fields.get("priority", "").split("#", 1)[0].strip())[0],
                item.path.stem,
            ),
        )
        if not group:
            continue
        lines.append(f"## {current} ({len(group)})")
        lines.extend(f"- {item.path.stem} [{item.fields.get('area', '')}] {item.title}" for item in group)
        lines.append("")
    return "\n".join(lines)


class _Args(argparse.Namespace):
    check: bool = False
    status: str | None = None
    dir: Path = _DEFAULT_DIR
    migrate_priority: bool = False


def main(argv: list[str]) -> int:
    """Run the command line; return the exit code."""
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0] if __doc__ else None)
    _ = parser.add_argument("--check", action="store_true", help="only validate the files")
    _ = parser.add_argument("--status", choices=STATUSES, help="list only this status")
    _ = parser.add_argument("--dir", type=Path, default=_DEFAULT_DIR, help="backlog directory")
    _ = parser.add_argument("--migrate-priority", action="store_true", help="rewrite priority words to numbers")
    args = parser.parse_args(argv, namespace=_Args())
    if args.migrate_priority:
        for path in migrate_priority(args.dir):
            _ = sys.stdout.write(f"migrated {path.name}\n")
        return 0
    items = load(args.dir)
    problems = check(items)
    if problems:
        _ = sys.stderr.write("\n".join(problems) + "\n")
        return 1
    if not args.check:
        _ = sys.stdout.write(render(items, args.status))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
