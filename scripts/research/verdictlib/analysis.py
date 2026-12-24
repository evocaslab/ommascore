"""`audit` and `analyse`: exposure counts and the label audit without the join, then the registered analysis."""

import math
import random
from collections.abc import Callable, Mapping, Sequence
from dataclasses import dataclass, replace
from pathlib import Path
from typing import Final

from verdictlib import checks, jsonio, snapshot, stats
from verdictlib.collect import load_repos
from verdictlib.snapshot import Entry

EXPOSURES: Final = "exposures.json"
AUDIT: Final = "audit.json"
RESULT: Final = "result.json"
WORKSHEET: Final = "label-audit.tsv"
AUDIT_SIZE: Final = 50
TROUBLE_SHARE: Final = 0.70
MARKS: Final = ("problem", "other")
# Below these the question is inconclusive without a fit.
MIN_CASES: Final = 400
MIN_EXPOSED: Final = 60
MIN_EXPOSED_REPOS: Final = 20
MIN_RED_CASES: Final = 60
MIN_PAIR_REPOS: Final = 20
_EXCERPT: Final = 500
_EARLY_DAYS: Final = 7
_LARGEST: Final = 5


@dataclass(frozen=True, slots=True, kw_only=True)
class Judged:
    """One PR with what each gate said of it at merge."""

    repo: str
    group: str
    case: bool
    mention: bool
    revert_days: float | None
    log_size: float
    records: int
    exit_red: int
    exit_red_cancel: int
    exit_red_attempt: int
    reject: int
    health: int | None
    reject_uniform: int
    health_uniform: int | None
    reject_strict1: int
    reject_standard1: int


def judge(binding: checks.Binding, entries: Sequence[Entry]) -> list[Judged]:
    strict, strict1, standard = (binding.Policy.builtin(name) for name in ("strict@2", "strict@1", "standard@1"))
    out: list[Judged] = []
    for entry in entries:
        states = checks.states_at_merge(entry.runs, entry.statuses, entry.merged_at)
        today = entry.merged_at.date().isoformat()
        records = checks.records(binding, entry.key, states)
        uniform = checks.records(binding, entry.key, states, uniform=checks.UNIFORM_WEIGHT)
        main = binding.verdict(records, strict, today)
        flat = binding.verdict(uniform, strict, today)
        out.append(
            Judged(
                repo=entry.repo,
                group=entry.group,
                case=entry.case,
                mention=entry.mention,
                revert_days=entry.revert_days,
                log_size=math.log(1 + entry.additions + entry.deletions),
                records=len(records),
                exit_red=checks.exit_code(states),
                exit_red_cancel=checks.exit_code(states, cancelled_is_red=True),
                exit_red_attempt=checks.any_red_attempt(entry.runs, entry.statuses, entry.merged_at),
                reject=main.exit_code,
                health=main.health.value,
                reject_uniform=flat.exit_code,
                health_uniform=flat.health.value,
                reject_strict1=binding.verdict(records, strict1, today).exit_code,
                reject_standard1=binding.verdict(records, standard, today).exit_code,
            )
        )
    return out


# audit


def exposures(judged: Sequence[Judged]) -> dict[str, object]:
    """Count what the checks alone say; which PR is a case is not read, only how many sets there are."""
    exposed = [j for j in judged if not j.exit_red and j.reject]
    return {
        "prs": len(judged),
        "cases": len({j.group for j in judged}),
        "exit0_reject_prs": len(exposed),
        "exit0_reject_repos": len({j.repo for j in exposed}),
        "exit_red_prs": sum(j.exit_red for j in judged),
        "exit_red_repos": len({j.repo for j in judged if j.exit_red}),
        "prs_without_records": sum(j.records == 0 for j in judged),
    }


def _one_line(value: str) -> str:
    return " ".join(value.split())[:_EXCERPT]


