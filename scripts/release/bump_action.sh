#!/usr/bin/env bash
# Set the GitHub Action's default release to the workspace version (release-cut.toml `after-bump`).
# Usage: scripts/release/bump_action.sh, from the repository root.
# tests/test_action.py holds action.yml and Cargo.toml to one version, so a release commit must change both.
set -euo pipefail

version="$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)"
if [[ -z "${version}" ]]; then
  echo "no version in Cargo.toml" >&2
  exit 1
fi
# The default of the `version` input only: the one `default:` that is a release tag.
sed -E "s/^(    default: )v[0-9]+\.[0-9]+\.[0-9]+$/\1v${version}/" action.yml >action.yml.new
if ! grep -qx "    default: v${version}" action.yml.new; then
  rm action.yml.new
  echo "action.yml has no release default to set" >&2
  exit 1
fi
# Keep the file's mode: write into it instead of moving the new one over it.
cat action.yml.new >action.yml
rm action.yml.new
