"""The registered sample and labels: window, exclusions, revert links, hashes, cases and controls."""

import hashlib
import re
from collections.abc import Callable, Iterable, Sequence
from dataclasses import dataclass
from datetime import UTC, date, datetime, timedelta
from typing import Final

WINDOW_START: Final = date(2026, 5, 15)
WINDOW_END: Final = date(2026, 11, 15)
REVERTS_END: Final = date(2026, 12, 15)
TROUBLE_DAYS: Final = 30
CASES_PER_REPO: Final = 20
CONTROLS_PER_CASE: Final = 5
MIN_CONTROLS: Final = 2
CONTROL_DAYS: Final = 14
MIN_STARS: Final = 5000
MAX_REPOS: Final = 1000
MIN_MERGED: Final = 300
DROPPED_OWNER: Final = "evocaslab"
SEED_PREFIX: Final = "ommascore-1:"
# "Records are judged by `bindings/python/ommascore.py` from this repo at the plan's commit."
PLAN_COMMIT: Final = "5343496c534b7d2c6f46d0ba5c9afca257dd8002"
MENTION_WORDS: Final = ("regression", "broken", "broke", "introduced", "caused")

_EXCLUDED: Final = re.compile(r"(?i)^\s*(\[[^\]]*\]\s*)?(revert|reapply|re-?land)\b")
_R1: Final = re.compile(r"(?im)^\s*Reverts\s+(?:([\w.-]+/[\w.-]+))?#(\d+)\b")
_R2: Final = re.compile(r"(?i)\bThis reverts commit ([0-9a-f]{7,40})\b")
_R3: Final = re.compile(r"""(?i)^\s*revert\b.*\(#(\d+)\)"?\s*(?:\(#\d+\))?\s*$""")
_REVERT_OF_REVERT: Final = re.compile(r"""(?i)^\s*revert\s+"?(revert|reapply)""")
_MENTION: Final = re.compile(
    r"(?i)\b(regression|broken|broke|introduced|caused)\b[^.\n]{0,40}\b(by|in|from|since)\s+#(\d+)\b"
)


@dataclass(frozen=True, slots=True, kw_only=True)
class PullRequest:
    """A merged PR; `title` is used for the exclusions only and never reaches the snapshot."""

    repo: str
    number: int
    merged_at: datetime
    title: str
    bot: bool
    additions: int
    deletions: int
    base: str
    head: str
    merge_oid: str | None

    @property
    def key(self) -> str:
        return f"{self.repo}#{self.number}"


@dataclass(frozen=True, slots=True)
class Link:
    """What one later change says it reverts: a PR `number`, or a commit `sha`."""

    rule: str
    number: int | None = None
    sha: str | None = None


def parse_time(value: str) -> datetime:
    """Read an ISO 8601 time with its offset, as UTC."""
    parsed = datetime.fromisoformat(value)
    if parsed.tzinfo is None:
        msg = f"time without an offset: {value!r}"
        raise ValueError(msg)
    return parsed.astimezone(UTC)


def days_between(earlier: datetime, later: datetime) -> float:
    return (later - earlier).total_seconds() / 86_400


def within_trouble_days(merged: datetime, later: datetime) -> bool:
    return 0 <= days_between(merged, later) <= TROUBLE_DAYS


def sha256_hex(value: str) -> str:
    return hashlib.sha256(value.encode()).hexdigest()


def pr_hash(repo: str, number: int) -> str:
    return sha256_hex(f"{SEED_PREFIX}{repo}#{number}")


def in_window(moment: datetime) -> bool:
    return WINDOW_START <= moment.astimezone(UTC).date() <= WINDOW_END


def eligible(pr: PullRequest, default_branch: str) -> bool:
    """May this PR be a case or a control: merged into the default branch in the window, by no bot, not a revert."""
    return pr.base == default_branch and in_window(pr.merged_at) and not pr.bot and _EXCLUDED.search(pr.title) is None


def revert_links(repo: str, title: str, body: str, *, is_pr: bool) -> list[Link]:
    """Give the links of one later change; `title` is a PR title or the first line of a commit message.

    R1 and R3 read a PR only; R2 reads both. A revert of a revert names nothing.
    """
    if _REVERT_OF_REVERT.search(title):
        return []
    links: list[Link] = []
    if is_pr:
        for match in _R1.finditer(body):
            other = match[1]
            if other is None or other.lower() == repo.lower():
                links.append(Link("R1", number=int(match[2])))
        found = _R3.search(title)
        if found:
            links.append(Link("R3", number=int(found[1])))
    links.extend(Link("R2", sha=match[1].lower()) for match in _R2.finditer(body))
    return list(dict.fromkeys(links))


def mention_targets(title: str, body: str) -> set[int]:
    """Give the PR numbers a title or body blames (the second label)."""
    return {int(match[3]) for part in (title, body) for match in _MENTION.finditer(part)}


def select_cases(candidates: Iterable[PullRequest]) -> list[PullRequest]:
    """Keep at most 20 reverted PRs of each repo, those with the lowest hash."""
    by_repo: dict[str, list[PullRequest]] = {}
    for pr in candidates:
        by_repo.setdefault(pr.repo, []).append(pr)
    out: list[PullRequest] = []
    for repo in sorted(by_repo):
        out.extend(sorted(by_repo[repo], key=lambda pr: pr_hash(pr.repo, pr.number))[:CASES_PER_REPO])
    return out


def control_days(case: PullRequest) -> list[date]:
    """Give the days within 14 either side of the case's merge and inside the window, in the case's seeded order."""
    middle = case.merged_at.astimezone(UTC).date()
    days = (middle + timedelta(days=shift) for shift in range(-CONTROL_DAYS, CONTROL_DAYS + 1))
    inside = (day for day in days if WINDOW_START <= day <= WINDOW_END)
    return sorted(inside, key=lambda day: sha256_hex(f"{SEED_PREFIX}{case.key}:{day.isoformat()}"))


def pick_controls(
    cases: Sequence[PullRequest],
    day_prs: Callable[[str, date], Sequence[PullRequest]],
    default_branches: dict[str, str],
    reverted: set[str],
) -> dict[str, list[PullRequest]]:
    """Give each kept case its controls, cases taken in hash order; a set with under two controls is dropped.

    `reverted` holds the keys of every PR a later change reverts: none of them is ever a control.
    """
    used = {case.key for case in cases}
    out: dict[str, list[PullRequest]] = {}
    for case in sorted(cases, key=lambda pr: pr_hash(pr.repo, pr.number)):
        found: list[PullRequest] = []
        for day in control_days(case):
            if len(found) == CONTROLS_PER_CASE:
                break
            free = [
                pr
                for pr in day_prs(case.repo, day)
                if eligible(pr, default_branches[case.repo]) and pr.key not in reverted and pr.key not in used
            ]
            if free:
                choice = min(free, key=lambda pr: pr_hash(pr.repo, pr.number))
                found.append(choice)
                used.add(choice.key)
        if len(found) >= MIN_CONTROLS:
            out[case.key] = found
        else:
            used.difference_update(pr.key for pr in found)
    return out
