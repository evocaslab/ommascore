"""Tests for the priority and dependency rules of scripts/docs/backlog.py against HQ's shared case table."""

import json
from pathlib import Path
from typing import Final

import pytest
from backlog import Item, band_of, dependency_problems, migrate_priority, parse_priority
from pydantic import BaseModel

_CASES: Final[Path] = Path(__file__).parent / "backlog-priority-cases.json"


class _Parse(BaseModel):
    input: str
    value: int = 0
    form: str


class _Band(BaseModel):
    priority: int
    band: str


class _Dep(BaseModel):
    id: str
    depends_on: str = ""


class _DepCase(BaseModel):
    items: list[_Dep]
    problems: list[str]


class _Cases(BaseModel):
    parse: list[_Parse]
    bands: list[_Band]
    dependencies: list[_DepCase]


_TABLE: Final[_Cases] = _Cases.model_validate(json.loads(_CASES.read_text(encoding="utf-8")))


@pytest.mark.parametrize("case", _TABLE.parse, ids=[repr(c.input) for c in _TABLE.parse])
def test_parse_priority(case: _Parse) -> None:
    number, form = parse_priority(case.input)
    assert form == case.form
    if form != "invalid":
        assert number == case.value


@pytest.mark.parametrize("case", _TABLE.bands, ids=[str(c.priority) for c in _TABLE.bands])
def test_band_of(case: _Band) -> None:
    assert band_of(case.priority) == case.band


@pytest.mark.parametrize("case", _TABLE.dependencies, ids=[str(n) for n, _ in enumerate(_TABLE.dependencies)])
def test_dependency_problems(case: _DepCase) -> None:
    items = [
        Item(path=Path(f"{d.id}.md"), fields={"id": d.id, "depends_on": d.depends_on}, title="t") for d in case.items
    ]
    assert sorted(dependency_problems(items)) == sorted(case.problems)


def test_migrate_priority_rewrites_words_only(tmp_path: Path) -> None:
    item = tmp_path / "B-261101-a.md"
    _ = item.write_text("---\nid: B-261101-a\npriority: high  # why\n---\n\n# T\n\npriority: low\n", encoding="utf-8")
    assert migrate_priority(tmp_path) == [item]
    assert item.read_text(encoding="utf-8") == "---\nid: B-261101-a\npriority: 10  # why\n---\n\n# T\n\npriority: low\n"
