"""The Python binding (bindings/python/ommascore.py) against the golden cases and its own edge cases."""

import json
from collections.abc import Callable
from pathlib import Path
from typing import TypeIs

import pytest
from ommascore import (
    STANDARD_TOML,
    STRICT_2_TOML,
    STRICT_TOML,
    MixedSubjectsError,
    OmmaScoreError,
    Outcome,
    Part,
    PartKind,
    Policy,
    PolicyError,
    Record,
    RecordError,
    ScoreParams,
    Suppression,
    SuppressionState,
    aggregate,
    is_calendar_date,
    minimal_fix,
    parse_record,
    parse_records,
    report,
    verdict,
)
from ommascore import diff as compare

ROOT = Path(__file__).parent.parent
GOLDEN = sorted((ROOT / "golden").glob("*.json"))
GOLDEN_REPORTS = sorted((ROOT / "golden" / "report").glob("*.json"))
GOLDEN_FIXES = sorted((ROOT / "golden" / "fix").glob("*.json"))
GOLDEN_DIFFS = sorted((ROOT / "golden" / "diff").glob("*.json"))
TODAY = "2026-12-06"
BASE = '"subject":"r","check":"c","outcome":"fail","weight":50,"confidence":100'


def _is_table(value: object) -> TypeIs[dict[str, object]]:
    return isinstance(value, dict)


def _is_list(value: object) -> TypeIs[list[object]]:
    return isinstance(value, list)


_LOADS: Callable[..., object] = json.loads


def _case(path: Path) -> dict[str, object]:
    value = _LOADS(path.read_text(encoding="utf-8"))
    assert _is_table(value)
    return value


def _text(case: dict[str, object], key: str) -> str:
    value = case[key]
    assert isinstance(value, str)
    return value


def _records(case: dict[str, object], key: str = "results") -> list[Record]:
    results = case[key]
    assert _is_list(results)
    return [parse_record(json.dumps(result)) for result in results]


def _policy(case: dict[str, object]) -> Policy:
    inline = "policy_text" in case
    return Policy.parse(_text(case, "policy_text")) if inline else Policy.builtin(_text(case, "policy"))


def test_the_golden_sets_are_all_there() -> None:
    assert len(GOLDEN) >= 15
    assert len(GOLDEN_REPORTS) >= 3
    assert len(GOLDEN_FIXES) >= 4
    assert len(GOLDEN_DIFFS) >= 5


@pytest.mark.parametrize("path", GOLDEN, ids=[path.stem for path in GOLDEN])
def test_golden_case(path: Path) -> None:
    case = _case(path)
    expect = case["expect"]
    assert _is_table(expect)
    assert ("policy" in case) != ("policy_text" in case)
    inline = "policy_text" in case
    policy = Policy.parse(_text(case, "policy_text")) if inline else Policy.builtin(_text(case, "policy"))
    today = _text(case, "today")
    if "refused" in expect:
        with pytest.raises(OmmaScoreError) as refusal:
            _ = verdict(_records(case), policy, today)
        assert _text(expect, "refused") in str(refusal.value)
        return
    records = _records(case)
    health = aggregate(records, policy.score, today)
    judged = verdict(records, policy, today)
    got: dict[str, object] = {
        "health": health.value,
        "uncapped": health.uncapped,
        "coverage": health.coverage,
        "capped": health.cap is not None,
        "accept": judged.accept,
        "failed_rules": [rule.rule for rule in judged.failed],
    }
    # A case states certainty only when it is what the case shows.
    if "certainty" in expect:
        got["certainty"] = health.certainty
    assert got == expect


@pytest.mark.parametrize("path", GOLDEN_REPORTS, ids=[path.stem for path in GOLDEN_REPORTS])
def test_golden_report(path: Path) -> None:
    case = _case(path)
    built = report(_records(case), _policy(case), _text(case, "today"))
    # As text, so that the order of the keys counts too.
    assert json.dumps(built) == json.dumps(case["report"])


