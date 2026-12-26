"""`select` and `fetch`: read GitHub, keep every raw answer in the cache, resume where a run stopped.

The cache holds titles and bodies and stays outside git.
"""

from collections.abc import Callable, Sequence
from dataclasses import dataclass, field
from datetime import UTC, date, datetime, time, timedelta
from pathlib import Path
from typing import Final

from verdictlib import jsonio, snapshot
from verdictlib.checks import Run, Status
from verdictlib.github import Client, GithubError, RateLimitedError, UnavailableError
from verdictlib.protocol import (
    DROPPED_OWNER,
    MAX_REPOS,
    MENTION_WORDS,
    MIN_CONTROLS,
    MIN_MERGED,
    MIN_STARS,
    REVERTS_END,
    TROUBLE_DAYS,
    WINDOW_END,
    WINDOW_START,
    Link,
    PullRequest,
    days_between,
    eligible,
    in_window,
    mention_targets,
    parse_time,
    pick_controls,
    revert_links,
    select_cases,
    within_trouble_days,
)

REPOS: Final = "repos.json"
_SEARCH_CAP: Final = 1000
_PAGE: Final = 100
_COUNT_BATCH: Final = 20
_PR_BATCH: Final = 40
_RATE: Final = "rateLimit { cost remaining resetAt }"
_PR_FIELDS: Final = (
    "number mergedAt title additions deletions baseRefName headRefOid mergeCommit { oid } author { __typename }"
)
_REPO_SEARCH: Final = f"stars:>={MIN_STARS} archived:false fork:false sort:stars-desc"

Log = Callable[[str], None]


@dataclass(frozen=True, slots=True)
class Repo:
    name: str
    default_branch: str
    merged: int


@dataclass(frozen=True, slots=True)
class Change:
    """A later change and its text: a merged PR or a commit."""

    landed: datetime
    title: str
    body: str
    url: str
    number: int | None = None
    sha: str | None = None


@dataclass(frozen=True, slots=True)
class Commit:
    """What one commit leads to: the PR it stands for, and every PR it belongs to."""

    target: dict[str, object] | None
    pulls: frozenset[int]


def _cursor(variables: dict[str, str], after: str | None) -> tuple[str, str]:
    """Give the declaration and argument of a page cursor, adding the variable when there is one."""
    if after is None:
        return "", ""
    variables["after"] = after
    return ", $after: String!", ", after: $after"


def _next_page(connection: dict[str, object]) -> str | None:
    page = jsonio.obj(connection["pageInfo"])
    return jsonio.text(page["endCursor"]) if page["hasNextPage"] is True else None


# select


def _search_repo_page(client: Client, after: str | None) -> dict[str, object]:
    variables = {"q": _REPO_SEARCH}
    declared, used = _cursor(variables, after)
    query = (
        f"query($q: String!{declared}) {{ search(query: $q, type: REPOSITORY, first: {_PAGE}{used}) {{"
        " pageInfo { hasNextPage endCursor } nodes { ... on Repository {"
        f" nameWithOwner primaryLanguage {{ name }} defaultBranchRef {{ name }} }} }} }} {_RATE} }}"
    )
    return jsonio.obj(client.graphql(query, variables)["search"])


def _starred(client: Client) -> list[tuple[str, str]]:
    """Give (name, default branch) of the first 1000 repos that have a primary language."""
    found: list[tuple[str, str]] = []
    after: str | None = None
    seen = 0
    while seen < MAX_REPOS:
        page = _search_repo_page(client, after)
        nodes = [jsonio.obj(node) for node in jsonio.arr(page["nodes"])][: MAX_REPOS - seen]
        seen += len(nodes)
        for node in nodes:
            name = jsonio.text(node["nameWithOwner"])
            dropped = name.split("/")[0].lower() == DROPPED_OWNER
            if not dropped and node["primaryLanguage"] is not None and node["defaultBranchRef"] is not None:
                found.append((name, jsonio.text(jsonio.obj(node["defaultBranchRef"])["name"])))
        after = _next_page(page)
        if after is None or not nodes:
            break
    return found


