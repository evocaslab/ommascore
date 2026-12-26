"""OmmaScore in pure Python: `check-result/1` and `/2` records, health, policies, verdict and `verdict-report/1`.

One file, standard library only, Python 3.14+. Copy it (vendor it) into the checker that needs it.
Source: https://github.com/evocaslab/ommascore (`bindings/python/ommascore.py`); the Rust crate `ommascore-core` is the
reference and the tests there compare the two. Licence: MIT OR Apache-2.0, at your option.

SPDX-FileCopyrightText: 2026 EvoCASLab
SPDX-License-Identifier: MIT OR Apache-2.0

No IO and no clock: `today` (`YYYY-MM-DD`) is an argument. Everything refused raises `OmmaScoreError` (the
"undecidable" of the specification, exit code 2 in a command).

Where it refuses what the Rust crate reads (it fails closed, it never gives another number):

- a record, `part`, `suppression` or policy table written as an array of its fields in order;
- a policy file that needs TOML 1.1 (for example a multi-line inline table): `tomllib` reads TOML 1.0;
- in `aggregate`, `verdict` and `report`, a `today` that is not a calendar date (the Rust command refuses it too).
"""

import hashlib
import json
import math
import re
import tomllib
from collections.abc import Callable, Sequence
from dataclasses import dataclass, replace
from enum import StrEnum
from typing import Final, TypeIs, override

SCHEMA_ID: Final = "check-result/1"
# The schema id a version 2 record carries in its `schema` field.
SCHEMA_ID_2: Final = "check-result/2"
REPORT_SCHEMA_ID: Final = "verdict-report/1"
DIFF_SCHEMA_ID: Final = "diff-report/1"
# The end of the check id under which a findings-only tool says that its run finished.
_RUN: Final = ".run"
DEFAULT_POLICY: Final = "strict@2"
MAX_SCORE: Final = 100
MAX_SUPPRESSION_DAYS: Final = 90

# The built-in policy files, byte for byte as in `crates/core/policies/`: the report carries their SHA-256.
STRICT_2_TOML: Final = """\
# strict@2: the default when no policy is named (the strictest policy is the default).
name = "strict"
version = 2

[score]                       # how health is computed
warn_credit = 0.5
confidence_weighting = true
critical_cap = { health_max = 49, min_severity = 90, min_confidence = 70 }
# The longest a suppression holds, by severity: the more it hides, the sooner a person looks again.
suppression_days = { critical = 7, high = 30, medium = 60, low = 90, info = 90 }

[accept]                      # every rule must hold for accept
no_fail_at = { min_severity = 40, min_confidence = 0 }    # no active fail from medium up, however sure
min_health = 90               # the "good" band
min_coverage = 80             # percent of the weight that was really checked
required_members = "all-ran"  # a checker that did not run (error) rejects: fail closed
suppressions = "unexpired"    # an expired or reasonless suppression counts as an active fail
unknown_health = "reject"     # no counted result: no evidence, so no accept
max_suppressed_share = 10     # suppressions cannot move more than the 10 points min_health allows
min_checker_health = 90       # each checker by itself is in the "good" band
min_certainty = 70            # the weighted mean confidence is "sure", as the critical cap asks
"""

STRICT_TOML: Final = """\
# strict@1: the default when no policy is named (the strictest policy is the default).
name = "strict"
version = 1

[score]                       # how health is computed (same in every built-in policy)
warn_credit = 0.5
confidence_weighting = true
critical_cap = { health_max = 49, min_severity = 90, min_confidence = 70 }

[accept]                      # every rule must hold for accept
no_fail_at = { min_severity = 40, min_confidence = 0 }    # no active fail from medium up, however sure
min_health = 90               # the "good" band
min_coverage = 80             # percent of the weight that was really checked
required_members = "all-ran"  # a checker that did not run (error) rejects: fail closed
suppressions = "unexpired"    # an expired or reasonless suppression counts as an active fail
unknown_health = "reject"     # no counted result: no evidence, so no accept
"""
STANDARD_TOML: Final = """\
# standard@1: opt-in. A first scan of an old repo, a lab target. Looser than strict@1 on three rules.
name = "standard"
version = 1

[score]
warn_credit = 0.5
confidence_weighting = true
critical_cap = { health_max = 49, min_severity = 90, min_confidence = 70 }

[accept]
no_fail_at = { min_severity = 90, min_confidence = 70 }   # only a sure critical fail rejects
min_health = 50
min_coverage = 50
required_members = "all-ran"
suppressions = "unexpired"
unknown_health = "reject"
"""
_BUILTINS: Final = {"strict@2": STRICT_2_TOML, "strict@1": STRICT_TOML, "standard@1": STANDARD_TOML}

# What Rust's `str::trim` removes (Unicode `White_Space`). `str.strip()` would also remove U+001C to U+001F.
_WHITE_SPACE: Final = "\t\n\v\f\r \x85\xa0\u1680" + "".join(map(chr, range(0x2000, 0x200B))) + "\u2028\u2029\u202f"
_BLANK: Final = _WHITE_SPACE + "\u205f\u3000"
_SURROGATE: Final = re.compile(r"[\ud800-\udfff]")
_DATE: Final = re.compile(r"([0-9]{4})-([0-9]{2})-([0-9]{2})")
_WHERE_PREFIXES: Final = ("file:", "inline:", "baseline:")
# The kind only version 2 has: a skip given to one run by a command flag.
_FLAG_PREFIX: Final = "flag:"
_PARTIAL_BELOW: Final = 50
_U32_MAX: Final = 2**32 - 1
_FEBRUARY: Final = 2
_HALF: Final = 0.5
# `json.loads` is typed as giving anything; as `object` every value has to be checked before use.
_LOADS: Final[Callable[..., object]] = json.loads


class OmmaScoreError(ValueError):
    """The input cannot be judged."""


class RecordError(OmmaScoreError):
    """A record is not a valid `check-result/1` record."""


class PolicyError(OmmaScoreError):
    """A policy file is not usable, or `name@version` names no built-in policy."""


class MixedSubjectsError(OmmaScoreError):
    """The records name more than one subject, so there is no one health value for them."""


class Outcome(StrEnum):
    PASS = "pass"  # noqa: S105 - the outcome name of the standard, not a password
    GOOD = "good"
    FAIL = "fail"
    WARN = "warn"
    INFO = "info"
    NOT_APPLICABLE = "n-a"
    UNKNOWN = "unknown"
    ERROR = "error"


class PartKind(StrEnum):
    COMPONENT = "component"
    PACKAGE = "package"
    DIRECTORY = "directory"
    SERVICE = "service"
    DEPENDENCY = "dependency"
    FILE = "file"


class SuppressionState(StrEnum):
    ACTIVE = "active"
    EXPIRED = "expired"
    UNUSED = "unused"
    NO_REASON = "no-reason"


_GOOD: Final = frozenset({Outcome.PASS, Outcome.GOOD})
_BAD: Final = frozenset({Outcome.FAIL, Outcome.WARN})
_UNCHECKED: Final = frozenset({Outcome.UNKNOWN, Outcome.ERROR})
_SILENT: Final = frozenset({Outcome.INFO, Outcome.NOT_APPLICABLE})


# Dates


def _date_parts(text: str) -> tuple[int, int, int] | None:
    """Year, month and day of a strict `YYYY-MM-DD` calendar date (year 0000 included, unlike `datetime.date`)."""
    match = _DATE.fullmatch(text)
    if match is None:
        return None
    year, month, day = int(match[1]), int(match[2]), int(match[3])
    leap = year % 4 == 0 and (year % 100 != 0 or year % 400 == 0)
    lengths = (31, 29 if leap else 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31)
    if not 1 <= month <= len(lengths) or not 1 <= day <= lengths[month - 1]:
        return None
    return year, month, day


def is_calendar_date(text: str) -> bool:
    """Tell whether `text` is a real Gregorian date written as `YYYY-MM-DD`."""
    return _date_parts(text) is not None


def _day_number(text: str) -> int | None:
    """Days since 1970-01-01 (H. Hinnant's algorithm); none when `text` is not a calendar date."""
    parts = _date_parts(text)
    if parts is None:
        return None
    year, month, day = parts
    year -= month <= _FEBRUARY
    era, year_of_era = divmod(year, 400)
    shifted_month = month - 3 if month > _FEBRUARY else month + 9
    day_of_year = (153 * shifted_month + 2) // 5 + day - 1
    day_of_era = year_of_era * 365 + year_of_era // 4 - year_of_era // 100 + day_of_year
    return era * 146_097 + day_of_era - 719_468


# Strict reading of JSON and TOML values