@pytest.mark.parametrize("path", GOLDEN_DIFFS, ids=[path.stem for path in GOLDEN_DIFFS])
def test_golden_diff(path: Path) -> None:
    case = _case(path)
    old, new = (_records(case, run) for run in ("old", "new"))
    built = compare(old, new, Policy.builtin(_text(case, "policy")), _text(case, "today"))
    assert json.dumps(built) == json.dumps(case["report"])


@pytest.mark.parametrize(
    "areas",
    [
        '[areas.checks]\n" " = "x"',
        '[areas.checks]\n"a" = " "',
        '[areas.checkers]\n"t 1.0" = "x"\n"t 2.0" = "y"',
        "[areas.other]",
    ],
)
def test_an_unusable_areas_table_is_refused(areas: str) -> None:
    text = 'name = "p"\nversion = 1\nextends = "strict@2"\n'
    with pytest.raises(OmmaScoreError):
        _ = Policy.parse(f"{text}{areas}\n")


@pytest.mark.parametrize(
    ("table", "entries", "refusal"),
    [
        ("checkers", '"tool 1.0" = 10\n"tool 2.0" = 20', "two keys name one checker"),
        ("checkers", '"  " = 10', "a key is blank"),
        ("checks", '"" = 10', "a key is blank"),
        ("checks", '"a.b" = 101', "above 100"),
        ("checkers", '"tool" = -1', "not a whole number"),
        ("checkers", '"tool" = 1.5', "not a whole number"),
    ],
)
def test_an_unusable_weights_table_is_refused(table: str, entries: str, refusal: str) -> None:
    text = 'name = "p"\nversion = 1\nextends = "strict@2"\n'
    with pytest.raises(OmmaScoreError, match=refusal):
        _ = Policy.parse(f"{text}[score.weights.{table}]\n{entries}\n")


def test_a_diff_against_an_empty_new_run_is_refused() -> None:
    with pytest.raises(OmmaScoreError, match="nothing was checked"):
        _ = compare([], [], Policy.builtin("strict@1"), TODAY)


@pytest.mark.parametrize("path", GOLDEN_FIXES, ids=[path.stem for path in GOLDEN_FIXES])
def test_golden_fix(path: Path) -> None:
    case = _case(path)
    assert minimal_fix(_records(case), _policy(case), _text(case, "today")) == case["fix"]


@pytest.mark.parametrize(
    ("policy_id", "file", "text"),
    [
        ("strict@2", "strict-2", STRICT_2_TOML),
        ("strict@1", "strict", STRICT_TOML),
        ("standard@1", "standard", STANDARD_TOML),
    ],
)
def test_the_embedded_policy_is_the_file_byte_for_byte(policy_id: str, file: str, text: str) -> None:
    assert text.encode() == (ROOT / "crates" / "core" / "policies" / f"{file}.toml").read_bytes()
    loaded = Policy.builtin(policy_id)
    assert f"{loaded.name}@{loaded.version}" == policy_id
    assert loaded.is_looser_than_default() == (policy_id != "strict@2")


def test_an_unknown_policy_is_refused() -> None:
    with pytest.raises(PolicyError, match=r"built in: strict@2, strict@1, standard@1"):
        _ = Policy.builtin("strict@3")


