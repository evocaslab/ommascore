#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.14"
# dependencies = ["typer==0.29.3"]
# ///
"""Does a verdict or a health number predict later trouble? The registered study, step by step.

The protocol is docs/research/261225-verdict-and-trouble-plan.md. Run in this order, committing the snapshot
folder after `fetch`, after `audit` and after `analyse`:

    select    the repo list (saved once, never refreshed)
    fetch     reverts, cases, controls and their checks; writes the snapshot
    audit     exposure counts, and a worksheet of 50 cases to mark; run again once it is marked
    analyse   the analysis, once; reads only the snapshot and needs no network

Exit codes: 0 done; 1 GitHub failed (run again, it resumes); 2 wrong usage or data; 3 rate limit (run again after
it resets, it resumes).
"""

import json
import sys
from collections.abc import Callable
from pathlib import Path
from typing import Annotated, Final

import typer
from verdictlib import analysis, checks, collect, jsonio
from verdictlib.github import GhClient, GithubError, RateLimitedError

SNAPSHOT: Final = checks.ROOT / "docs" / "research" / "data" / "261225-verdict"
CACHE: Final = Path.home() / ".cache" / "ommascore" / "261225-verdict"
FAILED: Final = 1
BAD_DATA: Final = 2
RATE_LIMITED: Final = 3

app = typer.Typer(add_completion=False, no_args_is_help=True, help=__doc__)

Out = Annotated[Path, typer.Option("--out", help="The snapshot folder, committed to git.")]
Cache = Annotated[Path, typer.Option("--cache", help="Raw answers, with titles and text: outside git.")]


def _log(message: str) -> None:
    typer.echo(message, err=True)


def _outside_repo(cache: Path) -> Path:
    if cache.resolve().is_relative_to(checks.ROOT):
        msg = f"the cache holds titles and message text and must be outside the repository: {cache}"
        raise jsonio.DataError(msg)
    return cache


def run(step: Callable[[], None]) -> None:
    """Run one step and turn its failure into the exit code."""
    try:
        step()
    except RateLimitedError as error:
        _log(f"rate limit, run the same command again after it resets: {error}")
        raise typer.Exit(RATE_LIMITED) from error
    except GithubError as error:
        _log(f"GitHub failed, run the same command again to resume: {error}")
        raise typer.Exit(FAILED) from error
    except jsonio.DataError as error:
        _log(f"error: {error}")
        raise typer.Exit(BAD_DATA) from error


@app.command()
def select(out: Out = SNAPSHOT, cache: Cache = CACHE) -> None:
    """Save the repo list."""
    run(lambda: collect.select(GhClient(), out, _outside_repo(cache), _log))


@app.command()
def fetch(out: Out = SNAPSHOT, cache: Cache = CACHE) -> None:
    """Fetch reverts, cases, controls and checks into the snapshot."""
    run(lambda: collect.fetch(GhClient(), out, _outside_repo(cache), _log))


@app.command()
def audit(out: Out = SNAPSHOT, cache: Cache = CACHE) -> None:
    """Count exposures and audit the labels, both without the join."""
    run(lambda: analysis.audit(checks.binding_at_plan_commit(), out, _outside_repo(cache), _log))


@app.command()
def analyse(out: Out = SNAPSHOT) -> None:
    """Run the analysis once and print its result."""

    def step() -> None:
        result = analysis.analyse(checks.binding_at_plan_commit(), out)
        typer.echo(json.dumps(result, indent=2, ensure_ascii=False))

    run(step)


if __name__ == "__main__":
    sys.exit(app())