def _is_table(value: object) -> TypeIs[dict[str, object]]:
    """Narrow a parsed JSON object or TOML table; both have text keys only."""
    return isinstance(value, dict)


def _table(value: object, what: str, allowed: tuple[str, ...]) -> dict[str, object]:
    if not _is_table(value):
        msg = f"{what} is not an object"
        raise OmmaScoreError(msg)
    unknown = [key for key in value if key not in allowed]
    if unknown:
        msg = f"{what} has an unknown field {unknown[0]!r}"
        raise OmmaScoreError(msg)
    return value


def _required(table: dict[str, object], key: str) -> object:
    if key not in table:
        msg = f"missing field {key!r}"
        raise OmmaScoreError(msg)
    return table[key]


def _text(value: object, field: str) -> str:
    if not isinstance(value, str) or _SURROGATE.search(value):
        msg = f"{field} is not a text"
        raise OmmaScoreError(msg)
    return value


def _optional_text(table: dict[str, object], key: str, field: str) -> str | None:
    value = table.get(key)
    return None if value is None else _text(value, field)


def _integer(value: object, field: str, maximum: int = MAX_SCORE) -> int:
    """Read a whole number 0 to `maximum`; a bool or a number with a fraction or exponent is not one."""
    if type(value) is not int or value < 0:
        msg = f"{field} is not a whole number from 0 to {maximum}"
        raise OmmaScoreError(msg)
    if value > maximum:
        msg = f"{field} {value} is above {maximum}"
        raise OmmaScoreError(msg)
    return value


def _choice[E: StrEnum](value: object, kind: type[E], field: str) -> E:
    text = _text(value, field)
    for member in kind:
        if member.value == text:
            return member
    msg = f"{field} {text!r} is not one of {', '.join(member.value for member in kind)}"
    raise OmmaScoreError(msg)


def _flag(value: object, field: str) -> bool:
    if not isinstance(value, bool):
        msg = f"{field} is not true or false"
        raise OmmaScoreError(msg)
    return value


def _without_none(pairs: Sequence[tuple[str, object]]) -> dict[str, object]:
    return {key: value for key, value in pairs if value is not None}


# The record


@dataclass(frozen=True, slots=True, kw_only=True)
class Part:
    """The piece of the subject a record is about."""

    kind: PartKind
    id: str
    parent: str | None = None

    def to_dict(self) -> dict[str, object]:
        return _without_none((("kind", str(self.kind)), ("id", self.id), ("parent", self.parent)))


@dataclass(frozen=True, slots=True, kw_only=True)
class Suppression:
    """A reasoned, expiring decision to look away; `where` is the JSON key `where`."""

    who: str | None = None
    why: str | None = None
    added: str | None = None
    until: str | None = None
    where: str | None = None
    state: SuppressionState | None = None

    def state_on(self, today: str, days: int = MAX_SUPPRESSION_DAYS) -> SuppressionState:
        """Where the suppression stands on `today`; anything that is not a date means it does not hold.

        It holds at most `days` days after `added`, never more than `MAX_SUPPRESSION_DAYS`.
        """
        if self.why is None or not self.why.strip(_BLANK):
            return SuppressionState.NO_REASON
        if self.state is not None and self.state != SuppressionState.ACTIVE:
            return self.state
        return SuppressionState.ACTIVE if self._in_window(today, days) else SuppressionState.EXPIRED

    def is_active(self, today: str, days: int = MAX_SUPPRESSION_DAYS) -> bool:
        return self.state_on(today, days) == SuppressionState.ACTIVE

    def _in_window(self, today: str, days: int) -> bool:
        day = _day_number(today)
        added = None if self.added is None else _day_number(self.added)
        if day is None or added is None:
            return False
        last = added + min(days, MAX_SUPPRESSION_DAYS)
        if self.until is not None:
            until = _day_number(self.until)
            if until is None:
                return False
            last = min(until, last)
        return added <= day <= last

    def to_dict(self) -> dict[str, object]:
        state = None if self.state is None else str(self.state)
        return _without_none(
            (
                ("who", self.who),
                ("why", self.why),
                ("added", self.added),
                ("until", self.until),
                ("where", self.where),
                ("state", state),
            )
        )


@dataclass(frozen=True, slots=True, kw_only=True)
class Record:
    """One result of one check on one subject (`check-result/1` or `check-result/2`).

    Read one with `parse_record`; write one with `to_json_line`, which validates it first.
    """

    subject: str
    check: str
    outcome: Outcome
    weight: int
    confidence: int
    checker: str | None = None
    evidence: str | None = None
    part: Part | None = None
    suppression: Suppression | None = None
    # `check-result/2`: `schema` names the version, and the four fields below need it.
    schema: str | None = None
    finding: str | None = None
    location: str | None = None
    fix: str | None = None
    url: str | None = None

    @property
    def severity(self) -> str | None:
        """The severity label of a `fail` or `warn`, from the weight; none on any other outcome."""
        if self.outcome not in _BAD or not 0 <= self.weight <= MAX_SCORE:
            return None
        bounds = ((90, "critical"), (70, "high"), (40, "medium"), (1, "low"))
        return next((label for lowest, label in bounds if self.weight >= lowest), "info")

    def is_suppressed(self, today: str) -> bool:
        return self.suppression is not None and self.suppression.is_active(today)

    def to_dict(self) -> dict[str, object]:
        """Give the record as JSON data: fields in the order of the standard, absent optional fields left out."""
        return _without_none(
            (
                ("subject", self.subject),
                ("check", self.check),
                ("checker", self.checker),
                ("outcome", str(self.outcome)),
                ("weight", self.weight),
                ("confidence", self.confidence),
                ("evidence", self.evidence),
                ("part", None if self.part is None else self.part.to_dict()),
                ("suppression", None if self.suppression is None else self.suppression.to_dict()),
                ("schema", self.schema),
                ("finding", self.finding),
                ("location", self.location),
                ("fix", self.fix),
                ("url", self.url),
            )
        )

    def validate(self) -> None:
        """Raise `RecordError` unless a reader would take this record (types, ranges, texts, suppression)."""
        _ = _record(self.to_dict())

    def to_json_line(self) -> str:
        """Validate the record and give it as one JSON line, without a newline."""
        self.validate()
        return _dumps(self.to_dict())


def _part(value: object) -> Part:
    table = _table(value, "part", ("kind", "id", "parent"))
    return Part(
        kind=_choice(_required(table, "kind"), PartKind, "part.kind"),
        id=_text(_required(table, "id"), "part.id"),
        parent=_optional_text(table, "parent", "part.parent"),
    )


def _date_field(table: dict[str, object], key: str) -> str | None:
    field = f"suppression.{key}"
    value = _optional_text(table, key, field)
    if value is not None and not is_calendar_date(value):
        msg = f"{field} {value!r} is not a YYYY-MM-DD calendar date"
        raise OmmaScoreError(msg)
    return value


def _suppression(value: object, *, version_2: bool) -> Suppression:
    table = _table(value, "suppression", ("who", "why", "added", "until", "where", "state"))
    where = _optional_text(table, "where", "suppression.where")
    prefixes = (*_WHERE_PREFIXES, _FLAG_PREFIX) if version_2 else _WHERE_PREFIXES
    if where is not None and not any(where.startswith(p) and len(where) > len(p) for p in prefixes):
        kinds = "inline:<path:line> or baseline:<file>"
        if version_2:
            kinds = "inline:<path:line>, baseline:<file> or flag:<name>"
        msg = f"suppression.where {where!r} is not file:<path>, {kinds}"
        raise OmmaScoreError(msg)
    state = table.get("state")
    return Suppression(
        who=_optional_text(table, "who", "suppression.who"),
        why=_optional_text(table, "why", "suppression.why"),
        added=_date_field(table, "added"),
        until=_date_field(table, "until"),
        where=where,
        state=None if state is None else _choice(state, SuppressionState, "suppression.state"),
    )


# The fields only a version 2 record may hold.
_VERSION_2_KEYS: Final = ("finding", "location", "fix", "url")

_RECORD_KEYS: Final = (
    "schema",
    *_VERSION_2_KEYS,
    "subject",
    "check",
    "checker",
    "outcome",
    "weight",
    "severity",
    "confidence",
    "evidence",
    "part",
    "suppression",
)


def _named(table: dict[str, object], key: str) -> str:
    value = _text(_required(table, key), key)
    if not value.strip(_BLANK):
        msg = f"{key} is empty"
        raise OmmaScoreError(msg)
    return value