@pytest.mark.parametrize(
    "line",
    [
        "",
        "null",
        "[]",
        '["r","c",null,"pass",50,1]',
        "\ufeff{" + BASE + "}",
        "{" + BASE + "} {}",
        "{" + BASE + ',"extra":1}',
        "{" + BASE + ',"weight":50}',
        "{" + BASE + ',"severity":50}',
        "{" + BASE + ',"evidence":"a","evidence":"a"}',
        "{" + BASE + ',"evidence":NaN}',
        "{" + BASE + ',"evidence":1}',
        "{" + BASE + ',"evidence":"\\ud800"}',
        "{" + BASE + ',"evidence":' + "[" * 100_000 + "]" * 100_000 + "}",
        "{" + BASE + ',"part":{"kind":"file"}}',
        "{" + BASE + ',"part":{"kind":{"file":null},"id":"a"}}',
        "{" + BASE + ',"part":["file","a"]}',
        "{" + BASE + ',"suppression":[]}',
        "{" + BASE + ',"suppression":{"state":"gone"}}',
        "{" + BASE + ',"suppression":{"until":"2026-02-29"}}',
        "{" + BASE + ',"suppression":{"where":"file:"}}',
        '{"subject":" \\u00a0","check":"c","outcome":"pass","weight":1,"confidence":1}',
        '{"subject":"r","check":"c","outcome":{"pass":null},"weight":1,"confidence":1}',
        '{"subject":"r","check":"c","outcome":"Pass","weight":1,"confidence":1}',
        '{"subject":"r","check":"c","outcome":"pass","weight":true,"confidence":1}',
        '{"subject":"r","check":"c","outcome":"pass","weight":1.0,"confidence":1}',
        '{"subject":"r","check":"c","outcome":"pass","weight":1e1,"confidence":1}',
        '{"subject":"r","check":"c","outcome":"pass","weight":-0,"confidence":1}',
        '{"subject":"r","check":"c","outcome":"pass","weight":-1,"confidence":1}',
        '{"subject":"r","check":"c","outcome":"pass","weight":101,"confidence":1}',
        '{"subject":"r","check":"c","outcome":"pass","weight":' + "9" * 5000 + ',"confidence":1}',
        '{"subject":"r","check":"c","outcome":"pass","weight":null,"confidence":1}',
        '{"subject":"r","check":"c","outcome":"pass","weight":1}',
    ],
)
def test_a_bad_record_is_refused(line: str) -> None:
    with pytest.raises(RecordError):
        _ = parse_record(line)


def test_the_old_severity_key_is_read_as_weight_and_never_written() -> None:
    record = parse_record('{"subject":"r","check":"c","outcome":"warn","severity":70,"confidence":1}')
    assert record.weight == 70
    assert record.severity == "high"
    assert record.to_json_line() == '{"subject":"r","check":"c","outcome":"warn","weight":70,"confidence":1}'


def test_a_record_is_written_without_absent_fields_and_read_back() -> None:
    record = Record(
        subject="репо",
        check="c",
        outcome=Outcome.FAIL,
        weight=90,
        confidence=80,
        part=Part(kind=PartKind.FILE, id="a.py"),
        suppression=Suppression(why="known", added="2026-12-01", state=SuppressionState.ACTIVE),
    )
    line = record.to_json_line()
    assert line == (
        '{"subject":"репо","check":"c","outcome":"fail","weight":90,"confidence":80,'
        '"part":{"kind":"file","id":"a.py"},'
        '"suppression":{"why":"known","added":"2026-12-01","state":"active"}}'
    )
    assert parse_record(line) == record


@pytest.mark.parametrize(
    "record",
    [
        Record(subject=" ", check="c", outcome=Outcome.PASS, weight=1, confidence=1),
        Record(subject="r", check="c", outcome=Outcome.PASS, weight=101, confidence=1),
        Record(subject="r", check="c", outcome=Outcome.PASS, weight=True, confidence=1),
        Record(subject="r", check="c", outcome=Outcome.PASS, weight=1, confidence=-1),
        Record(subject="r", check="\udcff", outcome=Outcome.PASS, weight=1, confidence=1),
        Record(
            subject="r", check="c", outcome=Outcome.PASS, weight=1, confidence=1, suppression=Suppression(added="soon")
        ),
    ],
)
def test_an_invalid_record_is_neither_written_nor_judged(record: Record) -> None:
    with pytest.raises(RecordError):
        _ = record.to_json_line()
    with pytest.raises(RecordError):
        _ = aggregate([record], Policy.builtin().score, TODAY)


def test_blank_lines_are_what_rust_calls_blank() -> None:
    line = "{" + BASE + "}"
    assert len(parse_records(f"\n \t\u00a0\u2028\u3000\r\n{line}\r\n\n")) == 1
    # U+001C is white space to `str.strip`, not to Rust.
    with pytest.raises(RecordError, match="line 2"):
        _ = parse_records(f"{line}\n\x1c\n")
    # Only a line feed ends a line.
    with pytest.raises(RecordError, match="line 1"):
        _ = parse_records(f"{line}\u2028{line}")


