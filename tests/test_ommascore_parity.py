"""The Python binding against the Rust command: the same input gives the same output, byte for byte.

The command is built once per session with cargo; every case then runs the binary.
"""

import json
import random
import shutil
import subprocess
from collections.abc import Callable
from pathlib import Path

import pytest
from ommascore import STRICT_TOML, OmmaScoreError, Policy, diff, parse_records, report, verdict

ROOT = Path(__file__).parent.parent
TODAY = "2026-12-06"
BUILTINS = ("strict@2", "strict@1", "standard@1")


_LOADS: Callable[..., object] = json.loads


def _executable(message: str) -> str | None:
    match _LOADS(message):
        case {"reason": "compiler-artifact", "target": {"name": "ommascore"}, "executable": str(path)}:
            return path
        case _:
            return None


@pytest.fixture(scope="session")
def binary() -> str:
    cargo = shutil.which("cargo")
    assert cargo is not None, "cargo is needed to compare the binding with the Rust command"
    build = subprocess.run(  # noqa: S603 - cargo from PATH with fixed arguments
        [cargo, "build", "-q", "--locked", "-p", "ommascore", "--message-format=json"],
        cwd=ROOT,
        check=True,
        capture_output=True,
        text=True,
    )
    paths = [path for line in build.stdout.splitlines() if (path := _executable(line))]
    assert paths, "cargo built no ommascore executable"
    return paths[0]


def _rust(binary: str, args: list[str], text: str) -> tuple[int, str]:
    run = subprocess.run(  # noqa: S603 - the binary this session built
        [binary, "verdict", *args], input=text.encode(), capture_output=True, check=False
    )
    return run.returncode, run.stdout.decode()


def _python(text: str, today: str, policy: str | Path, *, as_json: bool) -> tuple[int, str]:
    try:
        loaded = Policy.builtin(policy) if isinstance(policy, str) else Policy.parse(policy.read_bytes().decode())
        records = parse_records(text)
        judged = verdict(records, loaded, today)
        if not as_json:
            return judged.exit_code, f"{judged}\n"
        data = report(records, loaded, today)
    except OmmaScoreError:
        return 2, ""
    return judged.exit_code, json.dumps(data, ensure_ascii=False, separators=(",", ":")) + "\n"


def _compare(binary: str, text: str, today: str = TODAY, policy: str | Path = "strict@1") -> int:
    """Run both on one input, as JSON and as the plain line; give the exit code.

    With `[areas]` the command adds lines under the verdict line, which the binding leaves to the caller: JSON only.
    """
    args = ["--today", today, *(["--policy", policy] if isinstance(policy, str) else ["--policy-file", str(policy)])]
    codes: list[int] = []
    areas = isinstance(policy, Path) and "[areas." in policy.read_text(encoding="utf-8")
    for as_json in (True,) if areas else (True, False):
        ours = _python(text, today, policy, as_json=as_json)
        theirs = _rust(binary, [*args, *(["--json"] if as_json else [])], text)
        assert ours == theirs, f"{today} {policy}\n{text!r}"
        codes.append(ours[0])
    return codes[0]


# Generated record sets

SUBJECTS = ("repo", "репо: \U0001f600", 'a "quoted" \\ subject', "tab\there\x01\x7f\u2028", "\x1c", "r\u200b")
TEXTS = ("readme", "c ", "ключ", "x\ny", "\u00a0z", "</script>", "\b\f\r\x1f")
# Checker names around the trailing version rule, used by records and by a policy's required lists.
CHECKERS = (
    "tool",
    "tool 1.2.0",
    "tool vv2",
    "tool v",
    "tool x1",
    "tool\t1",
    " 1.0",
    "readme 3",
    "tool 1 2",
    "tool \u0661",
)
DATES = ("2026-09-06", "2026-09-07", "2026-11-01", "2026-12-01", "2026-12-05", TODAY, "2026-12-07", "2027-03-31")
TODAYS = (TODAY, TODAY, TODAY, "2026-12-31", "2027-03-06", "0000-02-29", "9999-12-31")
LEVELS = (0, 1, 39, 40, 49, 50, 69, 70, 89, 90, 99, 100)
OUTCOMES = ("pass", "good", "fail", "fail", "warn", "info", "n-a", "unknown", "error")
BROKEN: tuple[tuple[str, object], ...] = (
    ("weight", 101),
    ("weight", True),
    ("confidence", 1.5),
    ("confidence", None),
    ("outcome", "PASS"),
    ("subject", " "),
    ("colour", "red"),
    ("severity", 1),
    ("part", {"kind": "planet", "id": "x"}),
    ("suppression", {"where": "file:"}),
    ("suppression", {"until": "2026-02-30"}),
)