def _weight(table: dict[str, object]) -> int:
    """Read `weight`, or its old name `severity`; never both."""
    if "weight" in table and "severity" in table:
        msg = "duplicate field: weight and its old name severity together"
        raise OmmaScoreError(msg)
    return _integer(table["severity"] if "severity" in table else _required(table, "weight"), "weight")


def _version(table: dict[str, object]) -> str | None:
    """Read `schema`; a record without it is version 1 and may hold no version 2 field."""
    schema = _optional_text(table, "schema", "schema")
    if schema is None:
        held = next((key for key in _VERSION_2_KEYS if table.get(key) is not None), None)
        if held is not None:
            msg = f'{held} is a check-result/2 field and the record has no "schema": "check-result/2"'
            raise OmmaScoreError(msg)
    elif schema != SCHEMA_ID_2:
        msg = f"schema {schema!r} is not check-result/2 (a record without schema is check-result/1)"
        raise OmmaScoreError(msg)
    return schema


def _record(value: object) -> Record:
    try:
        table = _table(value, "record", _RECORD_KEYS)
        part = table.get("part")
        suppression = table.get("suppression")
        schema = _version(table)
        return Record(
            schema=schema,
            finding=None if table.get("finding") is None else _named(table, "finding"),
            location=_optional_text(table, "location", "location"),
            fix=_optional_text(table, "fix", "fix"),
            url=_optional_text(table, "url", "url"),
            subject=_named(table, "subject"),
            check=_named(table, "check"),
            checker=_optional_text(table, "checker", "checker"),
            outcome=_choice(_required(table, "outcome"), Outcome, "outcome"),
            weight=_weight(table),
            confidence=_integer(_required(table, "confidence"), "confidence"),
            evidence=_optional_text(table, "evidence", "evidence"),
            part=None if part is None else _part(part),
            suppression=None if suppression is None else _suppression(suppression, version_2=schema is not None),
        )
    except OmmaScoreError as error:
        raise RecordError(str(error)) from error


def _unique_keys(pairs: list[tuple[str, object]]) -> dict[str, object]:
    table = dict(pairs)
    if len(table) != len(pairs):
        msg = "duplicate field"
        raise RecordError(msg)
    return table


def _no_constant(name: str) -> object:
    msg = f"{name} is not JSON"
    raise RecordError(msg)


def _whole_number(text: str) -> int | float:
    # The Rust reader takes `-0` for the float -0.0, which no integer field accepts.
    return -0.0 if text == "-0" else int(text)


def parse_record(line: str) -> Record:
    """Read one JSON record strictly and validate it."""
    try:
        value = _LOADS(line, object_pairs_hook=_unique_keys, parse_constant=_no_constant, parse_int=_whole_number)
    except RecordError:
        raise
    except (ValueError, RecursionError) as error:
        msg = f"not a JSON record: {error}"
        raise RecordError(msg) from error
    return _record(value)


def parse_records(text: str) -> list[Record]:
    """Read JSON Lines: one record per line, blank lines skipped; the error names the line."""
    records: list[Record] = []
    for number, line in enumerate(text.split("\n"), start=1):
        if not line.strip(_BLANK):
            continue
        try:
            records.append(parse_record(line))
        except RecordError as error:
            msg = f"line {number}: {error}"
            raise RecordError(msg) from error
    return records


def _dumps(value: dict[str, object]) -> str:
    """Write JSON as the Rust command does: compact, non-ASCII as it is."""
    return json.dumps(value, ensure_ascii=False, separators=(",", ":"))


# The policy


class RequiredMembers(StrEnum):
    ALL_RAN = "all-ran"
    ANY = "any"


class SuppressionRule(StrEnum):
    UNEXPIRED = "unexpired"
    IGNORE = "ignore"


class UnknownHealth(StrEnum):
    REJECT = "reject"
    ACCEPT = "accept"


@dataclass(frozen=True, slots=True, kw_only=True)
class CriticalCap:
    """One fail at or above these bounds caps health at `health_max`."""

    health_max: int
    min_severity: int
    min_confidence: int


@dataclass(frozen=True, slots=True, kw_only=True)
class SuppressionDays:
    """`[score.suppression_days]`: the longest a suppression holds, by the severity band of the record's weight."""

    critical: int | None = None
    high: int | None = None
    medium: int | None = None
    low: int | None = None
    info: int | None = None

    def limits(self) -> tuple[int, ...]:
        """Give the days of each level, critical first; a level left out holds the 90 days of the standard."""
        levels = (self.critical, self.high, self.medium, self.low, self.info)
        return tuple(MAX_SUPPRESSION_DAYS if days is None else days for days in levels)

    def for_weight(self, weight: int) -> int:
        bands = ((90, self.critical), (70, self.high), (40, self.medium), (1, self.low), (0, self.info))
        days = next((days for lowest, days in bands if weight >= lowest), None)
        return MAX_SUPPRESSION_DAYS if days is None else days


@dataclass(frozen=True, slots=True, kw_only=True)
class ScoreParams:
    """How health is computed: the `[score]` table of a policy."""

    warn_credit: float
    confidence_weighting: bool
    critical_cap: CriticalCap | None = None
    suppression_days: SuppressionDays = SuppressionDays()
    check_weights: tuple[tuple[str, int], ...] = ()
    checker_weights: tuple[tuple[str, int], ...] = ()

    def weight_of(self, record: Record) -> int:
        """Give the weight `record` is judged with: the policy's when `[score.weights]` names it."""
        for check, weight in self.check_weights:
            if check == record.check:
                return weight
        if record.checker is not None:
            own = _without_version(record.checker)
            for checker, weight in self.checker_weights:
                if _without_version(checker) == own:
                    return weight
        return record.weight

    def weighed(self, record: Record) -> Record:
        """Give `record` with the weight it is judged with."""
        weight = self.weight_of(record)
        return record if weight == record.weight else replace(record, weight=weight)

    def replaced_weights(self, records: Sequence[Record]) -> list[dict[str, object]]:
        """Give the weights of `records` that the policy changed, each once, in input order."""
        entries: list[dict[str, object]] = []
        for record in records:
            weight = self.weight_of(record)
            entry = _without_none(
                (("check", record.check), ("checker", record.checker), ("from", record.weight), ("to", weight))
            )
            if weight != record.weight and entry not in entries:
                entries.append(entry)
        return entries

    def suppresses(self, record: Record, today: str) -> bool:
        """Tell whether a suppression on `record` holds on `today`: what leaves it out of health."""
        held = record.suppression
        return held is not None and held.is_active(today, self.suppression_days.for_weight(self.weight_of(record)))

    def warn_credit_permille(self) -> int:
        """Give the credit of a `warn` in thousandths, rounded half up (not Python's `round`, which rounds to even)."""
        scaled = min(max(self.warn_credit, 0.0), 1.0) * 1000.0 if math.isfinite(self.warn_credit) else 0.0
        low = math.floor(scaled)
        return low + (scaled - low >= _HALF)


@dataclass(frozen=True, slots=True, kw_only=True)
class Areas:
    """`[areas]` of a policy: the area of each check or checker; a check entry wins. It changes no verdict."""

    checks: tuple[tuple[str, str], ...] = ()
    checkers: tuple[tuple[str, str], ...] = ()

    def __bool__(self) -> bool:
        return bool(self.checks or self.checkers)

    def of(self, record: Record) -> str | None:
        """Give the area of `record`; none when neither its check nor its checker is named. Nothing is guessed."""
        for check, area in self.checks:
            if check == record.check:
                return area
        if record.checker is not None:
            own = _without_version(record.checker)
            for checker, area in self.checkers:
                if _without_version(checker) == own:
                    return area
        return None


@dataclass(frozen=True, slots=True, kw_only=True)
class FailBound:
    """No active fail from this weight and confidence up."""

    min_severity: int
    min_confidence: int


@dataclass(frozen=True, slots=True, kw_only=True)
class AcceptRules:
    """The `[accept]` table: every rule must hold."""

    min_health: int
    min_coverage: int
    required_members: RequiredMembers
    suppressions: SuppressionRule
    unknown_health: UnknownHealth
    no_fail_at: FailBound | None = None
    max_suppressed_share: int | None = None
    min_checker_health: int | None = None
    min_certainty: int | None = None
    required_checkers: tuple[str, ...] = ()
    required_checks: tuple[str, ...] = ()


def _critical_cap(value: object) -> CriticalCap:
    keys = ("health_max", "min_severity", "min_confidence")
    table = _table(value, "critical_cap", keys)
    health_max, min_severity, min_confidence = (_integer(_required(table, key), "critical_cap") for key in keys)
    return CriticalCap(health_max=health_max, min_severity=min_severity, min_confidence=min_confidence)


