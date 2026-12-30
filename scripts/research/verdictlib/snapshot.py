"""The committed snapshot: JSON Lines in parts, with a SHA-256 for each part in `meta.json`.

It holds no login, title or message text. It is plain text so that the repository's privacy check can read it;
repeated names are numbers into the list in `names.json`, and the times of checks and statuses are seconds after the
merge (negative: before it).
"""

import hashlib
from collections.abc import Iterable, Sequence
from dataclasses import dataclass
from datetime import datetime, timedelta
from pathlib import Path
from typing import Final

from verdictlib import jsonio
from verdictlib.checks import Run, Status
from verdictlib.protocol import parse_time

# The gate refuses an added file above 1 MB, so the snapshot is cut into parts below that.
PART_BYTES: Final = 900_000
META: Final = "meta.json"
TABLE: Final = "names.json"
_RUN_NAMES: Final = 3


@dataclass(frozen=True, slots=True, kw_only=True)
class Entry:
    """One PR of the study. `group` is the key of its matched set: the case's `repo#number`."""

    repo: str
    number: int
    group: str
    case: bool
    merged_at: datetime
    additions: int
    deletions: int
    revert_days: float | None
    rules: tuple[str, ...]
    mention: bool
    runs: tuple[Run, ...]
    statuses: tuple[Status, ...]

    @property
    def key(self) -> str:
        return f"{self.repo}#{self.number}"


def _stamp(moment: datetime | None) -> str | None:
    return None if moment is None else moment.strftime("%Y-%m-%dT%H:%M:%SZ")


def _offset(moment: datetime | None, merged: datetime) -> int | None:
    return None if moment is None else round((moment - merged).total_seconds())


def _moment(value: object, merged: datetime) -> datetime | None:
    return None if value is None else merged + timedelta(seconds=jsonio.integer(value))


def _line(entry: Entry, table: dict[str, int]) -> str:
    def name(value: str) -> int:
        return table.setdefault(value, len(table))

    return jsonio.dumps(
        {
            "repo": entry.repo,
            "number": entry.number,
            "set": entry.group,
            "case": entry.case,
            "merged_at": _stamp(entry.merged_at),
            "additions": entry.additions,
            "deletions": entry.deletions,
            "revert_days": None if entry.revert_days is None else round(entry.revert_days, 5),
            "label_source": list(entry.rules),
            "mention": entry.mention,
            "runs": [
                [
                    name(r.app),
                    name(r.workflow),
                    name(r.name),
                    r.conclusion,
                    _offset(r.started_at, entry.merged_at),
                    _offset(r.completed_at, entry.merged_at),
                ]
                for r in entry.runs
            ],
            "statuses": [[name(s.context), s.state, _offset(s.created_at, entry.merged_at)] for s in entry.statuses],
        }
    )


def _entry(value: object, names: Sequence[str]) -> Entry:
    table = jsonio.obj(value)

    def name(item: object) -> str:
        return names[item] if isinstance(item, int) else jsonio.text(item)

    merged = parse_time(jsonio.text(table["merged_at"]))
    runs: list[Run] = []
    for item in jsonio.arr(table["runs"]):
        row = jsonio.arr(item)
        app, workflow, check = (name(part) for part in row[:_RUN_NAMES])
        conclusion, started, completed = row[_RUN_NAMES:]
        runs.append(
            Run(app, workflow, check, jsonio.opt_text(conclusion), _moment(started, merged), _moment(completed, merged))
        )
    statuses: list[Status] = []
    for item in jsonio.arr(table["statuses"]):
        context, state, created = jsonio.arr(item)
        statuses.append(Status(name(context), jsonio.text(state), merged + timedelta(seconds=jsonio.integer(created))))
    days = table["revert_days"]
    return Entry(
        repo=jsonio.text(table["repo"]),
        number=jsonio.integer(table["number"]),
        group=jsonio.text(table["set"]),
        case=table["case"] is True,
        merged_at=merged,
        additions=jsonio.integer(table["additions"]),
        deletions=jsonio.integer(table["deletions"]),
        revert_days=None if days is None else jsonio.number(days),
        rules=tuple(jsonio.text(rule) for rule in jsonio.arr(table["label_source"])),
        mention=table["mention"] is True,
        runs=tuple(runs),
        statuses=tuple(statuses),
    )


def _pack(lines: Sequence[str]) -> list[bytes]:
    """Join the lines into parts, each under the limit unless a single line is larger."""
    parts: list[bytes] = []
    current = bytearray()
    for line in lines:
        data = f"{line}\n".encode()
        if current and len(current) + len(data) > PART_BYTES:
            parts.append(bytes(current))
            current = bytearray()
        current += data
    parts.append(bytes(current))
    return parts


def write(folder: Path, entries: Iterable[Entry], counts: dict[str, object]) -> None:
    """Write the parts and, last, `meta.json` with their digests and the fetch counts."""
    ordered = sorted(entries, key=lambda e: (e.repo, e.group, not e.case, e.number))
    table: dict[str, int] = {}
    packed = _pack([_line(entry, table) for entry in ordered])
    folder.mkdir(parents=True, exist_ok=True)
    jsonio.write(folder / TABLE, list(table))
    digests = {TABLE: hashlib.sha256((folder / TABLE).read_bytes()).hexdigest()}
    for index, part in enumerate(packed):
        name = f"prs-{index:03}.jsonl"
        _ = (folder / name).write_bytes(part)
        digests[name] = hashlib.sha256(part).hexdigest()
    jsonio.write(folder / META, {"sha256": digests, "counts": counts})


def read(folder: Path) -> list[Entry]:
    """Read the parts `meta.json` names, after checking their digests."""
    if not (folder / META).exists():
        msg = f"no snapshot in {folder}: run fetch first"
        raise jsonio.DataError(msg)
    digests = jsonio.obj(jsonio.obj(jsonio.read(folder / META))["sha256"])
    names: list[str] = []
    contents: dict[str, bytes] = {}
    for name, digest in sorted(digests.items()):
        data = (folder / name).read_bytes()
        if hashlib.sha256(data).hexdigest() != digest:
            msg = f"{name} does not match its SHA-256 in {META}"
            raise jsonio.DataError(msg)
        contents[name] = data
    if TABLE in contents:
        names = [jsonio.text(item) for item in jsonio.arr(jsonio.loads(contents.pop(TABLE).decode()))]
    return [
        _entry(jsonio.loads(line), names) for data in contents.values() for line in data.decode().split("\n") if line
    ]