def _merged_counts(client: Client, repos: Sequence[tuple[str, str]]) -> list[int]:
    variables = {
        f"q{i}": f"repo:{name} is:pr is:merged base:{branch} merged:{WINDOW_START}..{WINDOW_END}"
        for i, (name, branch) in enumerate(repos)
    }
    declared = ", ".join(f"${key}: String!" for key in variables)
    parts = " ".join(f"r{i}: search(query: $q{i}, type: ISSUE, first: 1) {{ issueCount }}" for i in range(len(repos)))
    data = client.graphql(f"query({declared}) {{ {parts} {_RATE} }}", variables)
    return [jsonio.integer(jsonio.obj(data[f"r{i}"])["issueCount"]) for i in range(len(repos))]


def select(client: Client, out: Path, cache: Path, log: Log) -> None:
    """Save the repo list once; a saved list is never refreshed."""
    if (out / REPOS).exists():
        log(f"{out / REPOS} exists; the list is never refreshed")
        return
    starred = jsonio.arr(jsonio.cached(cache / "select" / "starred.json", lambda: _starred(client)))
    pairs: list[tuple[str, str]] = []
    for item in starred:
        name, branch = jsonio.arr(item)
        pairs.append((jsonio.text(name), jsonio.text(branch)))
    kept: list[dict[str, object]] = []
    for start in range(0, len(pairs), _COUNT_BATCH):
        batch = pairs[start : start + _COUNT_BATCH]
        path = cache / "select" / f"counts-{start:04}.json"
        counts = jsonio.arr(jsonio.cached(path, lambda batch=batch: _merged_counts(client, batch)))
        kept.extend(
            {"name": name, "default_branch": branch, "merged": jsonio.integer(count)}
            for (name, branch), count in zip(batch, counts, strict=True)
            if jsonio.integer(count) >= MIN_MERGED
        )
        log(f"counted {start + len(batch)}/{len(pairs)} repos, {len(kept)} kept")
    jsonio.write(out / REPOS, kept)


def load_repos(out: Path) -> dict[str, Repo]:
    if not (out / REPOS).exists():
        msg = f"no {out / REPOS}: run select first"
        raise jsonio.DataError(msg)
    repos = (jsonio.obj(item) for item in jsonio.arr(jsonio.read(out / REPOS)))
    return {
        jsonio.text(r["name"]): Repo(
            jsonio.text(r["name"]), jsonio.text(r["default_branch"]), jsonio.integer(r["merged"])
        )
        for r in repos
    }


# Searches


def _shrinking[T](ask: Callable[[int], T], size: int) -> tuple[T, int]:
    """Ask for `size` things; when GitHub fails (a heavy query times out), ask again for half as many."""
    while True:
        try:
            return ask(size), size
        except RateLimitedError, UnavailableError:
            raise
        except GithubError:
            if size == 1:
                raise
            size //= 2


def _search_page(client: Client, query: str, after: str | None) -> dict[str, object]:
    variables = {"q": query}
    declared, used = _cursor(variables, after)

    def ask(size: int) -> dict[str, object]:
        text = (
            f"query($q: String!{declared}) {{ search(query: $q, type: ISSUE, first: {size}{used}) {{"
            " issueCount pageInfo { hasNextPage endCursor }"
            f" nodes {{ ... on PullRequest {{ {_PR_FIELDS} body url }} }} }} {_RATE} }}"
        )
        return jsonio.obj(client.graphql(text, variables)["search"])

    return _shrinking(ask, _PAGE)[0]


def search_prs(client: Client, query: str, start: datetime, end: datetime) -> list[dict[str, object]]:
    """Give every merged PR of `query` merged from `start` to `end`, splitting the range past the 1000 cap."""
    ranged = f"{query} merged:{start:%Y-%m-%dT%H:%M:%SZ}..{end:%Y-%m-%dT%H:%M:%SZ}"
    page = _search_page(client, ranged, None)
    if jsonio.integer(page["issueCount"]) > _SEARCH_CAP and end - start > timedelta(seconds=1):
        middle = (start + (end - start) / 2).replace(microsecond=0)
        return [
            *search_prs(client, query, start, middle),
            *search_prs(client, query, middle + timedelta(seconds=1), end),
        ]
    nodes = [jsonio.obj(node) for node in jsonio.arr(page["nodes"])]
    while (after := _next_page(page)) is not None:
        page = _search_page(client, ranged, after)
        nodes.extend(jsonio.obj(node) for node in jsonio.arr(page["nodes"]))
    return nodes