def _fail_bound(value: object) -> FailBound:
    keys = ("min_severity", "min_confidence")
    table = _table(value, "no_fail_at", keys)
    min_severity, min_confidence = (_integer(_required(table, key), "no_fail_at") for key in keys)
    return FailBound(min_severity=min_severity, min_confidence=min_confidence)


def _suppression_days(value: object) -> SuppressionDays:
    keys = ("critical", "high", "medium", "low", "info")
    table = _table(value, "suppression_days", keys)
    days = {key: _integer(table[key], "suppression_days", MAX_SUPPRESSION_DAYS) for key in keys if key in table}
    return SuppressionDays(**days)


def _weight_table(value: object) -> tuple[tuple[str, int], ...]:
    if not _is_table(value):
        msg = "weights is not a table"
        raise OmmaScoreError(msg)
    for key in value:
        if not key.strip(_BLANK):
            msg = "[score.weights]: a key is blank"
            raise OmmaScoreError(msg)
    return tuple((key, _integer(weight, "weights")) for key, weight in sorted(value.items()))


def _weights(value: object) -> tuple[tuple[tuple[str, int], ...], tuple[tuple[str, int], ...]]:
    table = _table(value, "weights", ("checks", "checkers"))
    checks, checkers = (_weight_table(table.get(key, {})) for key in ("checks", "checkers"))
    if len({_without_version(name) for name, _ in checkers}) < len(checkers):
        msg = "[score.weights]: two keys name one checker"
        raise OmmaScoreError(msg)
    return checks, checkers


def _area_table(value: object) -> tuple[tuple[str, str], ...]:
    if not _is_table(value):
        msg = "[areas] is not a table"
        raise OmmaScoreError(msg)
    entries = tuple((key, _text(area, "areas")) for key, area in sorted(value.items()))
    if any(not key.strip(_BLANK) or not area.strip(_BLANK) for key, area in entries):
        msg = "[areas]: a key or an area is blank"
        raise OmmaScoreError(msg)
    return entries


def _areas(value: object) -> Areas:
    table = _table(value, "areas", ("checks", "checkers"))
    checks, checkers = (_area_table(table.get(key, {})) for key in ("checks", "checkers"))
    if len({_without_version(name) for name, _ in checkers}) < len(checkers):
        msg = "[areas]: two keys name one checker"
        raise OmmaScoreError(msg)
    return Areas(checks=checks, checkers=checkers)


def _score(value: object) -> ScoreParams:
    keys = ("warn_credit", "confidence_weighting", "critical_cap", "suppression_days", "weights")
    table = _table(value, "score", keys)
    credit = _required(table, "warn_credit")
    if not isinstance(credit, int | float) or isinstance(credit, bool) or not 0.0 <= credit <= 1.0:
        msg = f"warn_credit {credit!r} is not a number from 0.0 to 1.0"
        raise OmmaScoreError(msg)
    cap = table.get("critical_cap")
    checks, checkers = _weights(table.get("weights", {}))
    return ScoreParams(
        check_weights=checks,
        checker_weights=checkers,
        warn_credit=float(credit),
        confidence_weighting=_flag(_required(table, "confidence_weighting"), "confidence_weighting"),
        critical_cap=None if cap is None else _critical_cap(cap),
        suppression_days=_suppression_days(table.get("suppression_days", {})),
    )


def _is_list(value: object) -> TypeIs[list[object]]:
    return isinstance(value, list)


def _texts(table: dict[str, object], key: str) -> tuple[str, ...]:
    """Read an optional list of texts; left out, it is empty."""
    value = table.get(key, [])
    if not _is_list(value):
        msg = f"{key} is not a list"
        raise OmmaScoreError(msg)
    return tuple(_text(item, key) for item in value)


def _accept(value: object) -> AcceptRules:
    keys = (
        "no_fail_at",
        "min_health",
        "min_coverage",
        "required_members",
        "required_checkers",
        "required_checks",
        "suppressions",
        "unknown_health",
        "max_suppressed_share",
        "min_checker_health",
        "min_certainty",
    )
    table = _table(value, "accept", keys)
    bound = table.get("no_fail_at")
    share = table.get("max_suppressed_share")
    floor = table.get("min_checker_health")
    sure = table.get("min_certainty")
    return AcceptRules(
        min_certainty=None if sure is None else _integer(sure, "min_certainty"),
        max_suppressed_share=None if share is None else _integer(share, "max_suppressed_share"),
        min_checker_health=None if floor is None else _integer(floor, "min_checker_health"),
        no_fail_at=None if bound is None else _fail_bound(bound),
        min_health=_integer(_required(table, "min_health"), "min_health"),
        min_coverage=_integer(_required(table, "min_coverage"), "min_coverage"),
        required_members=_choice(_required(table, "required_members"), RequiredMembers, "required_members"),
        required_checkers=_texts(table, "required_checkers"),
        required_checks=_texts(table, "required_checks"),
        suppressions=_choice(_required(table, "suppressions"), SuppressionRule, "suppressions"),
        unknown_health=_choice(_required(table, "unknown_health"), UnknownHealth, "unknown_health"),
    )


def _merge(base: dict[str, object], own: object) -> dict[str, object]:
    """Put every key of `own` over `base`; tables are merged key by key, anything else replaces."""
    merged = dict(base)
    if _is_table(own):
        for key, value in own.items():
            below = merged.get(key)
            merged[key] = _merge(below, value) if _is_table(below) and _is_table(value) else value
    return merged


def _leaves(table: dict[str, object]) -> list[tuple[list[str], object]]:
    """Give the keys that are not tables, as paths, in key order."""
    out: list[tuple[list[str], object]] = []
    for key in sorted(table):
        value = table[key]
        if _is_table(value):
            out.extend(([key, *path], leaf) for path, leaf in _leaves(value))
        else:
            out.append(([key], value))
    return out


@dataclass(frozen=True)
class PolicyChange:
    """One value a policy file changes in the built-in policy it extends."""

    key: str
    before: object
    after: object
    looser: bool


def _policy_ref(policy: Policy) -> dict[str, object]:
    out: dict[str, object] = {
        "name": policy.name,
        "version": policy.version,
        "hash": policy.hash,
        "looser_than_default": policy.is_looser_than_default(),
    }
    if policy.base is not None:
        out["base"] = policy.base
    if policy.changes:
        out["changes"] = [{"key": c.key, "from": c.before, "to": c.after, "looser": c.looser} for c in policy.changes]
    return out


@dataclass(frozen=True, slots=True, kw_only=True)
class Policy:
    """A named, versioned policy; `hash` is the SHA-256 of the file text (after its base's, with `extends`)."""

    name: str
    version: int
    hash: str
    score: ScoreParams
    accept: AcceptRules
    base: str | None = None
    changes: tuple[PolicyChange, ...] = ()
    areas: Areas = Areas()

    @classmethod
    def parse(cls, text: str) -> Policy:
        """Read a policy file's text. Read the file as bytes and decode them, so line ends and the hash stay.

        A file with `extends = "name@version"` holds only its own name and version and the keys it changes in that
        built-in policy.
        """
        try:
            # The Rust reader skips a byte order mark, `tomllib` does not; the hash covers it in both.
            value: object = tomllib.loads(text.removeprefix("\ufeff"))
            if _is_table(value) and "extends" in value:
                return cls._extending(text, dict(value))
            return cls._checked(value, hashlib.sha256(text.encode()).hexdigest())
        except (ValueError, RecursionError) as error:
            msg = f"policy file is invalid: {error}"
            raise PolicyError(msg) from error

    @classmethod
    def _checked(cls, value: object, digest: str) -> Policy:
        table = _table(value, "policy", ("name", "version", "score", "accept", "areas"))
        return cls(
            name=_text(_required(table, "name"), "name"),
            version=_integer(_required(table, "version"), "version", _U32_MAX),
            hash=digest,
            score=_score(_required(table, "score")),
            accept=_accept(_required(table, "accept")),
            areas=_areas(table.get("areas", {})),
        )

    @classmethod
    def _extending(cls, text: str, own: dict[str, object]) -> Policy:
        base_id = _text(own.pop("extends"), "extends")
        base = cls.builtin(base_id)
        base_text = _BUILTINS[base_id]
        if "name" not in own or "version" not in own:
            msg = "a policy that extends another needs its own name and version"
            raise OmmaScoreError(msg)
        table: dict[str, object] = tomllib.loads(base_text)
        digest = hashlib.sha256((base_text + text).encode()).hexdigest()
        policy = cls._checked(_merge(table, own), digest)
        changes: list[PolicyChange] = []
        for path, value in _leaves(own):
            if path[0] not in ("score", "accept"):
                continue
            single = value
            for key in reversed(path):
                single = {key: single}
            only = cls._checked(_merge(table, single), "")
            if (only.score, only.accept) == (base.score, base.accept):
                continue
            before: object = table
            for key in path:
                before = before.get(key) if _is_table(before) else None
            changes.append(PolicyChange(".".join(path), before, value, only.is_looser_than(base)))
        return replace(policy, base=base_id, changes=tuple(changes))

    @classmethod
    def builtin(cls, policy_id: str = DEFAULT_POLICY) -> Policy:
        """Give a built-in policy by `name@version`: `strict@2` (the default), `strict@1` or `standard@1`."""
        text = _BUILTINS.get(policy_id)
        if text is None:
            msg = f"unknown policy {policy_id!r}; built in: {', '.join(_BUILTINS)}"
            raise PolicyError(msg)
        return cls.parse(text)

    def is_looser_than_default(self) -> bool:
        """Tell whether some setting can accept, or score higher, what `strict@2` would not."""
        return self.is_looser_than(Policy.builtin())

    def is_looser_than(self, base: Policy) -> bool:
        """Tell whether some setting can accept, or score higher, what `base` would not."""
        return _accept_is_looser(self.accept, base.accept) or _score_is_looser(self.score, base.score)


