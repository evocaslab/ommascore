# Docs

| Where | What |
| --- | --- |
| [usage.md](usage.md) | the policy, output forms, importers, bindings and badge, after the Quick start |
| [rule-shape.md](rule-shape.md) | how a checker names, documents, skips and reports its rules |
| [checkers.md](checkers.md) | which public checkers emit `check-result/1`, and why not the others |
| [backlog/](backlog/README.md) | where to report a bug or ask for a feature |
| [CHORES.md](CHORES.md) | recurring work: git cleanup, backlog review, upgrades (`just docs-chores`) |
| [RELEASING.md](RELEASING.md) | how a release is cut, and the first upload of a new crate |
| [runbook.md](runbook.md) | how to run, check and restart a service (stub) |
| [incidents/](incidents/README.md) | post-incident notes |
| [changelog/](changelog/README.md) | what landed, one file per landed branch |
| [decisions/](decisions/README.md) | decisions and their reasons |
| [research/](research/261224-docker-checks-records.md) | measurements behind the method |
| [shared rules fit](research/261224-shared-rules-fit.md) | which code of two checkers `ommascore-rules` replaces |
| [study plan: verdict and trouble](research/261225-verdict-and-trouble-plan.md) | a registered study; its script is `scripts/research/verdict_trouble.py --help` |
| [study result: verdict and trouble](research/261225-verdict-and-trouble-result.md) | a `strict@2` reject: inconclusive; health among red PRs: adds nothing |
| Maintainer questions | GitHub issues with the label `maintainer-question` (`just docs-questions`) |
| Manual actions | GitHub issues with the label `manual-action` (`just docs-actions`) |

General practices are kept outside this repo. The one for this folder is the shared practice
`docs-backlog-changelog.md`.