def _day_start(day: date) -> datetime:
    return datetime.combine(day, time(), UTC)


def _day_end(day: date) -> datetime:
    return datetime.combine(day, time(23, 59, 59), UTC)


def pull_request(repo: str, node: dict[str, object]) -> PullRequest:
    author = node.get("author")
    merge = node.get("mergeCommit")
    return PullRequest(
        repo=repo,
        number=jsonio.integer(node["number"]),
        merged_at=parse_time(jsonio.text(node["mergedAt"])),
        title=jsonio.text(node["title"]),
        bot=author is not None and jsonio.obj(author)["__typename"] == "Bot",
        additions=jsonio.integer(node["additions"]),
        deletions=jsonio.integer(node["deletions"]),
        base=jsonio.text(node["baseRefName"]),
        head=jsonio.text(node["headRefOid"]),
        merge_oid=None if merge is None else jsonio.text(jsonio.obj(merge)["oid"]),
    )


def _slug(repo: str) -> str:
    return repo.replace("/", "__")


# Reverts


def _commit_search(client: Client, repo: str, start: date, end: date) -> list[object]:
    query = f'repo:{repo} "This reverts commit" committer-date:{start}..{end}'
    items: list[object] = []
    page = 1
    while True:
        params = {"q": query, "per_page": str(_PAGE), "page": str(page)}
        answer = jsonio.obj(client.rest("search/commits", params))
        total = jsonio.integer(answer["total_count"])
        if total > _SEARCH_CAP and start < end:
            middle = start + (end - start) // 2
            return [
                *_commit_search(client, repo, start, middle),
                *_commit_search(client, repo, middle + timedelta(days=1), end),
            ]
        found = jsonio.arr(answer["items"])
        items.extend(found)
        if len(found) < _PAGE or len(items) >= min(total, _SEARCH_CAP):
            return items
        page += 1


def _later_changes(client: Client, repo: Repo) -> dict[str, object]:
    """Fetch the raw revert candidates of one repo: PRs with "revert" in the title, and commits."""
    query = f"repo:{repo.name} is:pr is:merged base:{repo.default_branch} revert in:title"
    searched = True
    try:
        commits = _commit_search(client, repo.name, WINDOW_START, REVERTS_END)
    except UnavailableError:
        commits, searched = [], False
    slim: list[dict[str, object]] = []
    for item in commits:
        commit = jsonio.obj(item)
        inner = jsonio.obj(commit["commit"])
        slim.append(
            {
                "sha": commit["sha"],
                "url": commit["html_url"],
                "message": inner["message"],
                "date": jsonio.obj(inner["committer"])["date"],
            }
        )
    return {
        "prs": search_prs(client, query, _day_start(WINDOW_START), _day_end(REVERTS_END)),
        "commits": slim,
        "commit_search_failed": not searched,
    }


def _changes(raw: dict[str, object]) -> list[Change]:
    out = [
        Change(
            landed=parse_time(jsonio.text(node["mergedAt"])),
            title=jsonio.text(node["title"]),
            body=jsonio.text(node["body"]),
            url=jsonio.text(node["url"]),
            number=jsonio.integer(node["number"]),
        )
        for node in (jsonio.obj(item) for item in jsonio.arr(raw["prs"]))
    ]
    for commit in (jsonio.obj(item) for item in jsonio.arr(raw["commits"])):
        message = jsonio.text(commit["message"])
        out.append(
            Change(
                landed=parse_time(jsonio.text(commit["date"])),
                title=message.split("\n", 1)[0],
                body=message,
                url=jsonio.text(commit["url"]),
                sha=jsonio.text(commit["sha"]),
            )
        )
    return out


