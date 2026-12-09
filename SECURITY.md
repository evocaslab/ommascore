# Security

## Supported versions

Only the latest tag gets fixes.

## Reporting a problem

Report it privately: on the repository page, open "Security" and choose "Report a vulnerability". Do not open a public
issue for a security problem. Say what you did, what happened and the version (`ommascore --version`).

A wrong verdict counts: an input that is accepted when the policy says reject is a security problem.

## What the code does

- `ommascore-core` does no IO, reads no clock and opens no network connection.
- The `ommascore` command reads the files named on its command line (or standard input) and writes to standard output
  and standard error.
- Dependencies are checked with `cargo deny` (advisories, licences, bans, sources) in the gate.
