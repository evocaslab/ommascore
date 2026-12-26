"""Conditional logistic regression, the within-repo AUC, the repo bootstrap and the decision table."""

import math
import random
from collections.abc import Callable, Mapping, Sequence
from dataclasses import dataclass
from itertools import combinations
from typing import Final

SEED: Final = 20_261_225
RESAMPLES: Final = 10_000
# Two main questions, so each gets a 97.5 % interval.
TAIL: Final = 0.0125
# Beyond this a coefficient means separation: the odds ratio is as good as infinite.
_BOUND: Final = 30.0
_TOLERANCE: Final = 1e-8
_SINGULAR: Final = 1e-10
_MAX_STEPS: Final = 60

type Row = tuple[float, ...]


@dataclass(frozen=True, slots=True)
class Stratum:
    """One matched set: the summed covariates of every way to choose its cases, and of the way that happened."""

    choices: tuple[Row, ...]
    observed: Row


def stratum(rows: Sequence[Row], outcomes: Sequence[int]) -> Stratum | None:
    """Make a stratum; none when its members all have one outcome, so it says nothing."""
    cases = sum(outcomes)
    if cases in (0, len(rows)):
        return None
    observed = _summed([row for row, outcome in zip(rows, outcomes, strict=True) if outcome])
    return Stratum(tuple(_summed(chosen) for chosen in combinations(rows, cases)), observed)


def _summed(rows: Sequence[Row]) -> Row:
    return tuple(math.fsum(column) for column in zip(*rows, strict=True))


@dataclass(frozen=True, slots=True)
class _Point:
    log_likelihood: float
    gradient: list[float]
    information: list[list[float]]


def _evaluate(strata: Sequence[tuple[int, Stratum]], beta: Sequence[float]) -> _Point:
    size = len(beta)
    total = 0.0
    gradient = [0.0] * size
    information = [[0.0] * size for _ in range(size)]
    for times, one in strata:
        scores = [sum(b * x for b, x in zip(beta, row, strict=True)) for row in one.choices]
        top = max(scores)
        weights = [math.exp(score - top) for score in scores]
        whole = sum(weights)
        mean = [0.0] * size
        second = [[0.0] * size for _ in range(size)]
        for weight, row in zip(weights, one.choices, strict=True):
            share = weight / whole
            for i in range(size):
                scaled = share * row[i]
                mean[i] += scaled
                for j in range(i, size):
                    second[i][j] += scaled * row[j]
        total += times * (sum(b * x for b, x in zip(beta, one.observed, strict=True)) - top - math.log(whole))
        for i in range(size):
            gradient[i] += times * (one.observed[i] - mean[i])
            for j in range(i, size):
                information[i][j] += times * (second[i][j] - mean[i] * mean[j])
    for i in range(size):
        for j in range(i):
            information[i][j] = information[j][i]
    return _Point(total, gradient, information)


def _solve(matrix: Sequence[Sequence[float]], vector: Sequence[float]) -> list[float] | None:
    """Gaussian elimination with partial pivoting; none when the matrix is singular."""
    size = len(vector)
    rows = [[*matrix[i], vector[i]] for i in range(size)]
    for column in range(size):
        pivot = max(range(column, size), key=lambda i: abs(rows[i][column]))
        if abs(rows[pivot][column]) < _SINGULAR:
            return None
        rows[column], rows[pivot] = rows[pivot], rows[column]
        for i in range(column + 1, size):
            factor = rows[i][column] / rows[column][column]
            rows[i] = [a - factor * b for a, b in zip(rows[i], rows[column], strict=True)]
    out = [0.0] * size
    for i in reversed(range(size)):
        out[i] = (rows[i][size] - sum(rows[i][j] * out[j] for j in range(i + 1, size))) / rows[i][i]
    return out