def _batched(client: Client, repo: str, parts: Sequence[str]) -> list[object]:
    """Ask for `parts` of one repository, 40 a query; a part that is not there is null."""
    owner, name = repo.split("/")
    out: list[object] = []
    size = _PR_BATCH

    def ask(count: int) -> list[object]:
        batch = parts[len(out) : len(out) + count]
        asked = " ".join(f"a{i}: {part}" for i, part in enumerate(batch))
        query = f"query($o: String!, $n: String!) {{ repository(owner: $o, name: $n) {{ {asked} }} {_RATE} }}"
        answer = client.graphql(query, {"o": owner, "n": name})["repository"]
        found = {} if answer is None else jsonio.obj(answer)
        return [found.get(f"a{i}") for i in range(len(batch))]

    while len(out) < len(parts):
        got, size = _shrinking(ask, size)
        out.extend(got)
    return out


def _commits(client: Client, repo: Repo, shas: Sequence[str]) -> dict[str, Commit]:
    """Match each commit to the PR whose merge commit it is, else to the first merged PR it belongs to."""
    fields = f"associatedPullRequests(first: 10) {{ nodes {{ {_PR_FIELDS} repository {{ nameWithOwner }} }} }}"
    # A sha is hex by the pattern that found it, so it is safe inside the query.
    parts = [f'object(expression: "{sha}") {{ ... on Commit {{ oid {fields} }} }}' for sha in shas]
    out: dict[str, Commit] = {}
    for sha, value in zip(shas, _batched(client, repo.name, parts), strict=True):
        commit = {} if value is None else jsonio.obj(value)
        linked = jsonio.obj(commit.get("associatedPullRequests", {"nodes": []}))
        merged = [
            node
            for node in (jsonio.obj(item) for item in jsonio.arr(linked["nodes"]))
            if node["mergedAt"] is not None
            and node["baseRefName"] == repo.default_branch
            and jsonio.text(jsonio.obj(node["repository"])["nameWithOwner"]).lower() == repo.name.lower()
        ]
        own = [
            node
            for node in merged
            if node["mergeCommit"] is not None and jsonio.obj(node["mergeCommit"])["oid"] == commit.get("oid")
        ]
        ordered = sorted(merged, key=lambda node: jsonio.text(node["mergedAt"]))
        chosen = own or ordered
        out[sha] = Commit(chosen[0] if chosen else None, frozenset(jsonio.integer(n["number"]) for n in merged))
    return out


def _resolve_reverts(client: Client, repo: Repo, raw: dict[str, object]) -> dict[str, object]:
    """Turn the revert candidates into target PRs; count the links that lead nowhere."""
    links: list[tuple[Change, Link]] = [
        (change, link)
        for change in _changes(raw)
        for link in revert_links(repo.name, change.title, change.body, is_pr=change.number is not None)
    ]
    # The reverting commits are looked up too: a PR whose own commit undoes another of its commits reverts nothing.
    shas = sorted(
        {link.sha for _, link in links if link.sha is not None}
        | {change.sha for change, _ in links if change.sha is not None}
    )
    numbers = sorted({link.number for _, link in links if link.number is not None})
    by_sha = _commits(client, repo, shas) if shas else {}
    asked = [f"pullRequest(number: {number}) {{ {_PR_FIELDS} }}" for number in numbers]
    by_number = dict(zip(numbers, _batched(client, repo.name, asked), strict=True))
    targets: dict[str, dict[str, object]] = {}
    unresolved: set[str] = set()
    for change, link in links:
        value = by_sha[link.sha or ""].target if link.number is None else by_number[link.number]
        node = None if value is None else jsonio.obj(value)
        if node is None or node["mergedAt"] is None or node["baseRefName"] != repo.default_branch:
            unresolved.add(link.sha or f"#{link.number}")
            continue
        number = jsonio.integer(node["number"])
        merged = parse_time(jsonio.text(node["mergedAt"]))
        # "A later change": never the PR itself, never one that landed before it.
        own = number == change.number or (change.sha is not None and number in by_sha[change.sha].pulls)
        if own or days_between(merged, change.landed) < 0:
            continue
        found = targets.setdefault(str(number), {"pr": node, "reverts": []})
        jsonio.arr(found["reverts"]).append(
            {
                "days": days_between(merged, change.landed),
                "rule": link.rule,
                "url": change.url,
                "title": change.title,
                "body": change.body,
            }
        )
    return {"targets": targets, "unresolved": sorted(unresolved)}