def _level(rng: random.Random) -> int:
    return rng.choice(LEVELS) if rng.random() < 0.7 else rng.randint(0, 100)


def _maybe(rng: random.Random, table: dict[str, object], key: str, values: tuple[str, ...]) -> None:
    """Leave `key` out, set it to null or to one of `values`."""
    draw = rng.random()
    if draw < 0.5:
        table[key] = rng.choice(values)
    elif draw < 0.6:
        table[key] = None


def _record(rng: random.Random, subject: str) -> dict[str, object]:
    record: dict[str, object] = {
        "subject": subject,
        "check": rng.choice(TEXTS),
        "outcome": rng.choice(OUTCOMES),
        "severity" if rng.random() < 0.1 else "weight": _level(rng),
        "confidence": _level(rng),
    }
    _maybe(rng, record, "checker", TEXTS + CHECKERS)
    _maybe(rng, record, "evidence", TEXTS)
    if rng.random() < 0.25:
        part: dict[str, object] = {"kind": rng.choice(("component", "package", "file")), "id": rng.choice(TEXTS)}
        _maybe(rng, part, "parent", TEXTS)
        record["part"] = part
    if rng.random() < 0.35:
        suppression: dict[str, object] = {}
        _maybe(rng, suppression, "who", TEXTS)
        _maybe(rng, suppression, "why", ("", " ", "reason", "reason", "reason"))
        _maybe(rng, suppression, "added", DATES)
        _maybe(rng, suppression, "until", DATES)
        _maybe(rng, suppression, "where", ("file:s.json", "inline:a.py:1", "baseline:b"))
        _maybe(rng, suppression, "state", ("active", "active", "expired", "unused", "no-reason"))
        record["suppression"] = suppression
    return record


def _input(rng: random.Random) -> str:
    subject = rng.choice(SUBJECTS)
    records = [_record(rng, subject) for _ in range(rng.choice((0, 1, 2, 3, 3, 4, 5, 8)))]
    if records and rng.random() < 0.05:
        records[-1]["subject"] = "another"
    if records and rng.random() < 0.08:
        key, value = rng.choice(BROKEN)
        rng.choice(records)[key] = value
    lines = [json.dumps(record, ensure_ascii=rng.random() < 0.3) for record in records]
    if rng.random() < 0.1:
        lines.insert(rng.randint(0, len(lines)), rng.choice(("", " \t", "\u3000")))
    return rng.choice(("\n", "\r\n")).join(lines) + rng.choice(("\n", ""))