def _worksheet(cache: Path, sample: Sequence[Entry]) -> str:
    lines = ["mark\tcase\turl\trevert_url\trevert_title\trevert_body"]
    for entry in sample:
        resolved = jsonio.obj(jsonio.read(cache / "reverts" / f"{entry.repo.replace('/', '__')}.json"))
        target = jsonio.obj(jsonio.obj(resolved["targets"])[str(entry.number)])
        first = min(
            (jsonio.obj(item) for item in jsonio.arr(target["reverts"])), key=lambda r: jsonio.number(r["days"])
        )
        url = f"https://github.com/{entry.repo}/pull/{entry.number}"
        cells = (
            "",
            entry.key,
            url,
            jsonio.text(first["url"]),
            _one_line(jsonio.text(first["title"])),
            _one_line(jsonio.text(first["body"])),
        )
        lines.append("\t".join(cells))
    return "\n".join(lines) + "\n"


def _marks(path: Path, expected: set[str]) -> list[str]:
    rows = [line.split("\t") for line in path.read_text(encoding="utf-8").split("\n")[1:] if line]
    marks = {row[1]: row[0].strip().lower() for row in rows if len(row) > 1}
    if set(marks) != expected or any(mark not in MARKS for mark in marks.values()):
        msg = f"{path}: mark each of its {len(expected)} cases 'problem' or 'other' in the first column"
        raise jsonio.DataError(msg)
    return list(marks.values())


def audit(binding: checks.Binding, out: Path, cache: Path, log: Callable[[str], None]) -> None:
    """Save the exposure counts, then write the label worksheet, or read it once it is marked."""
    entries = snapshot.read(out)
    counts = exposures(judge(binding, entries))
    jsonio.write(out / EXPOSURES, counts)
    log(f"exposures: {jsonio.dumps(counts)}")
    cases = sorted((e for e in entries if e.case), key=lambda e: e.key)
    random_source = random.Random(stats.SEED)  # noqa: S311 - a registered seed, not a secret
    sample = random_source.sample(cases, min(AUDIT_SIZE, len(cases)))
    path = cache / WORKSHEET
    if not path.exists():
        path.parent.mkdir(parents=True, exist_ok=True)
        _ = path.write_text(_worksheet(cache, sample), encoding="utf-8")
        log(f"label worksheet written to {path}: mark each case 'problem' or 'other', then run audit again")
        return
    marks = _marks(path, {e.key for e in sample})
    problems = marks.count("problem")
    result = {"read": len(marks), "problem": problems, "share": problems / len(marks) if marks else 0.0}
    jsonio.write(out / AUDIT, result)
    log(f"label audit: {jsonio.dumps(result)}")


# analyse


@dataclass(frozen=True, slots=True, kw_only=True)
class Variant:
    """Which columns and which PRs one reading of the data uses; the default is the registered main one."""

    exit_red: Callable[[Judged], int] = lambda j: j.exit_red
    reject: Callable[[Judged], int] = lambda j: j.reject
    health: Callable[[Judged], int | None] = lambda j: j.health
    outcome: Callable[[Judged], int] = lambda j: int(j.case)


def _strata(judged: Sequence[Judged], variant: Variant) -> dict[str, list[stats.Stratum]]:
    groups: dict[str, list[Judged]] = {}
    for one in judged:
        groups.setdefault(one.group, []).append(one)
    out: dict[str, list[stats.Stratum]] = {}
    for members in groups.values():
        made = stats.stratum(
            [(float(variant.exit_red(j)), float(variant.reject(j)), j.log_size) for j in members],
            [variant.outcome(j) for j in members],
        )
        if made is not None:
            out.setdefault(members[0].repo, []).append(made)
    return out


_COEFFICIENTS: Final = 3
_REJECT: Final = 1


def _fit_weighted(
    strata: Mapping[str, Sequence[stats.Stratum]], times: Mapping[str, int], start: Sequence[float] | None = None
) -> list[float] | None:
    chosen = [(count, one) for repo, count in times.items() for one in strata[repo]]
    return stats.fit(chosen, _COEFFICIENTS, start)