@dataclass
class Reverts:
    """What every repo's reverts say: the reverted PRs, the case candidates and their evidence."""

    reverted: set[str] = field(default_factory=set[str])
    candidates: list[PullRequest] = field(default_factory=list[PullRequest])
    days: dict[str, float] = field(default_factory=dict[str, float])
    rules: dict[str, tuple[str, ...]] = field(default_factory=dict[str, tuple[str, ...]])
    unresolved: int = 0
    commit_searches_failed: int = 0

    def add(self, repo: Repo, resolved: dict[str, object]) -> None:
        self.unresolved += len(jsonio.arr(resolved["unresolved"]))
        for value in jsonio.obj(resolved["targets"]).values():
            target = jsonio.obj(value)
            pr = pull_request(repo.name, jsonio.obj(target["pr"]))
            # A reverted PR is never a control, however late the revert.
            self.reverted.add(pr.key)
            soon = [
                revert
                for revert in (jsonio.obj(item) for item in jsonio.arr(target["reverts"]))
                if jsonio.number(revert["days"]) <= TROUBLE_DAYS
            ]
            if soon and eligible(pr, repo.default_branch):
                self.candidates.append(pr)
                self.days[pr.key] = min(jsonio.number(revert["days"]) for revert in soon)
                self.rules[pr.key] = tuple(sorted({jsonio.text(revert["rule"]) for revert in soon}))


def _reverts(client: Client, repos: dict[str, Repo], cache: Path, log: Log) -> Reverts:
    out = Reverts()
    for index, repo in enumerate(repos.values(), start=1):
        raw_path = cache / "reverts-raw" / f"{_slug(repo.name)}.json"
        raw = jsonio.obj(jsonio.cached(raw_path, lambda repo=repo: _later_changes(client, repo)))
        path = cache / "reverts" / f"{_slug(repo.name)}.json"
        resolved = jsonio.cached(path, lambda repo=repo, raw=raw: _resolve_reverts(client, repo, raw))
        out.commit_searches_failed += raw["commit_search_failed"] is True
        out.add(repo, jsonio.obj(resolved))
        log(f"reverts {index}/{len(repos)} {repo.name}: {len(out.candidates)} candidates so far")
    return out


# The second label


def _mentions(client: Client, repo: Repo) -> list[dict[str, object]]:
    found: dict[int, dict[str, object]] = {}
    for word in MENTION_WORDS:
        query = f"repo:{repo.name} is:pr is:merged base:{repo.default_branch} {word} in:title,body"
        for node in search_prs(client, query, _day_start(WINDOW_START), _day_end(REVERTS_END)):
            found[jsonio.integer(node["number"])] = node
    return [found[number] for number in sorted(found)]


def _blamed(nodes: Sequence[object], sampled: dict[int, PullRequest]) -> set[str]:
    """Give the sampled PRs a later PR blames within 30 days."""
    out: set[str] = set()
    for node in (jsonio.obj(item) for item in nodes):
        landed = parse_time(jsonio.text(node["mergedAt"]))
        for number in mention_targets(jsonio.text(node["title"]), jsonio.text(node["body"])):
            pr = sampled.get(number)
            if pr is not None and number != node["number"] and within_trouble_days(pr.merged_at, landed):
                out.add(pr.key)
    return out


# Checks


def _graphql_checks(client: Client, pr: PullRequest) -> tuple[list[list[object]], bool, bool]:
    """Give the runs of the head commit, whether the answer is whole, and whether it has statuses."""
    owner, name = pr.repo.split("/")
    query = (
        "query($o: String!, $n: String!, $oid: GitObjectID!) { repository(owner: $o, name: $n) {"
        " object(oid: $oid) { ... on Commit { status { contexts { context } } checkSuites(first: 50) {"
        " pageInfo { hasNextPage } nodes { app { slug } workflowRun { workflow { name } }"
        " checkRuns(first: 100, filterBy: {checkType: ALL}) { pageInfo { hasNextPage }"
        f" nodes {{ name conclusion startedAt completedAt }} }} }} }} }} }} }} {_RATE} }}"
    )
    answer = client.graphql(query, {"o": owner, "n": name, "oid": pr.head})["repository"]
    commit = None if answer is None else jsonio.obj(answer).get("object")
    if commit is None:
        return [], False, True
    table = jsonio.obj(commit)
    suites = jsonio.obj(table["checkSuites"])
    whole = jsonio.obj(suites["pageInfo"])["hasNextPage"] is not True
    runs: list[list[object]] = []
    for suite in (jsonio.obj(item) for item in jsonio.arr(suites["nodes"])):
        app = "" if suite["app"] is None else jsonio.text(jsonio.obj(suite["app"])["slug"])
        flow = suite["workflowRun"]
        workflow = "" if flow is None else jsonio.text(jsonio.obj(jsonio.obj(flow)["workflow"])["name"])
        check_runs = jsonio.obj(suite["checkRuns"])
        whole = whole and jsonio.obj(check_runs["pageInfo"])["hasNextPage"] is not True
        runs.extend(
            [app, workflow, node["name"], node["conclusion"], node["startedAt"], node["completedAt"]]
            for node in (jsonio.obj(item) for item in jsonio.arr(check_runs["nodes"]))
        )
    return runs, whole, table["status"] is not None


