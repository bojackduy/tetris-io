#!/usr/bin/env bash
# Builds the npm package from the release archives: one package that holds the
# binary of every platform under bin/<platform>-<cpu>/, and a launcher that
# runs the right one. (Until 0.3.6 each platform had a package of its own;
# that was six publishes, and six e-mails, per release.)
#
# usage: scripts/npm-packages.sh <version> <archives dir> <output dir>
set -euo pipefail

version=${1:?version}
dist=${2:?directory with the release archives}
out=${3:?output directory}
root=$(cd "$(dirname "$0")/.." && pwd)
homepage=https://bojackduy.github.io/tetris-io/

# folder (Node's process.platform-process.arch), release archive
platforms=(
  "linux-x64    tetris-io-linux-x86_64.tar.gz"
  "linux-arm64  tetris-io-linux-aarch64.tar.gz"
  "darwin-x64   tetris-io-osx-x86_64.tar.gz"
  "darwin-arm64 tetris-io-osx-aarch64.tar.gz"
  "win32-x64    tetris-io-windows-x86_64.zip"
)

rm -rf "$out/tetris-io"
for row in "${platforms[@]}"; do
  read -r folder archive <<< "$row"
  dir="$out/tetris-io/bin/$folder"
  mkdir -p "$dir"
  if [[ $archive == *.zip ]]; then
    unzip -qo "$dist/$archive" -d "$dir"
    test -f "$dir/tetris-io.exe"
  else
    tar -xzf "$dist/$archive" -C "$dir"
    chmod 755 "$dir/tetris-io"
  fi
  # Each archive carries a LICENSE beside the binary; the package has one at the top.
  rm -f "$dir/LICENSE"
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
  "license": "AGPL-3.0-or-later"
}
JSON
