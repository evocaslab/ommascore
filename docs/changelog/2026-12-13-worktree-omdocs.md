# worktree-omdocs

- New workflow `scan`: the ommascan static scan on pushes to `main` and pull requests; skips with a notice while the
  hosted runner has no ommascan.
- The Pages workflow stays a draft (`.github/workflow-drafts/pages.yml`), now also publishing the record schema as a
  file. Switching Pages on is the maintainer's step (issue #14).
- The docs page from `main` gained a description, a referrer policy and a link to the security policy; the branch's
  placeholder page was dropped in its favour.
- Item `B-261210-ommascore-docs-site-and-bulwark` stays open: the site is not published and no scan result is recorded.
