"""From check runs and commit statuses as they stood at merge to records, exit codes and verdicts."""

import importlib.util
import re
import subprocess
import sys
import tempfile
from collections.abc import Callable, Iterable, Sequence
from dataclasses import dataclass
from datetime import datetime
from pathlib import Path
from types import ModuleType
from typing import Final, cast

from verdictlib.jsonio import DataError
from verdictlib.protocol import PLAN_COMMIT

sys.path.append(str(Path(__file__).resolve().parents[3] / "bindings" / "python"))

import ommascore

ROOT: Final = Path(__file__).resolve().parents[3]
UNIFORM_WEIGHT: Final = 60


@dataclass(frozen=True, slots=True)
class Run:
    """One attempt of a check run; `workflow` is empty for an app that is not Actions."""

    app: str
    workflow: str
    name: str
    conclusion: str | None
    started_at: datetime | None
    completed_at: datetime | None


@dataclass(frozen=True, slots=True)
class Status:
    """One commit status as it was written."""

    context: str
    state: str
    created_at: datetime


@dataclass(frozen=True, slots=True)
class State:
    """What a gate saw of one check at merge."""

    workflow: str
    check: str
    checker: str
    outcome: str
    exit_code: int
    cancelled: bool = False


_RUN_STATES: Final[dict[str, tuple[str, int]]] = {
    "SUCCESS": ("pass", 0),
    "FAILURE": ("fail", 1),
    "TIMED_OUT": ("error", 1),
    "STARTUP_FAILURE": ("error", 1),
    "CANCELLED": ("error", 0),
    "STALE": ("error", 0),
    "ACTION_REQUIRED": ("error", 0),
    "NEUTRAL": ("info", 0),
    "SKIPPED": ("n-a", 0),
}
# The table gives no exit code for a status: `failure` and `error` are both red on GitHub.
_STATUS_STATES: Final[dict[str, tuple[str, int]]] = {
    "SUCCESS": ("pass", 0),
    "FAILURE": ("fail", 1),
    "ERROR": ("error", 1),
    "PENDING": ("unknown", 0),
    "EXPECTED": ("unknown", 0),
}
_WEIGHTS: Final[tuple[tuple[re.Pattern[str], int], ...]] = tuple(
    (re.compile(pattern, re.IGNORECASE), weight)
    for pattern, weight in (
        (r"codeql|secur|secret|vuln|audit|snyk|trivy|gitleaks|semgrep", 80),
        (
            (
                r"\bdocs?\b|documentation|spell|typo|link.?check|changelog|label|\bcla\b|\bdco\b|semantic|title|stale"
                r"|welcome|codecov|coverage|preview|vercel|netlify"
            ),
            20,
        ),
        (r"lint|format|fmt|style|prettier|eslint|ruff|clippy|pre-commit", 40),
        (r"test|build|compile|e2e|integration|check|\bci\b", 70),
    )
)
_OTHER_WEIGHT: Final = 60


def weight_for(workflow: str, check: str) -> int:
    """First match wins, on `workflow / check`."""
    name = f"{workflow} / {check}"
    return next((weight for pattern, weight in _WEIGHTS if pattern.search(name)), _OTHER_WEIGHT)


def _finished(run: Run, merged_at: datetime) -> bool:
    return run.completed_at is not None and run.completed_at <= merged_at


def _existed(run: Run, merged_at: datetime) -> bool:
    # A run that never says when it started counts only if it had finished by the merge.
    return _finished(run, merged_at) if run.started_at is None else run.started_at <= merged_at


def _run_state(run: Run, merged_at: datetime) -> State:
    checker = run.workflow or run.app
    if not _finished(run, merged_at) or run.conclusion is None:
        return State(run.workflow, run.name, checker, "unknown", 0)
    if run.conclusion not in _RUN_STATES:
        msg = f"unknown conclusion {run.conclusion!r}"
        raise DataError(msg)
    outcome, code = _RUN_STATES[run.conclusion]
    return State(run.workflow, run.name, checker, outcome, code, cancelled=run.conclusion == "CANCELLED")


def _status_state(status: Status) -> State:
    if status.state.upper() not in _STATUS_STATES:
        msg = f"unknown status state {status.state!r}"
        raise DataError(msg)
    outcome, code = _STATUS_STATES[status.state.upper()]
    return State("", status.context, f"status:{status.context}", outcome, code)


