#!/usr/bin/env node
const { spawnSync } = require('node:child_process');
const path = require('node:path');

const map = {
  'linux:x64': '@bojackduy/tetris-io-linux-x64',
  'linux:arm64': '@bojackduy/tetris-io-linux-arm64',
  'darwin:x64': '@bojackduy/tetris-io-darwin-x64',
  'darwin:arm64': '@bojackduy/tetris-io-darwin-arm64',
  'win32:x64': '@bojackduy/tetris-io-win32-x64'
};

const key = `${process.platform}:${process.arch}`;
const pkg = map[key];

if (!pkg) {
  console.error(`Unsupported platform: ${key}`);
  process.exit(1);
}

let pkgJson;
try {
  pkgJson = require.resolve(`${pkg}/package.json`);
} catch {
  console.error(`Missing platform package ${pkg}. Reinstall package.`);
  process.exit(1);
}

const binName = process.platform === 'win32' ? 'tetris-io.exe' : 'tetris-io';
const binPath = path.join(path.dirname(pkgJson), 'bin', binName);
const result = spawnSync(binPath, process.argv.slice(2), { stdio: 'inherit' });
process.exit(result.status ?? 1);
