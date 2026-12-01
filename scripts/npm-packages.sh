#!/usr/bin/env bash
# Builds the npm packages from the release archives: one package per platform
# holding the binary, and the main package whose launcher runs the right one.
#
# usage: scripts/npm-packages.sh <version> <archives dir> <output dir>
set -euo pipefail

version=${1:?version}
dist=${2:?directory with the release archives}
out=${3:?output directory}
root=$(cd "$(dirname "$0")/.." && pwd)
homepage=https://bojackduy.github.io/tetris-io/

# package suffix, npm os, npm cpu, release archive
platforms=(
  "linux-x64    linux  x64   tetris-io-linux-x86_64.tar.gz"
  "linux-arm64  linux  arm64 tetris-io-linux-aarch64.tar.gz"
  "darwin-x64   darwin x64   tetris-io-osx-x86_64.tar.gz"
  "darwin-arm64 darwin arm64 tetris-io-osx-aarch64.tar.gz"
  "win32-x64    win32  x64   tetris-io-windows-x86_64.zip"
)

dependencies=""
for row in "${platforms[@]}"; do
  read -r suffix os cpu archive <<< "$row"
  dir="$out/tetris-io-$suffix"
  mkdir -p "$dir/bin"
  if [[ $archive == *.zip ]]; then
    unzip -qo "$dist/$archive" -d "$dir/bin"
    binary=tetris-io.exe
  else
    tar -xzf "$dist/$archive" -C "$dir/bin"
    binary=tetris-io
    chmod +x "$dir/bin/$binary"
  fi
  # The archive carries a LICENSE beside the binary; in the package it sits at the top.
  rm -f "$dir/bin/LICENSE"
  cp "$root/LICENSE" "$dir/LICENSE"
  # npm shows a package without a README as empty.
  printf '# @bojackduy/tetris-io-%s\n\nThe %s %s binary of [tetris-io](%s), Tetris for the terminal.\nInstall the main package instead: `npm install -g @bojackduy/tetris-io`.\n' \
    "$suffix" "$os" "$cpu" "$homepage" > "$dir/README.md"
  cat > "$dir/package.json" << JSON
{
  "name": "@bojackduy/tetris-io-$suffix",
  "version": "$version",
  "description": "Platform binary for tetris-io, the terminal Tetris game. Install @bojackduy/tetris-io instead.",
  "license": "AGPL-3.0-or-later",
  "homepage": "$homepage",
  "repository": {
    "type": "git",
    "url": "git+https://github.com/bojackduy/tetris-io.git"
  },
  "os": ["$os"],
  "cpu": ["$cpu"],
  "bin": {
    "tetris-io": "bin/$binary"
  }
}
JSON
  dependencies+="${dependencies:+,
}    \"@bojackduy/tetris-io-$suffix\": \"$version\""
done

mkdir -p "$out/tetris-io/bin"
cp "$root/npm/launcher.js" "$out/tetris-io/bin/tetris-io.js"
chmod +x "$out/tetris-io/bin/tetris-io.js"
# The repository README, with its relative links and images made absolute so
# they work on npmjs.com.
sed -E \
  -e 's#\]\((docs/media/[^)]*)\)#](https://raw.githubusercontent.com/bojackduy/tetris-io/main/\1)#g' \
  -e 's#\]\(((docs|assets)/[^)]*|LICENSE)\)#](https://github.com/bojackduy/tetris-io/blob/main/\1)#g' \
  "$root/README.md" > "$out/tetris-io/README.md"
cp "$root/LICENSE" "$out/tetris-io/LICENSE"
cat > "$out/tetris-io/package.json" << JSON
{
  "name": "@bojackduy/tetris-io",
  "version": "$version",
  "description": "Tetris in your terminal: Jstris-accurate handling, four solo modes, and multiplayer rooms for up to 12 players.",
  "homepage": "$homepage",
  "bugs": "https://github.com/bojackduy/tetris-io/issues",
  "bin": {
    "tetris-io": "bin/tetris-io.js"
  },
  "repository": {
    "type": "git",
    "url": "git+https://github.com/bojackduy/tetris-io.git"
  },
  "keywords": ["tetris", "terminal", "tui", "cli", "game", "jstris", "multiplayer", "terminal-game", "rust", "ratatui"],
  "license": "AGPL-3.0-or-later",
  "optionalDependencies": {
$dependencies
  }
}
JSON