def _policy_text(rng: random.Random) -> str:
    credit = rng.choice((0, 1, 0.0, 0.0005, 0.0025, 0.3333, 0.5, 0.50049, 0.5005, 0.9995, 1.0, 1.01))
    lines = [
        f'name = "{rng.choice(("own", "strict", "мій"))}"',
        f"version = {rng.choice((0, 1, 2, 4294967295))}",
        "[score]",
        f"warn_credit = {credit}",
        f"confidence_weighting = {rng.choice(('true', 'true', 'false'))}",
    ]
    if rng.random() < 0.8:
        cap = f"health_max = {_level(rng)}, min_severity = {_level(rng)}, min_confidence = {_level(rng)}"
        lines.append(f"critical_cap = {{ {cap} }}")
    if rng.random() < 0.4:
        levels = rng.sample(("critical", "high", "medium", "low", "info"), k=rng.randint(0, 3))
        days = ", ".join(f"{level} = {rng.choice((0, 1, 5, 14, 90))}" for level in levels)
        lines.append(f"suppression_days = {{ {days} }}")
    for table, names in (("checks", TEXTS), ("checkers", ("tool", "tool 1.2.0", "readme 3"))):
        if rng.random() < 0.2:
            # One key each: two names of one checker are refused, and that has its own test.
            lines.extend((f"[score.weights.{table}]", f"{json.dumps(rng.choice(names))} = {_level(rng)}"))
    for table, names in (("checks", TEXTS), ("checkers", ("tool", "tool 1.2.0", "readme 3"))):
        if rng.random() < 0.3:
            area = rng.choice(("security", "style", "тести"))
            lines.extend((f"[areas.{table}]", f"{json.dumps(rng.choice(names))} = {json.dumps(area)}"))
    lines.append("[accept]")
    if rng.random() < 0.8:
        lines.append(f"no_fail_at = {{ min_severity = {_level(rng)}, min_confidence = {_level(rng)} }}")
    lines.extend(
        (
            f"min_health = {_level(rng)}",
            f"min_coverage = {_level(rng)}",
            f'required_members = "{rng.choice(("all-ran", "any"))}"',
            f'suppressions = "{rng.choice(("unexpired", "ignore"))}"',
            f'unknown_health = "{rng.choice(("reject", "accept"))}"',
        )
    )
    for key, values in (("required_checkers", CHECKERS), ("required_checks", TEXTS)):
        if rng.random() < 0.4:
            # A JSON array of strings is also a TOML array.
            lines.append(f"{key} = {json.dumps(rng.choices(values, k=rng.choice((0, 1, 1, 2))))}")
    lines.extend(
        f"{key} = {_level(rng)}"
        for key in ("max_suppressed_share", "min_checker_health", "min_certainty")
        if rng.random() < 0.3
    )
    return "\n".join(lines) + "\n"


def test_generated_record_sets_with_the_built_in_policies(binary: str) -> None:
    rng = random.Random(20261213)  # noqa: S311 - seeded test data, not cryptography
    codes = [_compare(binary, _input(rng), rng.choice(TODAYS), rng.choice(BUILTINS)) for _ in range(300)]
    # The generator reaches every ending.
    assert {0, 1, 2} <= set(codes)


def test_generated_record_sets_with_generated_policy_files(binary: str, tmp_path: Path) -> None:
    rng = random.Random(1213)  # noqa: S311 - seeded test data, not cryptography
    policy = tmp_path / "policy.toml"
    codes: list[int] = []
    for _ in range(150):
        _ = policy.write_bytes(_policy_text(rng).encode())
        codes.append(_compare(binary, _input(rng), rng.choice(TODAYS), policy))
    assert {0, 1, 2} <= set(codes)


def test_generated_diffs(binary: str, tmp_path: Path) -> None:
    rng = random.Random(20261224)  # noqa: S311 - seeded test data, not cryptography
    old, new = tmp_path / "old.jsonl", tmp_path / "new.jsonl"
    codes: list[int] = []
    for _ in range(150):
        texts = _input(rng), _input(rng)
        for path, text in zip((old, new), texts, strict=True):
            _ = path.write_bytes(text.encode())
        today, policy = rng.choice(TODAYS), rng.choice(BUILTINS)
        args = ["diff", "--json", "--today", today, "--policy", policy, str(old), str(new)]
        run = subprocess.run([binary, *args], capture_output=True, check=False)  # noqa: S603 - built by this session
        try:
            data = diff(parse_records(texts[0]), parse_records(texts[1]), Policy.builtin(policy), today)
        except OmmaScoreError:
            expected = 2, ""
        else:
            code = 0 if data["verdict"] == "accept" else 1
            expected = code, json.dumps(data, ensure_ascii=False, separators=(",", ":")) + "\n"
        assert (run.returncode, run.stdout.decode()) == expected, f"{today} {policy}\n{texts!r}"
        codes.append(expected[0])
    assert {1, 2} <= set(codes)


PLAIN = '"subject":"r","check":"c","outcome":"pass","weight":50,"confidence":1'


