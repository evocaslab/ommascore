"""GitHub through the `gh` CLI, with the rate limits: stop cleanly and let the next run resume."""

import subprocess
import time
from collections.abc import Mapping
from dataclasses import dataclass, field
from datetime import UTC, datetime
from typing import Final, Protocol

from verdictlib import jsonio

# Left for everything else that uses the same account.
_GRAPHQL_FLOOR: Final = 1500
_CORE_FLOOR: Final = 1500
_TRIES: Final = 3
_MAX_SEARCH_WAIT: Final = 120.0
# GitHub also limits bursts (the "secondary" limit): space the queries, and wait that limit out.
_PACE: Final = 1.0
_BURST_WAIT: Final = 120.0
_BURST_WAITS: Final = 5


class GithubError(RuntimeError):
    """GitHub refused or failed a request."""


class RateLimitedError(GithubError):
    """A rate limit is (nearly) used up; run the same command again after it resets."""


class UnavailableError(GithubError):
    """The thing asked for is not there."""


class Client(Protocol):
    def graphql(self, query: str, variables: Mapping[str, str]) -> dict[str, object]: ...

    def rest(self, path: str, params: Mapping[str, str]) -> object: ...


def _gh(arguments: list[str]) -> tuple[int, str, str]:
    done = subprocess.run(  # noqa: S603 - arguments are built here, never by a shell
        ["gh", "api", *arguments],  # noqa: S607 - gh from PATH
        capture_output=True,
        text=True,
        check=False,
    )
    return done.returncode, done.stdout, done.stderr


def _limited(message: str) -> bool:
    lowered = message.lower()
    return "rate limit" in lowered or "rate_limited" in lowered or "abuse detection" in lowered


@dataclass
class GhClient:
    """The real client; it remembers what each answer said about the limits."""

    remaining: int | None = None
    reset_at: str = ""
    core_left: int | None = None
    core_reset: str = ""
    spent: int = field(default=0)

    def graphql(self, query: str, variables: Mapping[str, str]) -> dict[str, object]:
        """Give `data`; a NOT_FOUND part stays null, every other error stops."""
        if self.remaining is not None and self.remaining < _GRAPHQL_FLOOR:
            msg = f"GraphQL points nearly used up ({self.remaining} left, reset {self.reset_at})"
            raise RateLimitedError(msg)
        arguments = ["graphql", "-f", f"query={query}"]
        for name, value in variables.items():
            arguments.extend(["-f", f"{name}={value}"])
        failure = ""
        tries = waits = 0
        while tries < _TRIES:
            time.sleep(_PACE)
            code, out, err = _gh(arguments)
            if "secondary rate limit" in f"{out} {err}".lower() and waits < _BURST_WAITS:
                waits += 1
                time.sleep(_BURST_WAIT)
                continue
            tries += 1
            if _limited(err) and not out.startswith("{"):
                raise RateLimitedError(err.strip())
            if not out.startswith("{"):
                failure = err.strip() or f"gh exit {code}"
                continue
            answer = jsonio.obj(jsonio.loads(out))
            errors = [jsonio.obj(e) for e in jsonio.arr(answer.get("errors", []))]
            messages = "; ".join(str(e.get("message")) for e in errors)
            refused = str(answer.get("message", ""))
            if any(e.get("type") == "RATE_LIMITED" for e in errors) or _limited(messages) or _limited(refused):
                raise RateLimitedError(messages or refused)
            if answer.get("data") is not None and all(e.get("type") == "NOT_FOUND" for e in errors):
                data = jsonio.obj(answer["data"])
                self._note(data.get("rateLimit"))
                return data
            failure = messages or err.strip()
        msg = f"GraphQL failed {_TRIES} times: {failure}"
        raise GithubError(msg)

    def _note(self, limit: object) -> None:
        if limit is not None:
            read = jsonio.obj(limit)
            self.remaining = jsonio.integer(read["remaining"])
            self.reset_at = jsonio.text(read["resetAt"])
            self.spent += jsonio.integer(read["cost"])

    def rest(self, path: str, params: Mapping[str, str]) -> object:
        """GET one page. The search limit is per minute, so it is waited out here; the hourly one stops the run."""
        search = path.startswith("search/")
        if not search and self.core_left is not None and self.core_left < _CORE_FLOOR:
            msg = f"REST requests nearly used up ({self.core_left} left, reset {self.core_reset})"
            raise RateLimitedError(msg)
        arguments = ["-i", "-X", "GET", path]
        for name, value in params.items():
            arguments.extend(["-f", f"{name}={value}"])
        failure = ""
        for _ in range(_TRIES):
            code, out, err = _gh(arguments)
            head, _, body = out.replace("\r\n", "\n").partition("\n\n")
            lines = head.split("\n")
            status = lines[0].split()[1] if lines[0].startswith("HTTP/") else ""
            headers = {name.lower(): value.strip() for name, _, value in (line.partition(":") for line in lines[1:])}
            if status == "200":
                self._wait_or_note(headers, search=search)
                return jsonio.loads(body)
            if status == "429" or (status == "403" and (_limited(body) or _limited(err))):
                msg = f"REST rate limit on {path}: {err.strip()}"
                raise RateLimitedError(msg)
            if status in {"404", "409", "422"}:
                msg = f"{path}: HTTP {status}"
                raise UnavailableError(msg)
            failure = err.strip() or f"gh exit {code}, HTTP {status}"
        msg = f"{path} failed {_TRIES} times: {failure}"
        raise GithubError(msg)

    def _wait_or_note(self, headers: Mapping[str, str], *, search: bool) -> None:
        left = int(headers.get("x-ratelimit-remaining", "1000"))
        reset = float(headers.get("x-ratelimit-reset", "0"))
        if not search:
            self.core_left = left
            self.core_reset = datetime.fromtimestamp(reset, UTC).isoformat()
        elif left == 0:
            time.sleep(min(max(reset - time.time(), 0.0) + 1.0, _MAX_SEARCH_WAIT))
