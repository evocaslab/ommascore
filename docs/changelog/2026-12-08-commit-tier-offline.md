# chore/commit-tier-offline

- What changed: `pre-commit-update` runs at the `manual` stage only, so a commit no longer goes online or rewrites
  `.pre-commit-config.yaml`. New `dev-flow.toml`: kind `library`, and `repos-prepare` also compiles the workspace, so
  a first commit in a new worktree finds a built `target/`.
- Tests: `repos-prepare` in the new worktree, then a commit with the network cut off (`bwrap --unshare-net`).
- Skipped: `offline = true` stays off (`cargo deny` needs the network for its advisory database).