def _rest_pages(client: Client, path: str, params: dict[str, str], key: str | None) -> list[dict[str, object]]:
    out: list[dict[str, object]] = []
    page = 1
    while True:
        answer = client.rest(path, {**params, "per_page": str(_PAGE), "page": str(page)})
        found = jsonio.arr(answer if key is None else jsonio.obj(answer)[key])
        out.extend(jsonio.obj(item) for item in found)
        if len(found) < _PAGE:
            return out
        page += 1


def _upper(value: object) -> str | None:
    return None if value is None else jsonio.text(value).upper()


def _rest_checks(client: Client, pr: PullRequest) -> list[list[object]]:
    path = f"repos/{pr.repo}/commits/{pr.head}/check-runs"
    found = _rest_pages(client, path, {"filter": "all"}, "check_runs")
    if not found:
        return []
    flows = _rest_pages(client, f"repos/{pr.repo}/actions/runs", {"head_sha": pr.head}, "workflow_runs")
    names = {jsonio.integer(flow["check_suite_id"]): jsonio.text(flow["name"]) for flow in flows}
    return [
        [
            "" if run["app"] is None else jsonio.obj(run["app"])["slug"],
            names.get(jsonio.integer(jsonio.obj(run["check_suite"])["id"]), ""),
            run["name"],
            _upper(run["conclusion"]),
            run["started_at"],
            run["completed_at"],
        ]
        for run in found
    ]


def fetch_checks(client: Client, pr: PullRequest) -> dict[str, object]:
    """Fetch every attempt and status of the head commit; REST again when GraphQL gave nothing or not all."""
    try:
        runs, whole, has_statuses = _graphql_checks(client, pr)
    except RateLimitedError:
        raise
    except GithubError:
        # A query too heavy for GraphQL would fail on every resume: ask REST instead.
        runs, whole, has_statuses = [], False, True
    by_rest = not runs or not whole
    missing = False
    statuses: list[list[object]] = []
    try:
        if by_rest:
            runs = _rest_checks(client, pr)
        if has_statuses:
            found = _rest_pages(client, f"repos/{pr.repo}/commits/{pr.head}/statuses", {}, None)
            statuses = [[s["context"], _upper(s["state"]), s["created_at"]] for s in found]
    except UnavailableError:
        missing = True
    return {"runs": runs, "statuses": statuses, "by_rest": by_rest and bool(runs), "missing": missing}


def _moment(value: object) -> datetime | None:
    return None if value is None else parse_time(jsonio.text(value))


def _checks_of(value: dict[str, object]) -> tuple[tuple[Run, ...], tuple[Status, ...]]:
    runs: list[Run] = []
    for item in jsonio.arr(value["runs"]):
        app, workflow, name, conclusion, started, completed = jsonio.arr(item)
        runs.append(
            Run(
                jsonio.text(app),
                jsonio.text(workflow),
                jsonio.text(name),
                jsonio.opt_text(conclusion),
                _moment(started),
                _moment(completed),
            )
        )
    statuses: list[Status] = []
    for item in jsonio.arr(value["statuses"]):
        context, state, created = jsonio.arr(item)
        statuses.append(Status(jsonio.text(context), jsonio.text(state), parse_time(jsonio.text(created))))
    return tuple(runs), tuple(statuses)


# fetch