def _score_is_looser(mine: ScoreParams, base: ScoreParams) -> bool:
    cap, base_cap = mine.critical_cap, base.critical_cap
    cap_looser = base_cap is not None and (
        cap is None
        or cap.health_max > base_cap.health_max
        or cap.min_severity > base_cap.min_severity
        or cap.min_confidence > base_cap.min_confidence
    )
    # Any replaced weight: raising a pass lifts health, lowering a fail hides it.
    weights = (mine.check_weights, mine.checker_weights)
    held = zip(mine.suppression_days.limits(), base.suppression_days.limits(), strict=True)
    holds_longer = any(own > other for own, other in held)
    return (
        cap_looser
        or holds_longer
        or weights != (base.check_weights, base.checker_weights)
        or mine.warn_credit_permille() > base.warn_credit_permille()
        or (base.confidence_weighting and not mine.confidence_weighting)
    )


def _accept_is_looser(mine: AcceptRules, strict: AcceptRules) -> bool:
    bound, base = mine.no_fail_at, strict.no_fail_at
    bound_looser = base is not None and (
        bound is None or bound.min_severity > base.min_severity or bound.min_confidence > base.min_confidence
    )
    # An optional rule the base has: off, or more forgiving, is looser.
    share = strict.max_suppressed_share
    looser_share = share is not None and (mine.max_suppressed_share is None or mine.max_suppressed_share > share)
    floors = (
        (mine.min_checker_health, strict.min_checker_health),
        (mine.min_certainty, strict.min_certainty),
    )
    lower_floor = any(base is not None and (own is None or own < base) for own, base in floors)
    # A checker is required whatever its version; a check by its id.
    own_checkers = {_without_version(name) for name in mine.required_checkers}
    checker_dropped = any(_without_version(name) not in own_checkers for name in strict.required_checkers)
    check_dropped = any(check not in mine.required_checks for check in strict.required_checks)
    return (
        bound_looser
        or checker_dropped
        or check_dropped
        or looser_share
        or lower_floor
        or mine.min_health < strict.min_health
        or mine.min_coverage < strict.min_coverage
        or (mine.required_members == RequiredMembers.ANY and strict.required_members == RequiredMembers.ALL_RAN)
        or (mine.suppressions == SuppressionRule.IGNORE and strict.suppressions == SuppressionRule.UNEXPIRED)
        or (mine.unknown_health == UnknownHealth.ACCEPT and strict.unknown_health == UnknownHealth.REJECT)
    )


# Health


@dataclass(frozen=True, slots=True, kw_only=True)
class CapApplied:
    """The cap, when it lowered health."""

    rule: str
    fails: int
    health_max: int


@dataclass(frozen=True, slots=True, kw_only=True)
class Health:
    """The aggregate of one set of records; a `value` of none is unknown, never green."""

    value: int | None
    uncapped: int | None
    coverage: int | None
    partial: bool
    certainty: int | None
    cap: CapApplied | None
    counted: int
    suppressed_count: int
    suppressed_weight_share: int


def _check_input(records: Sequence[Record], today: str) -> None:
    """Refuse the whole set: a bad `today`, an invalid record or a second subject."""
    if not is_calendar_date(today):
        msg = f"today {today!r} is not a YYYY-MM-DD calendar date"
        raise OmmaScoreError(msg)
    for record in records:
        record.validate()
    for record in records:
        if record.subject != records[0].subject:
            msg = (
                f"records of different subjects ({records[0].subject!r} and {record.subject!r}): "
                "judge one subject at a time"
            )
            raise MixedSubjectsError(msg)