@pytest.mark.parametrize(
    "text",
    [
        "",
        " \n\u00a0\n",
        "{" + PLAIN + "}",
        "\ufeff{" + PLAIN + "}",
        "{" + PLAIN + "}\n\x1c\n",
        "{" + PLAIN + "}\u2028",
        "{" + PLAIN + "} ",
        "{" + PLAIN + "}\r\r\n",
        "\t {" + PLAIN + "} \t",
        "{" + PLAIN + ',"evidence":"\\ud800"}',
        "{" + PLAIN + ',"evidence":"\\ud83d\\ude00\\u0000"}',
        "{" + PLAIN + ',"evidence":null,"checker":null,"part":null,"suppression":null}',
        "{" + PLAIN + ',"suppression":{}}',
        "{" + PLAIN + ',"evidence":1e400}',
        "{" + PLAIN + ',"evidence":"a\tb"}',
        "{" + PLAIN + ",}",
        "{" + PLAIN + ',"check":"c"}',
        "{" + PLAIN + ',"severity":50}',
        '{"subject":"r","check":"c","outcome":"pass","weight":-0,"confidence":1}',
        '{"subject":"r","check":"c","outcome":"pass","weight":50,"confidence":-0.0}',
        '{"subject":"r","check":"c","outcome":"pass","weight":050,"confidence":1}',
        '{"subject":"r","check":"c","outcome":"pass","weight":50,"confidence":' + "1" * 5000 + "}",
        '{"subject":"\\u001c","check":"c","outcome":"pass","weight":50,"confidence":1}',
        '{"subject":"\\u3000","check":"c","outcome":"pass","weight":50,"confidence":1}',
        # An enum written as an object: both refuse it.
        '{"subject":"r","check":"c","outcome":{"pass":null},"weight":50,"confidence":1}',
        "{" + PLAIN + ',"part":{"kind":{"file":null},"id":"a"}}',
        "{" + PLAIN + ',"suppression":{"state":{"active":null}}}',
    ],
)
def test_edge_inputs(binary: str, text: str) -> None:
    _ = _compare(binary, text)


@pytest.mark.parametrize(
    ("old", "new"),
    [
        ("version = 1", "version = -0"),
        ("version = 1", "version = 0x10"),
        ("warn_credit = 0.5", "warn_credit = -0.0"),
        ("warn_credit = 0.5", "warn_credit = 1"),
        ("warn_credit = 0.5", "warn_credit = nan"),
        ("min_health = 90", "min_health = 9_0"),
        ("min_health = 90", "min_health = 256"),
        ("[accept]", "[accept]\nextra = 1"),
        ("# strict@1", "\ufeff# strict@1"),
        ("version = 1\n", "version = 1\r\n"),
        ('"all-ran"', "{ all-ran = {} }"),
    ],
)
def test_edge_policy_files(binary: str, tmp_path: Path, old: str, new: str) -> None:
    policy = tmp_path / "policy.toml"
    _ = policy.write_bytes(STRICT_TOML.replace(old, new, 1).encode())
    _ = _compare(binary, "{" + PLAIN + "}", policy=policy)


@pytest.mark.parametrize(
    "line",
    [
        '["r","c",null,"pass",50,1]',
        "{" + PLAIN + ',"part":["file","a"]}',
        "{" + PLAIN + ',"suppression":[]}',
    ],
)
def test_known_differences_fail_closed(binary: str, line: str) -> None:
    """The Rust types also read these, the JSON Schema refuses them, and so does the binding."""
    assert _rust(binary, ["--today", TODAY], line)[0] != 2
    assert _python(line, TODAY, "strict@1", as_json=False)[0] == 2


def test_toml_1_1_is_a_known_difference(binary: str, tmp_path: Path) -> None:
    """The Rust crate reads TOML 1.1 (a multi-line inline table), `tomllib` reads TOML 1.0."""
    policy = tmp_path / "policy.toml"
    text = STRICT_TOML.replace("no_fail_at = { min_severity = 40,", "no_fail_at = {\n  min_severity = 40,")
    _ = policy.write_bytes(text.encode())
    args = ["--today", TODAY, "--policy-file", str(policy)]
    assert _rust(binary, args, "{" + PLAIN + "}")[0] == 0
    assert _python("{" + PLAIN + "}", TODAY, policy, as_json=False)[0] == 2
