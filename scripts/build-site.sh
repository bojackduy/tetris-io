#!/usr/bin/env bash
# Builds the landing page into <output dir>: the files of site/, the demo
# recordings from docs/media, and the version from Cargo.toml.
#
# usage: scripts/build-site.sh <output dir>
set -euo pipefail

out=${1:?output directory}
cd "$(dirname "$0")/.."
version="$(grep -m1 '^version = "' Cargo.toml | cut -d'"' -f2)"

rm -rf "$out"
mkdir -p "$out/media"
cp -R site/. "$out/"
cp docs/media/combo.gif docs/media/versus.gif "$out/media/"
sed "s/__VERSION__/${version}/g" site/index.html > "$out/index.html"
echo "Built the landing page for v${version} in ${out}"
