# Releasing

A release is a `vX.Y.Z` tag on `main`, made by the maintainer with `just release <version> push` (what it checks:
[README](../README.md)). `.github/workflows/release.yml` then makes the GitHub release, uploads the attested binaries and
runs the job `publish`, which uploads the crates to crates.io by trusted publishing. No token is stored,
except for the first upload of a new crate (below).

`publish` treats each crate by what crates.io has:

| On crates.io | The job |
| --- | --- |
| this version | skips it |
| the crate, not this version | uploads it |
| no such crate | uploads it with the temporary secret; without the secret it uploads no crate at all and fails |
| no answer, or any other | fails |

It builds every package first, in a step without a token. When `publish` fails, use "Re-run failed jobs": what was
uploaded is skipped. "Re-run all jobs" stops at the job `release`, because the GitHub release exists.

## First upload of a new crate

Trusted publishing can only be added to a crate that exists, so the first upload needs a token. It runs in the job
`publish`, never from a laptop: the existing crates go first by trusted publishing (they refuse a token), then the new
ones with the token. Maintainer's steps:

1. Once: let only `v*` tags use the environment `crates-io`. Without this rule a workflow on any branch of this
   repository can name the environment and read the secret.

   ```bash
   gh api -X PUT repos/evocaslab/ommascore/environments/crates-io -F 'deployment_branch_policy[protected_branches]=false' -F 'deployment_branch_policy[custom_branch_policies]=true'
   ```

   ```bash
   gh api -X POST repos/evocaslab/ommascore/environments/crates-io/deployment-branch-policies -f name='v*' -f type=tag
   ```

2. On <https://crates.io/settings/tokens> create a token with only the scope `publish-new`, the crate pattern
   `ommascore*` and the shortest expiry.
3. Store it; the command asks for the value:

   ```bash
   gh secret set CARGO_REGISTRY_TOKEN --env crates-io -R evocaslab/ommascore
   ```

4. Have the release tagged (`just release <version> push`) and wait until the job `publish` is green.
5. Delete the secret, then revoke the token on the page of step 2:

   ```bash
   gh secret delete CARGO_REGISTRY_TOKEN --env crates-io -R evocaslab/ommascore
   ```

6. On the page of each new crate (<https://crates.io/crates/ommascore-rules/settings> and
   <https://crates.io/crates/ommascore-import/settings> for 0.4.0), Trusted Publishing, add a GitHub publisher:

| Field | Value |
| --- | --- |
| Repository owner | `evocaslab` |
| Repository name | `ommascore` |
| Workflow filename | `release.yml` |
| Environment | `crates-io` |

From then on the job uploads the crate without a token. A crate without this publisher makes the next release's upload
fail.

### Who can see the secret

- It is a secret of the environment `crates-io`: only a job that names the environment gets it, and only `publish` does.
- `release.yml` starts on a `v*` tag, never on a pull request. A pull request from a fork gets no secrets; one from a
  branch of this repository is kept out by the tag rule of step 1.
- One step has the value, "Upload the new crates". The plan step gets only whether it is set. Dependencies are built in
  an earlier step, so their build scripts are not given the token. They do run on the same machine: `Cargo.lock` and the
  7-day cooldown are what keeps a bad one out.
- GitHub masks the value in logs, and no step prints it. `tests/test_crates_plan.py` checks where the workflows name it.

A published version cannot be replaced: yank a bad one and release the next patch.