@pytest.mark.parametrize(
    ("text", "valid"),
    [
        ("0000-02-29", True),
        ("2000-02-29", True),
        ("1900-02-29", False),
        ("2026-12-31", True),
        ("2026-04-31", False),
        ("2026-13-01", False),
        ("2026-00-01", False),
        ("2026-12-00", False),
        ("2026-1-01", False),
        ("2026-12-01\n", False),
        ("\u0662026-12-01", False),
    ],
)
def test_calendar_dates(text: str, *, valid: bool) -> None:
    assert is_calendar_date(text) is valid


@pytest.mark.parametrize("today", ["", "today", "2026-02-30"])
def test_a_bad_today_is_refused(today: str) -> None:
    with pytest.raises(OmmaScoreError, match="today"):
        _ = verdict([], Policy.builtin(), today)


@pytest.mark.parametrize(
    ("suppression", "today", "state"),
    [
        (Suppression(), TODAY, SuppressionState.NO_REASON),
        (Suppression(why=" \u00a0", added=TODAY), TODAY, SuppressionState.NO_REASON),
        (Suppression(why="\x1c", added=TODAY), TODAY, SuppressionState.ACTIVE),
        (Suppression(why="w"), TODAY, SuppressionState.EXPIRED),
        (Suppression(why="w", added="2026-09-07"), TODAY, SuppressionState.ACTIVE),
        (Suppression(why="w", added="2026-09-06"), TODAY, SuppressionState.EXPIRED),
        (Suppression(why="w", added="2026-12-07"), TODAY, SuppressionState.EXPIRED),
        (Suppression(why="w", added=TODAY, until=TODAY), TODAY, SuppressionState.ACTIVE),
        (Suppression(why="w", added=TODAY, until="2026-12-05"), TODAY, SuppressionState.EXPIRED),
        (Suppression(why="w", added=TODAY), "soon", SuppressionState.EXPIRED),
        (Suppression(why="w", state=SuppressionState.UNUSED), TODAY, SuppressionState.UNUSED),
    ],
)
def test_suppression_state(suppression: Suppression, today: str, state: SuppressionState) -> None:
    assert suppression.state_on(today) == state


@pytest.mark.parametrize(
    ("credit", "permille"),
    [(0.0, 0), (0.0005, 1), (0.0025, 3), (0.5, 500), (0.9999, 1000), (1.0, 1000), (7.0, 1000), (float("nan"), 0)],
)
def test_warn_credit_rounds_half_up(credit: float, permille: int) -> None:
    assert ScoreParams(warn_credit=credit, confidence_weighting=True).warn_credit_permille() == permille


def test_a_suppressed_share_over_the_policy_maximum_rejects() -> None:
    suppressed = (
        '{"subject":"a","check":"s","outcome":"fail","weight":30,"confidence":100,'
        '"suppression":{"why":"w","added":"2026-12-01","until":"2026-12-31"}}'
    )
    records = [
        parse_record('{"subject":"a","check":"p","outcome":"pass","weight":100,"confidence":100}'),
        parse_record(suppressed),
    ]
    # 30 of 130 weight is suppressed: 23 % (half up).
    text = STRICT_TOML.replace('unknown_health = "reject"', 'unknown_health = "reject"\nmax_suppressed_share = 22')
    capped = Policy.parse(text)
    judged = verdict(records, capped, TODAY)
    assert (judged.health.suppressed_count, judged.health.suppressed_weight_share) == (1, 23)
    assert [rule.rule for rule in judged.failed] == ["max_suppressed_share"]
    assert not capped.is_looser_than(Policy.builtin("strict@1"))
    assert verdict(records, Policy.parse(text.replace("= 22", "= 23")), TODAY).accept
    plain = verdict(records, Policy.builtin("strict@1"), TODAY)
    assert plain.accept
    assert len(plain.rules) == 6  # the six rules of strict@1; the optional one is absent
    with pytest.raises(PolicyError, match="max_suppressed_share"):
        _ = Policy.parse(text.replace("= 22", "= 101"))