def _day_prs(client: Client, repo: Repo, day: date, cache: Path) -> list[PullRequest]:
    query = f"repo:{repo.name} is:pr is:merged base:{repo.default_branch}"

    def ask() -> list[dict[str, object]]:
        nodes = search_prs(client, query, _day_start(day), _day_end(day))
        return [{key: value for key, value in node.items() if key != "body"} for node in nodes]

    path = cache / "days" / _slug(repo.name) / f"{day}.json"
    return [pull_request(repo.name, jsonio.obj(node)) for node in jsonio.arr(jsonio.cached(path, ask))]


def fetch(client: Client, out: Path, cache: Path, log: Log) -> None:
    """Fetch reverts, pick cases and controls, fetch their checks and write the snapshot."""
    if (out / snapshot.META).exists():
        log(f"{out / snapshot.META} exists; the snapshot is frozen")
        return
    repos = load_repos(out)
    reverts = _reverts(client, repos, cache, log)
    cases = select_cases(pr for pr in reverts.candidates if in_window(pr.merged_at))
    branches = {repo.name: repo.default_branch for repo in repos.values()}
    sets = pick_controls(cases, lambda repo, day: _day_prs(client, repos[repo], day, cache), branches, reverts.reverted)
    members = {case.key: [case, *sets[case.key]] for case in cases if case.key in sets}
    log(f"{len(cases)} cases, {len(members)} sets with {MIN_CONTROLS}+ controls")
    checks: dict[str, dict[str, object]] = {}
    sampled = [pr for group in members.values() for pr in group]
    for index, pr in enumerate(sampled, start=1):
        path = cache / "checks" / _slug(pr.repo) / f"{pr.number}.json"
        checks[pr.key] = jsonio.obj(jsonio.cached(path, lambda pr=pr: fetch_checks(client, pr)))
        if index % _PAGE == 0:
            log(f"checks {index}/{len(sampled)}")
    blamed: set[str] = set()
    for name in sorted({pr.repo for pr in sampled}):
        path = cache / "mentions" / f"{_slug(name)}.json"
        nodes = jsonio.arr(jsonio.cached(path, lambda name=name: _mentions(client, repos[name])))
        blamed |= _blamed(nodes, {pr.number: pr for pr in sampled if pr.repo == name})
        log(f"second label {name}")
    entries = _entries(members, checks, reverts, blamed)
    counts: dict[str, object] = {
        "repos_listed": len(repos),
        "unresolved_links": reverts.unresolved,
        "repos_without_commit_search": reverts.commit_searches_failed,
        "case_candidates": len(reverts.candidates),
        "cases_drawn": len(cases),
        "sets_drawn": len(members),
        "sets_kept": sum(entry.case for entry in entries),
        "prs_checks_unavailable": sum(value["missing"] is True for value in checks.values()),
        "prs_checks_by_rest": sum(value["by_rest"] is True for value in checks.values()),
        "prs_without_any_check": sum(not entry.runs and not entry.statuses for entry in entries),
    }
    snapshot.write(out, entries, counts)
    log(f"snapshot written to {out}: {jsonio.dumps(counts)}")


def _entries(
    members: dict[str, list[PullRequest]],
    checks: dict[str, dict[str, object]],
    reverts: Reverts,
    blamed: set[str],
) -> list[snapshot.Entry]:
    """Build the snapshot rows; a PR whose checks are gone is left out, and with it a set that gets too small."""
    out: list[snapshot.Entry] = []
    for group, prs in members.items():
        kept = [pr for pr in prs if checks[pr.key]["missing"] is not True]
        if not kept or kept[0].key != group or len(kept) <= MIN_CONTROLS:
            continue
        for pr in kept:
            case = pr.key == group
            runs, statuses = _checks_of(checks[pr.key])
            out.append(
                snapshot.Entry(
                    repo=pr.repo,
                    number=pr.number,
                    group=group,
                    case=case,
                    merged_at=pr.merged_at,
                    additions=pr.additions,
                    deletions=pr.deletions,
                    revert_days=reverts.days[pr.key] if case else None,
                    rules=reverts.rules[pr.key] if case else (),
                    mention=pr.key in blamed,
                    runs=runs,
                    statuses=statuses,
                )
            )
    return out
