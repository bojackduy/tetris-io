#!/usr/bin/env node
// Runs the binary for this machine. All of them ship in this one package,
// under bin/<platform>-<cpu>/.
const { spawnSync } = require('node:child_process');
const fs = require('node:fs');
const path = require('node:path');

const SUPPORTED = ['linux-x64', 'linux-arm64', 'darwin-x64', 'darwin-arm64', 'win32-x64'];

let target = `${process.platform}-${process.arch}`;
// Windows on ARM runs x64 programs.
if (target === 'win32-arm64') target = 'win32-x64';

if (!SUPPORTED.includes(target)) {
  console.error(`tetris-io has no binary for ${process.platform} ${process.arch}.`);
  console.error(`Supported: ${SUPPORTED.join(', ')}. With Rust installed: cargo install tetris-io`);
  process.exit(1);
}

const name = process.platform === 'win32' ? 'tetris-io.exe' : 'tetris-io';
const binary = path.join(__dirname, target, name);

if (!fs.existsSync(binary)) {
  console.error(`The tetris-io binary is missing (${binary}). Reinstall: npm install -g @bojackduy/tetris-io`);
  process.exit(1);
}

const run = () => spawnSync(binary, process.argv.slice(2), { stdio: 'inherit' });
let result = run();
// An installer that dropped the executable bit: put it back once and retry.
if (result.error && result.error.code === 'EACCES') {
  try {
    fs.chmodSync(binary, 0o755);
    result = run();
  } catch {
    // Reported below.
  }
}
if (result.error) {
  console.error(`Could not start tetris-io: ${result.error.message}`);
  process.exit(1);
}
// A game ended by a signal (Ctrl+C in some terminals) has no exit code.
process.exit(result.status ?? 1);