def odds_ratio(judged: Sequence[Judged], variant: Variant) -> float | None:
    strata = _strata(judged, variant)
    beta = _fit_weighted(strata, dict.fromkeys(strata, 1))
    return None if beta is None else math.exp(beta[_REJECT])


def _red_groups(judged: Sequence[Judged], variant: Variant) -> dict[str, tuple[list[float], list[float]]]:
    """Health of the exit-red PRs of each repo, cases and the others; unknown health has no rank and is left out."""
    out: dict[str, tuple[list[float], list[float]]] = {}
    for one in judged:
        health = variant.health(one)
        if variant.exit_red(one) and health is not None:
            out.setdefault(one.repo, ([], []))[0 if variant.outcome(one) else 1].append(float(health))
    return out


def auc(judged: Sequence[Judged], variant: Variant) -> float | None:
    parts = stats.repo_auc(_red_groups(judged, variant))
    return stats.pooled_auc([(1, part) for part in parts.values()])


def _interval(values: Sequence[float]) -> tuple[float, float]:
    return stats.percentile(values, stats.TAIL), stats.percentile(values, 1 - stats.TAIL)


def question_a(judged: Sequence[Judged], resamples: int = stats.RESAMPLES) -> dict[str, object]:
    main = Variant()
    exposed = [j for j in judged if not j.exit_red and j.reject]
    counts: dict[str, object] = {
        "cases": sum(j.case for j in judged),
        "exposed_prs": len(exposed),
        "exposed_repos": len({j.repo for j in exposed}),
    }
    short = (
        sum(j.case for j in judged) < MIN_CASES
        or len(exposed) < MIN_EXPOSED
        or len({j.repo for j in exposed}) < MIN_EXPOSED_REPOS
    )
    if short:
        return {**counts, "verdict": "inconclusive", "reason": "too few for a fit"}
    strata = _strata(judged, main)
    beta = _fit_weighted(strata, dict.fromkeys(strata, 1))
    if beta is None:
        return {**counts, "verdict": "inconclusive", "reason": "no fit"}

    def resampled(times: Mapping[str, int]) -> float | None:
        fitted = _fit_weighted(strata, times, beta)
        return None if fitted is None else math.exp(fitted[_REJECT])

    values, failed = stats.bootstrap(list(strata), resampled, resamples)
    estimate = math.exp(beta[_REJECT])
    if not values:
        return {**counts, "verdict": "inconclusive", "reason": "no resample could be fitted"}
    lower, upper = _interval(values)
    return {
        **counts,
        "odds_ratio": estimate,
        "lower": lower,
        "upper": upper,
        "resamples_without_fit": failed,
        "verdict": stats.decide(stats.ODDS_RATIO, estimate, lower, upper),
    }


def question_b(judged: Sequence[Judged], resamples: int = stats.RESAMPLES) -> dict[str, object]:
    main = Variant()
    groups = _red_groups(judged, main)
    parts = stats.repo_auc(groups)
    red_cases = sum(len(cases) for cases, _ in groups.values())
    counts: dict[str, object] = {
        "red_cases": red_cases,
        "red_controls": sum(len(controls) for _, controls in groups.values()),
        "repos_with_pair": len(parts),
        "red_prs_without_health": sum(j.exit_red and j.health is None for j in judged),
    }
    if red_cases < MIN_RED_CASES or len(parts) < MIN_PAIR_REPOS:
        return {**counts, "verdict": "inconclusive", "reason": "too few for an estimate"}
    estimate = stats.pooled_auc([(1, part) for part in parts.values()])

    def resampled(times: Mapping[str, int]) -> float | None:
        return stats.pooled_auc([(count, parts[repo]) for repo, count in times.items() if repo in parts])

    # Whole repos of the study are resampled, also those without a red pair.
    values, failed = stats.bootstrap(sorted({j.repo for j in judged}), resampled, resamples)
    if estimate is None or not values:
        return {**counts, "verdict": "inconclusive", "reason": "no estimate"}
    lower, upper = _interval(values)
    return {
        **counts,
        "auc": estimate,
        "lower": lower,
        "upper": upper,
        "resamples_without_fit": failed,
        "verdict": stats.decide(stats.AUC, estimate, lower, upper),
    }


