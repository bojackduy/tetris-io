#!/usr/bin/env bash
# Releases a version: sets it in Cargo.toml, commits, tags and pushes. The
# Release workflow then builds the binaries and publishes the GitHub release,
# the crate and the npm packages.
#
# usage: scripts/release.sh 0.3.2
set -euo pipefail

die() {
  echo "release: $*" >&2
  exit 1
}

version=${1:-}
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || die "usage: scripts/release.sh <version>, e.g. 0.3.2"
cd "$(dirname "$0")/.."
[[ $(git branch --show-current) == main ]] || die "switch to main first"
[[ -z $(git status --porcelain) ]] || die "commit or stash your changes first"
git pull --quiet --ff-only
if git rev-parse --quiet --verify "refs/tags/v$version" > /dev/null; then
  die "v$version already exists"
fi

# The package version is the first `version = "..."` line of Cargo.toml.
awk -v v="$version" '!done && /^version = "/ { $0 = "version = \"" v "\""; done = 1 } 1' \
  Cargo.toml > Cargo.toml.new
mv Cargo.toml.new Cargo.toml
git diff --quiet Cargo.toml && die "Cargo.toml is already at $version"

git commit --quiet --all --message "chore(release): v$version"
git tag "v$version"
git push --quiet --atomic origin main "v$version"
echo "Pushed v$version. The Release workflow is publishing it:"
echo "  https://github.com/bojackduy/tetris-io/actions/workflows/release.yml"
