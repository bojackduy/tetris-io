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
  cat > "$dir/package.json" << JSON
{
  "name": "@bojackduy/tetris-io-$suffix",
  "version": "$version",
  "description": "Platform binary for tetris-io",
  "license": "MIT",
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
cat > "$out/tetris-io/package.json" << JSON
{
  "name": "@bojackduy/tetris-io",
  "version": "$version",
  "description": "Terminal-based Tetris game",
  "bin": {
    "tetris-io": "bin/tetris-io.js"
  },
  "repository": {
    "type": "git",
    "url": "git+https://github.com/bojackduy/tetris-io.git"
  },
  "keywords": ["tetris", "game", "cli"],
  "license": "MIT",
  "optionalDependencies": {
$dependencies
  }
}
JSON