def _order(run: Run) -> tuple[float, float]:
    """Sort key of attempts: last started, then last completed."""
    started = run.started_at or run.completed_at
    return (
        0.0 if started is None else started.timestamp(),
        0.0 if run.completed_at is None else run.completed_at.timestamp(),
    )


def states_at_merge(runs: Sequence[Run], statuses: Sequence[Status], merged_at: datetime) -> list[State]:
    """Give the last attempt of each check, and the last status of each context, as they stood at `merged_at`."""
    last_run: dict[tuple[str, str, str], Run] = {}
    for run in sorted((r for r in runs if _existed(r, merged_at)), key=_order):
        last_run[run.app, run.workflow, run.name] = run
    last_status: dict[str, Status] = {}
    for status in sorted((s for s in statuses if s.created_at <= merged_at), key=lambda s: s.created_at):
        last_status[status.context] = status
    return [
        *(_run_state(last_run[key], merged_at) for key in sorted(last_run)),
        *(_status_state(last_status[context]) for context in sorted(last_status)),
    ]


def exit_code(states: Iterable[State], *, cancelled_is_red: bool = False) -> int:
    """Give the baseline: the glue script of `why-ommascore.md`; the second baseline counts a cancel too."""
    return int(any(state.exit_code == 1 or (cancelled_is_red and state.cancelled) for state in states))


def any_red_attempt(runs: Sequence[Run], statuses: Sequence[Status], merged_at: datetime) -> int:
    """Tell whether any attempt was red before the merge, whatever came after it."""
    red_run = any(
        r.conclusion is not None and _finished(r, merged_at) and _run_state(r, merged_at).exit_code for r in runs
    )
    red_status = any(s.created_at <= merged_at and _status_state(s).exit_code for s in statuses)
    return int(red_run or red_status)


type _Verdict = Callable[[Sequence[ommascore.Record], ommascore.Policy, str], ommascore.Verdict]


@dataclass(frozen=True, slots=True, kw_only=True)
class Binding:
    """What the study uses of `bindings/python/ommascore.py`."""

    record: type[ommascore.Record]
    outcome: type[ommascore.Outcome]
    policy: type[ommascore.Policy]
    verdict: _Verdict


def binding_of(module: ModuleType) -> Binding:
    """Take the four names from the binding, whether today's file or the one of an older commit."""
    names = module.__dict__
    return Binding(
        record=cast("type[ommascore.Record]", names["Record"]),  # the module is ommascore.py
        outcome=cast("type[ommascore.Outcome]", names["Outcome"]),  # the module is ommascore.py
        policy=cast("type[ommascore.Policy]", names["Policy"]),  # the module is ommascore.py
        verdict=cast("_Verdict", names["verdict"]),  # the module is ommascore.py
    )


def binding_at_plan_commit() -> Binding:
    """Load the binding as it was at the plan's commit, from this clone's git history (no network)."""
    shown = subprocess.run(  # noqa: S603 - fixed arguments, no input of others
        ["git", "-C", str(ROOT), "show", f"{PLAN_COMMIT}:bindings/python/ommascore.py"],  # noqa: S607 - git from PATH
        capture_output=True,
        check=False,
    )
    if shown.returncode != 0:
        msg = f"the plan's commit {PLAN_COMMIT} is not in this clone: {shown.stderr.decode(errors='replace')}"
        raise DataError(msg)
    name = "ommascore_at_plan"
    with tempfile.TemporaryDirectory() as folder:
        path = Path(folder) / f"{name}.py"
        _ = path.write_bytes(shown.stdout)
        spec = importlib.util.spec_from_file_location(name, path)
        if spec is None or spec.loader is None:
            msg = "the binding cannot be loaded"
            raise DataError(msg)
        module = importlib.util.module_from_spec(spec)
        sys.modules[name] = module
        spec.loader.exec_module(module)
    return binding_of(module)


def records(
    binding: Binding, subject: str, states: Sequence[State], *, uniform: int | None = None
) -> list[ommascore.Record]:
    return [
        binding.record(
            subject=subject,
            check=state.check.strip() or "(unnamed)",
            checker=state.checker,
            outcome=binding.outcome(state.outcome),
            weight=weight_for(state.workflow, state.check) if uniform is None else uniform,
            confidence=100,
        )
        for state in states
    ]