def _with_controls(judged: Sequence[Judged]) -> list[Judged]:
    """Keep the sets that still have their case and at least one control."""
    cases = {j.group for j in judged if j.case}
    controls = {j.group for j in judged if not j.case}
    return [j for j in judged if j.group in cases and j.group in controls]


def secondary(judged: Sequence[Judged], merged: Mapping[str, int]) -> dict[str, object]:
    """Give the point estimates reported next to the main results; none of them decides anything."""
    main = Variant()
    early = {j.group for j in judged if j.case and j.revert_days is not None and j.revert_days <= _EARLY_DAYS}
    largest = set(sorted({j.repo for j in judged}, key=lambda repo: (-merged.get(repo, 0), repo))[:_LARGEST])
    variants: dict[str, tuple[Sequence[Judged], Variant]] = {
        "main": (judged, main),
        "uniform weight 60": (
            judged,
            replace(main, reject=lambda j: j.reject_uniform, health=lambda j: j.health_uniform),
        ),
        "strict@1": (judged, replace(main, reject=lambda j: j.reject_strict1)),
        "standard@1": (judged, replace(main, reject=lambda j: j.reject_standard1)),
        "cancelled is red": (judged, replace(main, exit_red=lambda j: j.exit_red_cancel)),
        "second label": (judged, replace(main, outcome=lambda j: int(j.case or j.mention))),
        "any red attempt": (judged, replace(main, exit_red=lambda j: j.exit_red_attempt)),
        "reverts within 7 days": ([j for j in judged if j.group in early], main),
        "without the five largest repos": ([j for j in judged if j.repo not in largest], main),
        "without PRs that had no checks": (_with_controls([j for j in judged if j.records]), main),
    }
    return {
        name: {"prs": len(rows), "odds_ratio": odds_ratio(rows, variant), "auc_inside_red": auc(rows, variant)}
        for name, (rows, variant) in variants.items()
    }


def cross_table(judged: Sequence[Judged]) -> dict[str, object]:
    """Count exit code x `strict@2` verdict, for cases and for controls."""
    return {
        role: {
            f"exit {code}, {word}": sum(j.case is case and j.exit_red == code and j.reject == reject for j in judged)
            for code in (0, 1)
            for reject, word in ((0, "accept"), (1, "reject"))
        }
        for role, case in (("cases", True), ("controls", False))
    }


def analyse(binding: checks.Binding, out: Path, resamples: int = stats.RESAMPLES) -> dict[str, object]:
    """Run the registered analysis once; it needs the counts and the label audit first."""
    if (out / RESULT).exists():
        msg = f"{out / RESULT} exists: the analysis runs once"
        raise jsonio.DataError(msg)
    for name in (EXPOSURES, AUDIT):
        if not (out / name).exists():
            msg = f"no {out / name}: finish audit first"
            raise jsonio.DataError(msg)
    share = jsonio.number(jsonio.obj(jsonio.read(out / AUDIT))["share"])
    judged = judge(binding, snapshot.read(out))
    merged = {name: repo.merged for name, repo in load_repos(out).items()}
    result: dict[str, object] = {
        "predicts": "trouble" if share >= TROUBLE_SHARE else "reverts, not trouble",
        "label_audit_share": share,
        "question_a_verdict": question_a(judged, resamples),
        "question_b_health": question_b(judged, resamples),
        "secondary": secondary(judged, merged),
        "exit_code_by_verdict": cross_table(judged),
        "fetch_counts": jsonio.obj(jsonio.read(out / snapshot.META))["counts"],
    }
    jsonio.write(out / RESULT, result)
    return result
