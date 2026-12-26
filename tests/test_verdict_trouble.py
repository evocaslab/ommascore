"""scripts/research/verdict_trouble.py: the registered rules, on made-up data only; nothing reaches GitHub."""

import math
import re
from collections.abc import Mapping
from datetime import UTC, date, datetime, timedelta
from pathlib import Path

import ommascore
import pytest
import typer
import verdict_trouble
from verdictlib import analysis, checks, collect, jsonio, protocol, snapshot, stats
from verdictlib.checks import Run, Status
from verdictlib.github import GithubError, RateLimitedError

MERGED = datetime(2026, 7, 1, 12, tzinfo=UTC)


def _pr(
    number: int, *, merged: datetime = MERGED, title: str = "add a thing", bot: bool = False
) -> protocol.PullRequest:
    return protocol.PullRequest(
        repo="made/up",
        number=number,
        merged_at=merged,
        title=title,
        bot=bot,
        additions=3,
        deletions=1,
        base="main",
        head=f"{number:040x}",
        merge_oid=None,
    )


def _run(name: str, conclusion: str | None, *, start: int = -60, end: int | None = -30, workflow: str = "CI") -> Run:
    completed = None if end is None else MERGED + timedelta(minutes=end)
    return Run("github-actions", workflow, name, conclusion, MERGED + timedelta(minutes=start), completed)


# Labels and sample


def test_revert_links_by_rule() -> None:
    links = protocol.revert_links("made/up", 'Revert "Fix x (#12)"', "Reverts made/up#13\nReverts #14", is_pr=True)
    assert [(link.rule, link.number) for link in links] == [("R1", 13), ("R1", 14), ("R3", 12)]
    commit = protocol.revert_links("made/up", "Revert x", "This reverts commit ABCDEF1234.", is_pr=False)
    assert commit == [protocol.Link("R2", sha="abcdef1234")]


def test_revert_links_ignore_other_repos_commit_titles_and_reverts_of_reverts() -> None:
    assert protocol.revert_links("made/up", "undo", "Reverts other/repo#13", is_pr=True) == []
    assert protocol.revert_links("made/up", "Revert (#4)", "Reverts #3", is_pr=False) == []
    assert protocol.revert_links("made/up", 'Revert "Revert x (#4)"', "Reverts #3", is_pr=True) == []


@pytest.mark.parametrize(
    ("title", "bot", "kept"),
    [
        ("add a thing", False, True),
        ("revertible buttons", False, True),
        ('Revert "add a thing"', False, False),
        ("[ci] reapply the fix", False, False),
        ("Reland the fix", False, False),
        ("re-land the fix", False, False),
        ("add a thing", True, False),
    ],
)
def test_excluded_prs(title: str, *, bot: bool, kept: bool) -> None:
    assert protocol.eligible(_pr(1, title=title, bot=bot), "main") is kept


def test_eligible_needs_the_default_branch_and_the_window() -> None:
    assert not protocol.eligible(_pr(1), "dev")
    assert not protocol.eligible(_pr(1, merged=datetime(2026, 11, 16, tzinfo=UTC)), "main")


def test_mention_targets() -> None:
    assert protocol.mention_targets("fix a regression from #7", "Broken since #8. Caused. By #9") == {7, 8}


def test_cases_are_the_twenty_lowest_hashes_whatever_the_order() -> None:
    prs = [_pr(n) for n in range(1, 31)]
    chosen = protocol.select_cases(prs)
    assert chosen == protocol.select_cases(reversed(prs))
    assert [p.number for p in chosen] == sorted(range(1, 31), key=lambda n: protocol.pr_hash("made/up", n))[:20]


def test_controls_are_deterministic_used_once_and_never_reverted() -> None:
    cases = [_pr(1), _pr(2)]

    def day_prs(_repo: str, day: date) -> list[protocol.PullRequest]:
        base = day.toordinal() * 10
        return [_pr(base + i, merged=datetime.combine(day, MERGED.timetz())) for i in range(3)]

    reverted = {day_prs("made/up", date(2026, 7, 1))[0].key}
    sets = protocol.pick_controls(cases, day_prs, {"made/up": "main"}, reverted)
    assert sets == protocol.pick_controls(list(reversed(cases)), day_prs, {"made/up": "main"}, reverted)
    controls = [p.key for group in sets.values() for p in group]
    assert len(controls) == len(set(controls)) == 10
    assert not reverted & set(controls)
    for group in sets.values():
        assert len({p.merged_at.date() for p in group}) == 5
        assert all(abs((p.merged_at.date() - MERGED.date()).days) <= 14 for p in group)


