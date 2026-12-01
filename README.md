# Tetris (Rust + Ratatui)

A terminal-based Tetris game written in Rust using the [Ratatui](https://ratatui.rs/) library.

## Overview

A modern Tetris implementation with Jstris-style handling and rules: a deterministic core engine, a thin terminal UI, and multiplayer rooms.

## Demo

![A combo climbing to x9](docs/media/combo.gif)

![The menu](docs/media/menu.gif)

## Features

- **Classic Tetris gameplay** in the terminal
- **Modern mechanics**: SRS rotation, wall kicks, lock delay, move reset
- **Game modes**: Endless, Blitz, 40 Lines, Cheese Race
- **Multiplayer rooms** for 2-12 players over WebSocket, joinable by LAN address or through an HTTP tunnel URL, with Jstris garbage rules and live opponent boards ([docs/MULTIPLAYER.md](docs/MULTIPLAYER.md))
- **Deterministic 7-bag RNG** for fair piece distribution
- **Ghost piece** showing landing position
- **Hold queue** and **next piece preview** (5 pieces)
- **Scoring and attack**: combos, T-Spins, back-to-back, perfect clears
- **Keyboard controls** with DAS/ARR timing
- **Game feel**: combo counter with a burning board, line-clear flashes and sparks, short board shakes for big moments, READY / GO, and one visual style across every screen, with Full / Calm / Off levels ([docs/EFFECTS.md](docs/EFFECTS.md))

## Controls

| Key | Action |
|-----|--------|
| Left/Right | Move piece |
| Down | Soft drop |
| Space | Hard drop |
| Up | Rotate right |
| Z | Rotate left |
| A | Rotate 180 |
| C | Hold |
| P / Escape | Pause |
| F4 | Restart |
| Q | Quit to menu |

Keys can be rebound in Settings.

## Architecture

```
src/
├── domain/          # Pure deterministic game engine
│   ├── board.rs     # Board, line clears, garbage and solid rows
│   ├── piece.rs     # Piece shapes and rotations
│   ├── rules.rs     # Movement, kicks, lock delay, scoring, attack
│   ├── state.rs     # Game state
│   ├── garbage.rs   # Attack table and incoming-garbage queue
│   └── rng.rs       # Deterministic 7-bag randomizer
├── application/     # Game flow: screens, menu reducers, sessions
├── adapters/        # The outside world
│   ├── render.rs    # Ratatui rendering
│   ├── input.rs     # Crossterm input, DAS/ARR
│   ├── audio.rs     # Sound
│   ├── storage.rs   # SQLite settings and high scores
│   └── net/         # Multiplayer rooms over WebSocket
├── app/             # Runtime: main loop, config, multiplayer client
├── lib.rs
└── main.rs
```

## Building

```bash
cargo build --release
```

## Running

```bash
cargo run --release
```

## Built with

Rust 2024 edition, [Ratatui](https://ratatui.rs/) and crossterm for the terminal,
rodio for sound, rusqlite for settings and scores, tungstenite and rustls for
multiplayer. Exact versions are in `Cargo.toml`.

## Releasing

```bash
scripts/release.sh 0.3.2
```

That sets the version in `Cargo.toml`, commits, tags `v0.3.2` and pushes. The Release
workflow then builds the binaries for five platforms, creates the GitHub release, and
publishes to crates.io and npm. To rehearse without publishing, run the Release
workflow by hand on a branch.

## Design Philosophy

- **Core-first**: The game engine is pure and deterministic, making it easy to test and extend
- **UI-agnostic core**: The core logic knows nothing about rendering, enabling future frontends
