---
id: 0009-one-page-shell
status: accepted
date: 2026-12-27
reopen_when: a report needs a script, or a consumer cannot use minijinja or Jinja2
---

# One page shell for every report

## Status

accepted

## Context

A verdict was readable only as text. What the known users showed on 2026-12-27:

| User | What a person sees |
| --- | --- |
| the CI Action and TierLine's CI job | a line or a Markdown summary in the job log |
| public-ready | records and an exit code |
| Ommascan | its own HTML page from its findings; from OmmaScore it takes only the severity levels |
| the Vue package `OmmaVerdict` | no application found that uses it |

Ommascan's page is built from strings, with no content security policy, no dark colours and no viewport for a phone.
Both reports need the same frame.

## Considered options

| Option | Fits | Cost | Hard to undo |
| --- | --- | --- | --- |
| **A crate with templates, the shell shared** (chosen) | one command; another report extends the shell | a new published crate and the `minijinja` dependency | no |
| A script page around `OmmaVerdict` | reuses the Vue view | the page needs scripts and a Node build | no |
| Copy Ommascan's page | nothing to publish | two copies of the escaping and layout rules | no |

## Decision

`crates/page` (`ommascore-page`) holds the page of a verdict and, as `SHELL` and `PARTS`, the frame other reports
extend: no script, no request, colours for light and dark, phone and print layout. A report keeps its own blocks,
texts and tables.

## Consequences

- `ommascore verdict --format html` gives the page.
- The next release publishes a new crate, which needs the temporary secret once ([RELEASING](../RELEASING.md)).
- Ommascan has to move its page to `SHELL` before the frame really exists once.