def test_a_set_with_one_control_is_dropped() -> None:
    def day_prs(_repo: str, day: date) -> list[protocol.PullRequest]:
        return [_pr(99, merged=MERGED)] if day == MERGED.date() else []

    assert protocol.pick_controls([_pr(1)], day_prs, {"made/up": "main"}, set()) == {}


# Checks


@pytest.mark.parametrize(
    ("conclusion", "outcome", "code"),
    [
        ("SUCCESS", "pass", 0),
        ("FAILURE", "fail", 1),
        ("TIMED_OUT", "error", 1),
        ("STARTUP_FAILURE", "error", 1),
        ("CANCELLED", "error", 0),
        ("STALE", "error", 0),
        ("ACTION_REQUIRED", "error", 0),
        ("NEUTRAL", "info", 0),
        ("SKIPPED", "n-a", 0),
    ],
)
def test_conclusion_to_outcome_and_exit_code(conclusion: str, outcome: str, code: int) -> None:
    [state] = checks.states_at_merge([_run("test", conclusion)], [], MERGED)
    assert (state.outcome, state.exit_code) == (outcome, code)


def test_state_as_it_stood_at_merge() -> None:
    runs = [
        _run("late finish", "FAILURE", end=5),
        _run("after", "FAILURE", start=5, end=6),
        _run("retried", "FAILURE", start=-60),
        _run("retried", "SUCCESS", start=-20, end=-10),
    ]
    states = {s.check: s.outcome for s in checks.states_at_merge(runs, [], MERGED)}
    assert states == {"late finish": "unknown", "retried": "pass"}
    assert checks.exit_code(checks.states_at_merge(runs, [], MERGED)) == 0
    assert checks.any_red_attempt(runs, [], MERGED) == 1


def test_statuses_before_the_merge_only() -> None:
    statuses = [
        Status("ci/x", "PENDING", MERGED - timedelta(hours=1)),
        Status("ci/x", "SUCCESS", MERGED + timedelta(hours=1)),
        Status("ci/y", "ERROR", MERGED - timedelta(hours=1)),
    ]
    states = checks.states_at_merge([], statuses, MERGED)
    assert [(s.checker, s.outcome, s.exit_code) for s in states] == [
        ("status:ci/x", "unknown", 0),
        ("status:ci/y", "error", 1),
    ]


def test_cancelled_is_red_in_the_second_baseline_only() -> None:
    states = checks.states_at_merge([_run("test", "CANCELLED")], [], MERGED)
    assert checks.exit_code(states) == 0
    assert checks.exit_code(states, cancelled_is_red=True) == 1


@pytest.mark.parametrize(
    ("workflow", "check", "weight"),
    [
        ("CodeQL", "Analyze", 80),
        ("Security", "lint docs", 80),
        ("Docs", "build", 20),
        ("", "codecov/patch", 20),
        ("CI", "clippy", 40),
        ("CI", "gate", 70),
        ("", "unit tests", 70),
        ("", "gate", 60),
        ("Release", "dockerfile", 60),
    ],
)
def test_weight_first_match(workflow: str, check: str, weight: int) -> None:
    assert checks.weight_for(workflow, check) == weight


def test_no_check_at_all_is_a_reject() -> None:
    assert ommascore.verdict([], ommascore.Policy.builtin(), "2026-07-01").exit_code == 1


# Statistics


def test_auc_counts_lower_health_and_half_a_tie() -> None:
    assert stats.pair_auc([10, 50], [50, 90]) == pytest.approx(3.5 / 4)
    parts = stats.repo_auc({"a": ([10], [20]), "b": ([30, 30], [20]), "c": ([1], [])})
    assert set(parts) == {"a", "b"}
    assert stats.pooled_auc([(1, p) for p in parts.values()]) == pytest.approx((1 / 3) / (1 / 3 + 1 / 2))


