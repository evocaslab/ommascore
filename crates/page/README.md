<img alt="ommascore" src="https://raw.githubusercontent.com/evocaslab/ommascore/main/brand/generated/banner.svg" width="96">

# ommascore-page

Records and a policy in, one HTML page for a person out: `page(&records, &policy, "2026-12-06")`. On the command line:
`ommascore verdict --format html results.jsonl > report.html`.

## What the first screen says

1. What was checked, and "Accepted", "Accepted, but not everything was checked" or "Not accepted".
2. Why: one sentence for each rule of the policy that fails.
3. What to do next: the checks of the minimal fix, or that a required check sent nothing.
4. Four counts that never mix: with a problem, without an answer, set aside by an exception, passed.

Below it: the cards to do, other problems, checks without an answer. Folded: exceptions, passes, notes, areas, the rules
with their exact numbers. `unknown` and `error` are "no answer" everywhere, also in the counts when they are to be fixed.

## What reports share

| Shared, here once | Stays with each report |
| --- | --- |
| `SHELL` (`templates/shell.html`): the rule against scripts and requests, colours for light and dark, phone and print layout, empty blocks | its blocks: what the first screen says about its own result |
| `PARTS` (`templates/parts.html`): a foreign text, the card of one record | its own tables, charts and filters |
| the order: result, why, next step, no answer, the rest | its texts, brand and theme |

The templates use only what Jinja2 and minijinja both read, so a Python tool can use the same files.

## Safety

A text of a checked project is data. The engine escapes every value and no template marks one safe, `<bdi>` keeps its
writing direction inside it, only an `https://` address becomes a link, and the page forbids scripts and requests by its
own content security policy. The page has no script, so every word is in the file.

## Wording

`texts/en.json` holds every sentence. Another language is another file with the same keys.

## Samples

`samples/` holds pages of golden cases: `rejected.html` (report 11), `accepted.html` (report 04), `accepted-open.html`
(case 43). They were rendered from these templates with Jinja2.