def fit(strata: Sequence[tuple[int, Stratum]], size: int, start: Sequence[float] | None = None) -> list[float] | None:
    """Maximise the conditional likelihood by Newton steps with halving; none when there is no fit.

    Each stratum comes with how many times it counts (the bootstrap draws a repo more than once).
    """
    beta = [0.0] * size if start is None else list(start)
    if not strata:
        return None
    point = _evaluate(strata, beta)
    for _ in range(_MAX_STEPS):
        step = _solve(point.information, point.gradient)
        if step is None:
            # Flat at the bound is separation; flat at the start is a covariate that never varies.
            return beta if any(abs(b) >= _BOUND / 2 for b in beta) else None
        scale = 1.0
        while True:
            trial = [max(-_BOUND, min(_BOUND, b + scale * s)) for b, s in zip(beta, step, strict=True)]
            after = _evaluate(strata, trial)
            if after.log_likelihood >= point.log_likelihood - 1e-12 or scale < _TOLERANCE:
                break
            scale /= 2
        moved = max(abs(a - b) for a, b in zip(trial, beta, strict=True))
        beta, point = trial, after
        if moved < _TOLERANCE:
            break
    return beta


def pair_auc(cases: Sequence[float], controls: Sequence[float]) -> float:
    """Give the share of (case, control) pairs in which the case has the lower health; a tie counts one half."""
    wins = sum(1.0 if case < control else 0.5 if case == control else 0.0 for case in cases for control in controls)
    return wins / (len(cases) * len(controls))


def repo_auc(groups: Mapping[str, tuple[Sequence[float], Sequence[float]]]) -> dict[str, tuple[float, float]]:
    """Give (AUC, weight) of every repo with at least one (case, control) pair."""
    out: dict[str, tuple[float, float]] = {}
    for repo, (cases, controls) in groups.items():
        n1, n0 = len(cases), len(controls)
        if n1 and n0:
            out[repo] = (pair_auc(cases, controls), n1 * n0 / (n1 + n0 + 1))
    return out


def pooled_auc(parts: Sequence[tuple[int, tuple[float, float]]]) -> float | None:
    total = sum(times * weight for times, (_, weight) in parts)
    if total == 0:
        return None
    return sum(times * weight * auc for times, (auc, weight) in parts) / total


def bootstrap(
    repos: Sequence[str], estimate: Callable[[Mapping[str, int]], float | None], resamples: int = RESAMPLES
) -> tuple[list[float], int]:
    """Resample whole repos; give the sorted estimates and how many resamples had none.

    `estimate` takes how many times each drawn repo counts.
    """
    random_source = random.Random(SEED)  # noqa: S311 - a registered seed, not a secret
    names = sorted(repos)
    values: list[float] = []
    failed = 0
    for _ in range(resamples):
        drawn: dict[str, int] = {}
        for name in random_source.choices(names, k=len(names)):
            drawn[name] = drawn.get(name, 0) + 1
        value = estimate(drawn)
        if value is None:
            failed += 1
        else:
            values.append(value)
    return sorted(values), failed


def percentile(ordered: Sequence[float], share: float) -> float:
    """Linear interpolation between the two nearest ranks of a sorted list."""
    position = share * (len(ordered) - 1)
    low = math.floor(position)
    high = min(low + 1, len(ordered) - 1)
    return ordered[low] + (ordered[high] - ordered[low]) * (position - low)


@dataclass(frozen=True, slots=True, kw_only=True)
class Limits:
    """The decision table of one question."""

    null: float
    predicts_at: float
    nothing_below: float


ODDS_RATIO: Final = Limits(null=1.0, predicts_at=1.5, nothing_below=1.5)
AUC: Final = Limits(null=0.5, predicts_at=0.60, nothing_below=0.65)


def decide(limits: Limits, estimate: float, lower: float, upper: float) -> str:
    """Read the table: "wrong way" first, then the rows in their order."""
    if upper < limits.null:
        return "points the wrong way"
    if lower > limits.null and estimate >= limits.predicts_at:
        return "predicts something extra"
    if upper < limits.nothing_below:
        return "adds nothing useful"
    return "inconclusive"