def test_matched_pairs_give_the_ratio_of_discordant_pairs() -> None:
    def pair(case: float, control: float) -> stats.Stratum:
        made = stats.stratum([(case,), (control,)], [1, 0])
        assert made is not None
        return made

    strata = [(3, pair(1, 0)), (1, pair(0, 1)), (5, pair(1, 1))]
    beta = stats.fit(strata, 1)
    assert beta is not None
    assert math.exp(beta[0]) == pytest.approx(3.0)


def test_no_fit_without_variation() -> None:
    made = stats.stratum([(0.0,), (0.0,)], [1, 0])
    assert made is not None
    assert stats.fit([(1, made)], 1) is None
    assert stats.stratum([(0.0,), (1.0,)], [1, 1]) is None


def test_bootstrap_repeats() -> None:
    def total(times: Mapping[str, int]) -> float:
        return float(sum(times.get(name, 0) * value for name, value in (("a", 1), ("b", 2), ("c", 4))))

    assert stats.bootstrap(["a", "b", "c"], total, 50) == stats.bootstrap(["c", "b", "a"], total, 50)
    assert stats.percentile([0.0, 10.0], 0.25) == 2.5


@pytest.mark.parametrize(
    ("limits", "estimate", "lower", "upper", "verdict"),
    [
        (stats.ODDS_RATIO, 2.0, 1.1, 3.0, "predicts something extra"),
        (stats.ODDS_RATIO, 1.4, 1.1, 1.45, "adds nothing useful"),
        (stats.ODDS_RATIO, 1.4, 1.1, 1.8, "inconclusive"),
        (stats.ODDS_RATIO, 2.0, 1.0, 3.0, "inconclusive"),
        (stats.ODDS_RATIO, 0.7, 0.5, 0.9, "points the wrong way"),
        (stats.AUC, 0.62, 0.55, 0.64, "predicts something extra"),
        (stats.AUC, 0.55, 0.51, 0.64, "adds nothing useful"),
        (stats.AUC, 0.55, 0.45, 0.70, "inconclusive"),
        (stats.AUC, 0.40, 0.30, 0.49, "points the wrong way"),
    ],
)
def test_decision_table(limits: stats.Limits, estimate: float, lower: float, upper: float, verdict: str) -> None:
    assert stats.decide(limits, estimate, lower, upper) == verdict


# The whole path, against a made-up GitHub


def _node(number: int, merged: datetime, title: str = "add a thing", body: str = "") -> dict[str, object]:
    return {
        "number": number,
        "mergedAt": merged.strftime("%Y-%m-%dT%H:%M:%SZ"),
        "title": title,
        "body": body,
        "url": f"https://example.invalid/{number}",
        "additions": number,
        "deletions": 1,
        "baseRefName": "main",
        "headRefOid": f"{number:040x}",
        "mergeCommit": {"oid": f"{number + 1:040x}"},
        "author": {"__typename": "User"},
    }


def _page(nodes: list[dict[str, object]]) -> dict[str, object]:
    return {"issueCount": len(nodes), "pageInfo": {"hasNextPage": False, "endCursor": None}, "nodes": nodes}


class FakeGithub:
    """One repo: PR 1 is reverted by PR 2, every day of the window has one other PR."""

    def graphql(self, query: str, variables: Mapping[str, str]) -> dict[str, object]:
        if "type: REPOSITORY" in query:
            repo = {
                "nameWithOwner": "made/up",
                "primaryLanguage": {"name": "Rust"},
                "defaultBranchRef": {"name": "main"},
            }
            own = {**repo, "nameWithOwner": "evocaslab/own"}
            return {"search": {"pageInfo": {"hasNextPage": False, "endCursor": None}, "nodes": [repo, own]}}
        if "r0: search" in query:
            return {"r0": {"issueCount": 300}}
        if "type: ISSUE" in query:
            return {"search": _page(self._search(variables["q"]))}
        if "checkSuites" in query:
            number = int(variables["oid"], 16)
            suite = {
                "app": {"slug": "github-actions"},
                "workflowRun": {"workflow": {"name": "CI"}},
                "checkRuns": {
                    "pageInfo": {"hasNextPage": False},
                    "nodes": [
                        {
                            "name": "test",
                            "conclusion": "FAILURE" if number == 1 else "SUCCESS",
                            "startedAt": "2026-05-01T00:00:00Z",
                            "completedAt": "2026-05-01T00:01:00Z",
                        }
                    ],
                },
            }
            suites = {"pageInfo": {"hasNextPage": False}, "nodes": [suite]}
            return {"repository": {"object": {"status": None, "checkSuites": suites}}}
        parts = re.finditer(r"(a\d+): pullRequest\(number: (\d+)\)", query)
        return {"repository": {m.expand(r"\1"): _node(int(m.expand(r"\2")), MERGED) for m in parts}}

    def _search(self, query: str) -> list[dict[str, object]]:
        if "revert in:title" in query:
            return [_node(2, MERGED + timedelta(days=2), 'Revert "add a thing"', "Reverts made/up#1")]
        if "in:title,body" in query:
            return []
        found = re.search(r"merged:(\S+?)\.\.", query)
        assert found is not None
        day = protocol.parse_time(found[1])
        return [_node(day.date().toordinal(), day + timedelta(hours=1))]

    def rest(self, path: str, params: Mapping[str, str]) -> object:
        assert path == "search/commits"
        assert params["page"] == "1"
        return {"total_count": 0, "items": []}