def _ratio(part: int, whole: int) -> int | None:
    """Give `part / whole` in percent, rounded half up and at most 100; none when there is nothing to weigh."""
    if whole == 0:
        return None
    return min((200 * part + whole) // (2 * whole), 100)


def _mass(record: Record) -> int:
    """Give what a suppressed record weighs for the suppressed share: its weight at confidence 100, or 0."""
    if record.outcome in _GOOD or record.outcome in _BAD or record.outcome in _UNCHECKED:
        return max(record.weight, 1) * 100
    return 0


def aggregate(records: Sequence[Record], params: ScoreParams, today: str) -> Health:
    """Health and coverage of the records of one subject; `today` decides which suppressions hold."""
    _check_input(records, today)
    warn = params.warn_credit_permille()
    cap = params.critical_cap
    earned = total = checked = unchecked = counted = cap_fails = 0
    suppressed_count = suppressed_weight = sure = askable = 0
    for record in (params.weighed(r) for r in records):
        if params.suppresses(record, today):
            suppressed_count += 1
            # At full confidence: a finding nobody judges must not shrink by calling itself unsure.
            suppressed_weight += _mass(record)
            continue
        if record.outcome in _GOOD or record.outcome in _BAD:
            weight = max(record.weight, 1) * (record.confidence if params.confidence_weighting else 100)
            credit = 1000 if record.outcome in _GOOD else warn if record.outcome == Outcome.WARN else 0
            earned += weight * credit
            total += weight * 1000
            checked += weight
            counted += 1
            # Certainty reads `confidence` whether or not health does.
            sure += max(record.weight, 1) * record.confidence
            askable += max(record.weight, 1) * 100
            if (
                record.outcome == Outcome.FAIL
                and cap is not None
                and record.weight >= cap.min_severity
                and record.confidence >= cap.min_confidence
            ):
                cap_fails += 1
        elif record.outcome in _UNCHECKED:
            unchecked += max(record.weight, 1) * 100
    value = uncapped = _ratio(earned, total)
    applied = None
    if uncapped is not None and cap is not None and cap_fails > 0 and uncapped > cap.health_max:
        value = cap.health_max
        applied = CapApplied(rule="critical-cap", fails=cap_fails, health_max=cap.health_max)
    coverage = _ratio(checked, checked + unchecked)
    return Health(
        value=value,
        uncapped=uncapped,
        coverage=coverage,
        partial=coverage is not None and coverage < _PARTIAL_BELOW,
        certainty=_ratio(sure, askable),
        cap=applied,
        counted=counted,
        suppressed_count=suppressed_count,
        suppressed_weight_share=_ratio(suppressed_weight, checked + unchecked + suppressed_weight) or 0,
    )


# Health per area


@dataclass(frozen=True, slots=True, kw_only=True)
class AreaHealth:
    """The health of one area of a subject; `area` is none for the records given no area."""

    area: str | None
    health: int | None
    coverage: int | None
    partial: bool
    records: int

    def to_dict(self) -> dict[str, object]:
        return {
            "area": self.area,
            "health": self.health,
            "coverage": self.coverage,
            "partial": self.partial,
            "records": self.records,
        }


def by_area(records: Sequence[Record], areas: Areas, params: ScoreParams, today: str) -> list[AreaHealth]:
    """`aggregate` for each area, areas in the order they first appear; none when `areas` names nothing."""
    _check_input(records, today)
    if not areas:
        return []
    groups: dict[str | None, list[Record]] = {}
    for record in records:
        groups.setdefault(areas.of(record), []).append(record)
    out: list[AreaHealth] = []
    for area, own in groups.items():
        health = aggregate(own, params, today)
        out.append(
            AreaHealth(
                area=area, health=health.value, coverage=health.coverage, partial=health.partial, records=len(own)
            )
        )
    return out


def weakest_area(areas: Sequence[AreaHealth]) -> AreaHealth | None:
    """Give the named area held worst: unknown health first, then lowest health, lowest coverage, first to appear.

    An area with nothing to weigh and the records given no area are not ranked.
    """
    ranked = [a for a in areas if a.area is not None and (a.health is not None or a.coverage is not None)]

    def rank(a: AreaHealth) -> tuple[int, int]:
        return -1 if a.health is None else a.health, -1 if a.coverage is None else a.coverage

    return min(ranked, key=rank, default=None)


# Verdict and report


@dataclass(frozen=True, slots=True, kw_only=True)
class RuleResult:
    """The result of one accept rule."""

    rule: str
    ok: bool
    detail: str


@dataclass(frozen=True, slots=True, kw_only=True)
class Verdict:
    """Accept or reject, with the rules and the health behind it; `str()` is the line the command prints."""

    accept: bool
    policy: Policy
    rules: tuple[RuleResult, ...]
    health: Health

    @property
    def required_listed(self) -> bool:
        """Whether the policy lists anything that must run; without it a check that never ran leaves no trace."""
        return bool(self.policy.accept.required_checkers or self.policy.accept.required_checks)

    @property
    def failed(self) -> tuple[RuleResult, ...]:
        return tuple(rule for rule in self.rules if not rule.ok)

    @property
    def exit_code(self) -> int:
        return 0 if self.accept else 1

    @override
    def __str__(self) -> str:
        line = f"verdict: {'accept' if self.accept else 'reject'} (policy {self.policy.name}@{self.policy.version}"
        if self.policy.is_looser_than_default():
            line += f", looser than default {DEFAULT_POLICY}"
        if self.failed:
            line += "; failed: " + "; ".join(f"{rule.rule} - {rule.detail}" for rule in self.failed)
        health, cap = self.health, self.health.cap
        line += "; health unknown" if health.value is None else f"; health {health.value}"
        if cap is not None:
            line += f" (capped by rule {cap.rule}: {cap.fails} critical fail)"
        if health.coverage is None:
            line += "; coverage unknown"
        else:
            line += f"; coverage {health.coverage} %{' partial' if health.partial else ''}"
        if not self.required_listed:
            line += "; no required checks listed"
        return line + ")"


def _without_version(checker: str) -> str:
    """Give the checker without a trailing version (`tool 1.2.0` and `tool 1.3.0` are one checker)."""
    name, space, version = checker.rpartition(" ")
    digits = version.lstrip("v")
    return name if space and digits and digits[0] in "0123456789" else checker


def _of_checker(record: Record, checker: str) -> bool:
    return record.checker is not None and _without_version(record.checker) == _without_version(checker)


def _missing_required(records: Sequence[Record], accept: AcceptRules) -> tuple[list[str], list[str]]:
    """Give the required checkers and checks, in policy order, without any counted record."""
    ran = [record for record in records if record.outcome in _GOOD or record.outcome in _BAD]
    checkers = [name for name in accept.required_checkers if not any(_of_checker(r, name) for r in ran)]
    checks = [check for check in accept.required_checks if not any(r.check == check for r in ran)]
    return checkers, checks


def _checker_of(record: Record) -> str | None:
    return None if record.checker is None else _without_version(record.checker)


def _by_checker(records: Sequence[Record]) -> list[tuple[str | None, list[Record]]]:
    """Group the records by checker without its version, in order of first appearance."""
    names = dict.fromkeys(_checker_of(record) for record in records)
    return [(name, [record for record in records if _checker_of(record) == name]) for name in names]


def _checkers_below(
    records: Sequence[Record], params: ScoreParams, minimum: int, today: str
) -> list[tuple[str | None, int | None]]:
    """Give the checkers below the floor.

    Those are the ones with a counted `fail` whose own health is below `minimum`, and the ones that have an `unknown`
    or `error` and no counted record at all (health `None`). Warnings and info alone never put a checker here.
    """
    below: list[tuple[str | None, int | None]] = []
    for name, own in _by_checker(records):
        health = aggregate(own, params, today).value
        live = [record.outcome for record in own if not params.suppresses(record, today)]
        if health is None:
            # A floor of 0 never rejects.
            if minimum > 0 and any(outcome in _UNCHECKED for outcome in live):
                below.append((name, health))
        elif health < minimum and Outcome.FAIL in live:
            below.append((name, health))
    return below


def _checkers_unsure(
    records: Sequence[Record], params: ScoreParams, minimum: int, today: str
) -> list[tuple[str | None, int]]:
    """Give the checkers whose own certainty, their warnings left out, is below `minimum`."""
    unsure: list[tuple[str | None, int]] = []
    for name, own in _by_checker(records):
        certainty = aggregate([record for record in own if record.outcome != Outcome.WARN], params, today).certainty
        if certainty is not None and certainty < minimum:
            unsure.append((name, certainty))
    return unsure


def _named_checkers(numbers: Sequence[tuple[str | None, int | None]]) -> str:
    """Name each checker with its number, `unknown` for none."""
    return ", ".join(
        f"{'(no checker)' if name is None else name} {'unknown' if number is None else number}"
        for name, number in numbers
    )


def _suppressions_detail(valid: int, behind: Sequence[Record]) -> str:
    """Say how many suppressions did not hold; with a reason but no start, "expired" alone would not say why."""
    detail = f"{valid} valid, {len(behind)} expired or without a reason"
    held = [record.suppression for record in behind if record.suppression is not None]
    undated = sum(one.added is None and bool((one.why or "").strip(_BLANK)) for one in held)
    if undated:
        detail += f"; {undated} of them without an added date, so it cannot hold"
    return detail


def _records_behind(rule: str, records: Sequence[Record], policy: Policy, today: str) -> list[Record]:
    """Give the records that count against `rule`, in input order."""
    accept = policy.accept
    bound = accept.no_fail_at
    checkers, checks = _missing_required(records, accept)
    floor = accept.min_checker_health
    below: set[str | None] = set()
    if rule == "min_checker_health" and floor is not None:
        below = {name for name, _ in _checkers_below(records, policy.score, floor, today)}

    def live(r: Record) -> bool:
        return not policy.score.suppresses(r, today)

    behind: dict[str, Callable[[Record], bool]] = {
        "no_fail_at": lambda r: (
            bound is not None
            and r.outcome == Outcome.FAIL
            and live(r)
            and policy.score.weight_of(r) >= bound.min_severity
            and r.confidence >= bound.min_confidence
        ),
        "min_health": lambda r: live(r) and r.outcome in _BAD,
        "min_coverage": lambda r: live(r) and r.outcome in _UNCHECKED,
        "required_members": lambda r: (
            r.outcome == Outcome.ERROR or r.check in checks or any(_of_checker(r, name) for name in checkers)
        ),
        "suppressions": lambda r: r.suppression is not None and live(r) and r.outcome in _BAD,
        # No record counted, so each of them is why.
        "unknown_health": lambda _: True,
        # The records whose suppression holds: what a reader has to look at.
        "max_suppressed_share": lambda r: accept.max_suppressed_share is not None and not live(r),
        "min_checker_health": lambda r: (
            live(r) and (r.outcome in _BAD or r.outcome in _UNCHECKED) and _checker_of(r) in below
        ),
        "min_certainty": lambda r: (
            accept.min_certainty is not None
            and live(r)
            and (r.outcome in _GOOD or r.outcome in _BAD)
            and r.confidence < accept.min_certainty
        ),
    }
    return [record for record in records if behind[rule](record)]


def _rules(records: Sequence[Record], policy: Policy, health: Health, today: str) -> tuple[RuleResult, ...]:
    """Judge every rule of `[accept]`, in policy order."""
    accept = policy.accept
    rules: list[RuleResult] = []

    def add(rule: str, *, ok: bool, detail: str) -> None:
        rules.append(RuleResult(rule=rule, ok=ok, detail=detail))

    bound = accept.no_fail_at
    if bound is not None:
        hits = _records_behind("no_fail_at", records, policy, today)
        first = f" [check {hits[0].check}]" if hits else ""
        detail = (
            f"{len(hits)} active fail at weight >= {bound.min_severity} and confidence >= {bound.min_confidence}{first}"
        )
        add("no_fail_at", ok=not hits, detail=detail)
    # With no counted result the number is unknown: `unknown_health` decides, not this rule.
    if health.value is None:
        add("min_health", ok=True, detail="health unknown, see unknown_health")
    else:
        add("min_health", ok=health.value >= accept.min_health, detail=f"health {health.value} >= {accept.min_health}")
    coverage = health.coverage or 0
    add("min_coverage", ok=coverage >= accept.min_coverage, detail=f"coverage {coverage} % >= {accept.min_coverage}")
    errors = sum(record.outcome == Outcome.ERROR for record in records)
    checkers, checks = _missing_required(records, accept)
    missing = [*(f"checker {name}" for name in checkers), *(f"check {check}" for check in checks)]
    detail = f"{errors} checker(s) did not run"
    if missing:
        detail += f"; missing required: {', '.join(missing)}"
    ran = (accept.required_members == RequiredMembers.ANY or errors == 0) and not missing
    add("required_members", ok=ran, detail=detail)
    valid = sum(policy.score.suppresses(record, today) for record in records)
    behind = _records_behind("suppressions", records, policy, today)
    bad = len(behind)
    held = accept.suppressions == SuppressionRule.IGNORE or bad == 0
    add("suppressions", ok=held, detail=_suppressions_detail(valid, behind))
    known = health.value is not None
    detail = "health known" if known else "no counted result"
    add("unknown_health", ok=known or accept.unknown_health == UnknownHealth.ACCEPT, detail=detail)
    return (*rules, *_optional_rules(records, policy, health, today))


def _optional_rules(records: Sequence[Record], policy: Policy, health: Health, today: str) -> tuple[RuleResult, ...]:
    """Judge the rules a policy states only when it sets them."""
    accept = policy.accept
    rules: list[RuleResult] = []

    def add(rule: str, *, ok: bool, detail: str) -> None:
        rules.append(RuleResult(rule=rule, ok=ok, detail=detail))

    limit = accept.max_suppressed_share
    if limit is not None:
        share = health.suppressed_weight_share
        detail = f"{share} % of the weight is suppressed ({health.suppressed_count} record(s)) <= {limit}"
        add("max_suppressed_share", ok=share <= limit, detail=detail)
    floor = accept.min_checker_health
    if floor is not None:
        below = _checkers_below(records, policy.score, floor, today)
        detail = f"{len(below)} checker(s) below health {floor}"
        if below:
            detail = f"{detail}: {_named_checkers(below)}"
        add("min_checker_health", ok=not below, detail=detail)
    sure = accept.min_certainty
    if sure is not None:
        # With no counted record the number is unknown: `unknown_health` decides, not this rule.
        if health.certainty is None:
            add("min_certainty", ok=True, detail="certainty unknown, see unknown_health")
        else:
            unsure = _checkers_unsure(records, policy.score, sure, today)
            detail = f"certainty {health.certainty} >= {sure}"
            if unsure:
                detail = f"{detail}; {len(unsure)} checker(s) below: {_named_checkers(unsure)}"
            add("min_certainty", ok=health.certainty >= sure and not unsure, detail=detail)
    return tuple(rules)


def verdict(records: Sequence[Record], policy: Policy, today: str) -> Verdict:
    """Judge the records of one subject with `policy`."""
    health = aggregate(records, policy.score, today)
    rules = _rules(records, policy, health, today)
    return Verdict(accept=all(rule.ok for rule in rules), policy=policy, rules=rules, health=health)


# The minimal fix

_FIXABLE: Final = _BAD | _UNCHECKED


def _impact(record: Record, params: ScoreParams, today: str) -> int:
    """How much fixing `record` can add: its weight times the credit it does not earn now."""
    scaled = record.outcome not in _UNCHECKED and params.confidence_weighting
    confidence = record.confidence if scaled else 100
    warned = record.outcome == Outcome.WARN and not params.suppresses(record, today)
    return max(params.weight_of(record), 1) * confidence * (1000 - (params.warn_credit_permille() if warned else 0))


def _apply(records: Sequence[Record], fixed: set[int]) -> list[Record]:
    """Give the records with those at `fixed` turned into a `pass` without a suppression."""
    return [
        replace(record, outcome=Outcome.PASS, suppression=None) if index in fixed else record
        for index, record in enumerate(records)
    ]


def _give_back(records: Sequence[Record], policy: Policy, today: str, fixed: set[int]) -> set[int]:
    """One pass, the smallest impact first: stop fixing each record the set still accepts without."""
    order = sorted(fixed, key=lambda index: (_impact(records[index], policy.score, today), -index))
    # Growing steps: a step that holds keeps the set accepted, so a large set costs few verdicts.
    start, step = 0, 1
    while start < len(order):
        take = min(step, len(order) - start)
        fewer = fixed.difference(order[start : start + take])
        if verdict(_apply(records, fewer), policy, today).accept:
            fixed, start, step = fewer, start + take, step * 2
        elif take == 1:
            start += 1
        else:
            step = take // 2
    return fixed


def _drop_unsure(
    records: Sequence[Record], policy: Policy, today: str, minimum: int, fixed: set[int]
) -> set[int] | None:
    """Stop fixing unsure `warn`, `unknown` and `error` records one at a time until the set accepts.

    A record that says little, turned into a `pass`, can pull certainty under the minimum. Warns go first, then
    unknowns, then errors (the kind most likely to need its fix goes last); of one kind the lowest confidence first,
    then the later record. None when the set never accepts.
    """
    rank = {Outcome.WARN: 0, Outcome.UNKNOWN: 1}
    # An active fail already counts its confidence; a suppressed one is not counted until it is fixed.
    unsure = [
        i
        for i in fixed
        if (records[i].outcome != Outcome.FAIL or policy.score.suppresses(records[i], today))
        and records[i].confidence < minimum
    ]
    for index in sorted(unsure, key=lambda i: (rank.get(records[i].outcome, 2), records[i].confidence, -i)):
        fixed = fixed - {index}
        if verdict(_apply(records, fixed), policy, today).accept:
            return fixed
    return None


def minimal_fix(records: Sequence[Record], policy: Policy, today: str) -> list[int] | None:
    """Give the positions of the records to turn into a `pass` so that `policy` accepts.

    Empty when it already does, none when no tried set of fixes gets there. No record of the answer can be left out; it
    is also the smallest such set when health is the only rule that fails, in general that is not promised. When fixing
    everything still rejects under `min_certainty`, unsure records are first taken out of the start.
    """
    if verdict(records, policy, today).accept:
        return []
    minimum = policy.accept.min_certainty
    fixed = {index for index, record in enumerate(records) if record.outcome in _FIXABLE}
    if not verdict(_apply(records, fixed), policy, today).accept:
        if minimum is None:
            return None
        dropped = _drop_unsure(records, policy, today, minimum, fixed)
        if dropped is None:
            return None
        fixed = dropped
    # Without `min_certainty` one pass is enough; with it, giving one record back can free another.
    while True:
        kept = _give_back(records, policy, today, fixed)
        if minimum is None or kept == fixed:
            return sorted(kept)
        fixed = kept


def report(records: Sequence[Record], policy: Policy, today: str) -> dict[str, object]:
    """Give the verdict as `verdict-report/1`: the data `ommascore verdict --json` prints, keys in its order."""
    judged = verdict(records, policy, today)
    health, cap = judged.health, judged.health.cap
    areas = by_area(records, policy.areas, policy.score, today)
    weakest = weakest_area(areas)
    return {
        "schema": REPORT_SCHEMA_ID,
        "verdict": "accept" if judged.accept else "reject",
        "subject": records[0].subject if records else None,
        "today": today,
        "policy": _policy_ref(policy),
        "health": health.value,
        "health_uncapped": health.uncapped,
        "coverage": health.coverage,
        "partial": health.partial,
        "certainty": health.certainty,
        "cap": None if cap is None else {"rule": cap.rule, "fails": cap.fails, "health_max": cap.health_max},
        "suppressed_count": health.suppressed_count,
        "suppressed_weight_share": health.suppressed_weight_share,
        "required_listed": judged.required_listed,
        **({"replaced_weights": replaced} if (replaced := policy.score.replaced_weights(records)) else {}),
        "rules": [{"rule": r.rule, "ok": r.ok, "detail": r.detail} for r in judged.rules],
        "failed": [
            {
                "rule": rule.rule,
                "detail": rule.detail,
                "records": [r.to_dict() for r in _records_behind(rule.rule, records, policy, today)],
            }
            for rule in judged.failed
        ],
        **({"areas": [a.to_dict() for a in areas]} if areas else {}),
        **({} if weakest is None else {"weakest_area": weakest.area}),
    }


# Comparing two runs

type _Key = tuple[str, tuple[PartKind, str] | None]


class NoRecordsError(OmmaScoreError):
    """The new run of a diff is empty: nothing says that anything was checked."""


def _key(record: Record) -> _Key:
    """Give what makes two findings of two runs the same one."""
    return record.check, None if record.part is None else (record.part.kind, record.part.id)


def _one_finding(was: Record, now: Record) -> bool:
    """Say whether two records can be one finding: one check and part, and no two different `finding` ids."""
    return _key(was) == _key(now) and (was.finding is None or now.finding is None or was.finding == now.finding)


def _same_id(was: Record, now: Record) -> bool:
    return was.finding is not None and now.finding is not None


def _pair(old: Sequence[Record], new: Sequence[Record]) -> list[int | None]:
    """Give each new finding the index of its old partner: same id first, then evidence, then outcome, then any."""
    taken: set[int] = set()
    partner: list[int | None] = [None] * len(new)
    passes: tuple[Callable[[Record, Record], bool], ...] = (
        lambda o, n: _same_id(o, n) and o.outcome == n.outcome,
        _same_id,
        lambda o, n: o.outcome == n.outcome and o.evidence == n.evidence,
        lambda o, n: o.outcome == n.outcome,
        lambda _o, _n: True,
    )
    for same in passes:
        for slot, record in enumerate(new):
            if partner[slot] is not None:
                continue
            for index, was in enumerate(old):
                if index not in taken and _one_finding(was, record) and same(was, record):
                    taken.add(index)
                    partner[slot] = index
                    break
    return partner


def _not_run_again(finding: Record, new: Sequence[Record]) -> bool:
    """Say whether the check behind `finding` did not really run in `new`."""
    check, part = _key(finding)
    failed_to_run = any(
        r.outcome in _UNCHECKED and r.check == check and (r.part is None or _key(r)[1] == part) for r in new
    )
    checker = _checker_of(finding)
    ran = any(
        r.outcome not in _UNCHECKED and (r.check == check or (checker is not None and _checker_of(r) == checker))
        for r in new
    )
    return failed_to_run or not ran


def _newly_unchecked(old: Sequence[Record], new: Sequence[Record], params: ScoreParams, today: str) -> list[Record]:
    """Give the new `unknown` and `error` records beyond those the old run had for the same identity and outcome."""
    left = [(_key(r), r.outcome) for r in old if not params.suppresses(r, today)]
    fresh: list[Record] = []
    for record in new:
        if record.outcome not in _UNCHECKED or params.suppresses(record, today):
            continue
        same = (_key(record), record.outcome)
        if same in left:
            left.remove(same)
        else:
            fresh.append(record)
    return fresh


def _same_thing(was: Record, now: Record) -> bool:
    """Say whether `now` speaks about the check and part of `was`."""
    return now.check == was.check and (was.part is None or now.part is None or _key(now) == _key(was))


def _passes_now(finding: Record, old: Sequence[Record], new: Sequence[Record]) -> bool:
    """Say whether something states that the check behind `finding` passes now.

    A pass of that check, or, for a checker that reports only findings (no pass in the old run but `<name>.run`), the
    pass of its run.
    """
    if any(r.outcome in _GOOD and _same_thing(finding, r) for r in new):
        return True
    checker = _checker_of(finding)
    if checker is None or any(
        r.outcome in _GOOD and _checker_of(r) == checker and not r.check.endswith(_RUN) for r in old
    ):
        return False
    return any(r.outcome in _GOOD and _checker_of(r) == checker and r.check.endswith(_RUN) for r in new)


def _vanished_unchecked(old: Sequence[Record], new: Sequence[Record], params: ScoreParams, today: str) -> list[Record]:
    """Give the old `unknown` and `error` records whose check has no record in `new` about their part."""
    return [
        was
        for was in old
        if was.outcome in _UNCHECKED and not params.suppresses(was, today) and not any(_same_thing(was, r) for r in new)
    ]


def _missing_checks(
    old: Sequence[Record], new: Sequence[Record], reported: Sequence[Record], params: ScoreParams, today: str
) -> list[Record]:
    """Give the passes of `old` whose check has no record in `new` about their part."""
    seen = {_key(r) for r in reported}
    missing: list[Record] = []
    for was in old:
        if was.outcome not in _GOOD or params.suppresses(was, today) or _key(was) in seen:
            continue
        if not any(_same_thing(was, r) for r in new):
            seen.add(_key(was))
            missing.append(was)
    return missing


def _turned_off(was: Record, new: Sequence[Record]) -> bool:
    """Say whether `new` speaks about `was` and only with `n-a` or `info`: the check was switched off."""
    now = [r for r in new if _same_thing(was, r)]
    return bool(now) and all(r.outcome in _SILENT for r in now)


def _reports_passes(finding: Record, old: Sequence[Record]) -> bool:
    """Say whether the checker of `finding` stated passes of single checks in `old`."""
    checker = _checker_of(finding)
    return any(r.outcome in _GOOD and _checker_of(r) == checker and not r.check.endswith(_RUN) for r in old)


def _no_longer_checked(old: Sequence[Record], new: Sequence[Record], params: ScoreParams, today: str) -> list[Record]:
    """Give the new `n-a` and `info` records that replaced a result and have no suppression that holds."""
    found: dict[int, Record] = {}
    for was in old:
        if was.outcome in _SILENT or params.suppresses(was, today):
            continue
        if _turned_off(was, new):
            now = [(index, r) for index, r in enumerate(new) if _same_thing(was, r)]
            found.update((index, r) for index, r in now if not params.suppresses(r, today))
    return [record for _, record in sorted(found.items())]


def diff(old: Sequence[Record], new: Sequence[Record], policy: Policy, today: str) -> dict[str, object]:
    """Compare two runs of one subject, as `diff-report/1`: the data `ommascore diff --json` prints."""
    if not new:
        msg = "the new run has no records: nothing was checked"
        raise NoRecordsError(msg)
    params = policy.score
    health_old = aggregate(old, params, today)
    health_new = aggregate(new, params, today)
    firsts = [*old[:1], *new[:1]]
    _check_input(firsts, today)

    # An old finding under an active suppression was not counted then, so it cannot excuse a new one.
    old_bad = [r for r in old if r.outcome in _BAD and not params.suppresses(r, today)]
    # Unsuppressed records choose their partner first: a suppressed twin must not take it from them.
    new_bad = sorted((r for r in new if r.outcome in _BAD), key=lambda r: params.suppresses(r, today))
    partner = _pair(old_bad, new_bad)

    failures: list[Record] = []
    warnings: list[Record] = []
    for record, index in zip(new_bad, partner, strict=True):
        if params.suppresses(record, today):
            continue
        was = None if index is None else old_bad[index].outcome
        if record.outcome == Outcome.FAIL and was in {None, Outcome.WARN}:
            failures.append(record)
        elif record.outcome == Outcome.WARN and was is None:
            warnings.append(record)
    taken = {index for index in partner if index is not None}
    gone = [r for index, r in enumerate(old_bad) if index not in taken]
    unverified = [r for r in gone if _not_run_again(r, new)]
    # A finding whose check now says `n-a` or `info` is neither fixed nor gone: `no_longer_checked` judges it.
    ran_again = [r for r in gone if not _not_run_again(r, new) and not _turned_off(r, new)]
    fixed = [r for r in ran_again if _passes_now(r, old, new)]
    vanished = [r for r in ran_again if not _passes_now(r, old, new)]
    removed_failure = any(r.outcome == Outcome.FAIL and _reports_passes(r, old) for r in vanished)
    vanished += _vanished_unchecked(old, new, params, today)
    unchecked = _newly_unchecked(old, new, params, today)
    missing = _missing_checks(old, new, unverified, params, today)
    silenced = _no_longer_checked(old, new, params, today)
    reject = failures or unverified or unchecked or missing or silenced or removed_failure

    report: dict[str, object] = {
        "schema": DIFF_SCHEMA_ID,
        "verdict": "reject" if reject else "accept",
        "subject": firsts[0].subject if firsts else None,
        "today": today,
        "policy": _policy_ref(policy),
        "health": {"old": health_old.value, "new": health_new.value},
        "coverage": {"old": health_old.coverage, "new": health_new.coverage},
        "new_failures": [r.to_dict() for r in failures],
        "new_warnings": [r.to_dict() for r in warnings],
        "fixed": [r.to_dict() for r in fixed],
        "gone": [r.to_dict() for r in vanished],
        "unverified": [r.to_dict() for r in unverified],
        "unchecked": [r.to_dict() for r in unchecked],
        "missing_checks": [r.to_dict() for r in missing],
        "no_longer_checked": [r.to_dict() for r in silenced],
    }
    # The two newer lists are written only when they hold something.
    return {key: value for key, value in report.items() if value != [] or key not in {"gone", "no_longer_checked"}}