def test_mixed_subjects_are_refused_even_when_suppressed() -> None:
    records = [
        parse_record('{"subject":"a","check":"c","outcome":"pass","weight":1,"confidence":1}'),
        parse_record(
            '{"subject":"b","check":"c","outcome":"fail","weight":1,"confidence":1,'
            '"suppression":{"why":"w","added":"2026-12-01"}}'
        ),
    ]
    with pytest.raises(MixedSubjectsError, match="records of different subjects"):
        _ = aggregate(records, Policy.builtin().score, TODAY)


@pytest.mark.parametrize(
    ("old", "new"),
    [
        ("version = 1", "version = 1.0"),
        ("version = 1", "version = true"),
        ("version = 1", "version = -1"),
        ("version = 1", "version = 4294967296"),
        ("version = 1", "version = 1\nextra = 1"),
        ("version = 1", "version = 1\nversion = 1"),
        ('name = "strict"', "name = 1"),
        ("warn_credit = 0.5", "warn_credit = 1.5"),
        ("warn_credit = 0.5", "warn_credit = nan"),
        ("warn_credit = 0.5", "warn_credit = true"),
        ("confidence_weighting = true", "confidence_weighting = 1"),
        ("health_max = 49", "health_max = 101"),
        ("min_health = 90", "min_health = 101"),
        ("min_health = 90", "min_health = 90.0"),
        ("min_coverage = 80", ""),
        ('required_members = "all-ran"', 'required_members = "some"'),
        ('suppressions = "unexpired"', "suppressions = { unexpired = 1 }"),
        ("[accept]", '[accept]\nrequired_checks = "a"'),
        ("[accept]", "[accept]\nmin_checker_health = 101"),
        ("[accept]", "[score.suppression_days]\nhigh = 91\n\n[accept]"),
        ("[accept]", "[score.suppression_days]\nsevere = 1\n\n[accept]"),
        ("[accept]", "[accept]\nrequired_checkers = [1]"),
        ("no_fail_at = { min_severity = 40, min_confidence = 0 }", "no_fail_at = [40, 0]"),
        ("[accept]", "[accept"),
    ],
)
def test_a_bad_policy_file_is_refused(old: str, new: str) -> None:
    assert old in STRICT_TOML
    with pytest.raises(PolicyError, match="policy file is invalid"):
        _ = Policy.parse(STRICT_TOML.replace(old, new, 1))


def test_the_hash_covers_the_text_as_given() -> None:
    builtin = Policy.builtin("strict@1")
    assert builtin.hash == "fb43f2247082e8f7b38a05d21bf2bf088e1d51f07eddc8f2ec4559da13a0adf5"
    for text in ("\ufeff" + STRICT_TOML, STRICT_TOML.replace("\n", "\r\n"), STRICT_TOML + "# note\n"):
        policy = Policy.parse(text)
        assert policy.hash != builtin.hash
        assert policy.score == builtin.score
        assert policy.accept == builtin.accept


@pytest.mark.parametrize(
    "rule",
    [
        'required_checkers = ["clippy"]',
        'required_checks = ["sec"]',
    ],
)
def test_dropping_a_requirement_is_looser(rule: str) -> None:
    head = 'name = "p"\nversion = 1\nextends = "strict@2"\n[accept]\n'
    base = Policy.parse(f"{head}{rule}\n")
    assert Policy.builtin("strict@2").is_looser_than(base)


@pytest.mark.parametrize("identity", ['name = "p"\n', "version = 1\n"])
def test_extends_requires_its_own_name_and_version(identity: str) -> None:
    with pytest.raises(OmmaScoreError, match="needs its own name and version"):
        _ = Policy.parse(f'{identity}extends = "strict@2"\n')


def test_dropping_a_weight_is_looser() -> None:
    head = 'name = "p"\nversion = 1\nextends = "strict@2"\n[score.weights.checks]\n'
    assert Policy.builtin("strict@2").is_looser_than(Policy.parse(f'{head}"a" = 90\n'))