def test_select_fetch_audit_analyse(tmp_path: Path) -> None:
    out, cache, log = tmp_path / "snapshot", tmp_path / "cache", list[str]()
    github = FakeGithub()
    collect.select(github, out, cache, log.append)
    assert [r.name for r in collect.load_repos(out).values()] == ["made/up"]
    collect.fetch(github, out, cache, log.append)
    entries = snapshot.read(out)
    assert [e.number for e in entries if e.case] == [1]
    assert len(entries) == 6
    assert entries[0].rules == ("R1",)
    assert entries[0].revert_days == 2.0

    binding = checks.binding_of(ommascore)
    with pytest.raises(jsonio.DataError, match="finish audit first"):
        _ = analysis.analyse(binding, out, resamples=5)
    analysis.audit(binding, out, cache, log.append)
    with pytest.raises(jsonio.DataError, match="mark each"):
        analysis.audit(binding, out, cache, log.append)
    sheet = cache / analysis.WORKSHEET
    header, row, _ = sheet.read_text(encoding="utf-8").split("\n")
    _ = sheet.write_text(f"{header}\nproblem{row}\n", encoding="utf-8")
    analysis.audit(binding, out, cache, log.append)

    result = analysis.analyse(binding, out, resamples=5)
    assert result["predicts"] == "trouble"
    assert jsonio.obj(result["question_a_verdict"])["verdict"] == "inconclusive"
    assert jsonio.obj(result["question_b_health"])["red_cases"] == 1
    table = jsonio.obj(jsonio.obj(result["exit_code_by_verdict"])["cases"])
    assert table["exit 1, reject"] == 1
    with pytest.raises(jsonio.DataError, match="runs once"):
        _ = analysis.analyse(binding, out, resamples=5)


def test_a_changed_snapshot_is_refused(tmp_path: Path) -> None:
    collect.select(FakeGithub(), tmp_path, tmp_path / "cache", lambda _: None)
    collect.fetch(FakeGithub(), tmp_path, tmp_path / "cache", lambda _: None)
    _ = (tmp_path / "prs-000.jsonl.gz").write_bytes(b"other")
    with pytest.raises(jsonio.DataError, match="SHA-256"):
        _ = snapshot.read(tmp_path)


def test_names_move_to_a_table_above_the_limit(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    monkeypatch.setattr(snapshot, "TABLE_BYTES", 0)
    entry = snapshot.Entry(
        repo="made/up",
        number=1,
        group="made/up#1",
        case=True,
        merged_at=MERGED,
        additions=1,
        deletions=1,
        revert_days=1.5,
        rules=("R2",),
        mention=False,
        runs=(_run("test", "SUCCESS"), _run("queued", None, end=None)),
        statuses=(Status("ci/x", "SUCCESS", MERGED),),
    )
    snapshot.write(tmp_path, [entry], {})
    assert (tmp_path / snapshot.TABLE).exists()
    assert snapshot.read(tmp_path) == [entry]


@pytest.mark.parametrize(
    ("error", "code"),
    [(RateLimitedError("x"), 3), (GithubError("x"), 1), (jsonio.DataError("x"), 2)],
)
def test_exit_codes(error: Exception, code: int) -> None:
    def step() -> None:
        raise error

    with pytest.raises(typer.Exit) as stopped:
        verdict_trouble.run(step)
    assert stopped.value.exit_code == code
