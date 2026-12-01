# tetris-io

Tetris in your terminal, tuned to feel like Jstris: accurate handling, four solo modes, and
multiplayer rooms for up to 12 players. Written in Rust with [Ratatui](https://ratatui.rs/).

**[bojackduy.github.io/tetris-io](https://bojackduy.github.io/tetris-io/)**

## Install

```bash
npx @bojackduy/tetris-io                 # try it without installing
npm install -g @bojackduy/tetris-io      # or install it, then run: tetris-io
cargo install tetris-io                  # or build it with Rust
```

Or download a binary for macOS, Linux or Windows from the
[releases page](https://github.com/bojackduy/tetris-io/releases/latest).

`tetris-io --version` prints the installed version.

It plays best in a terminal that reports key releases: Ghostty, kitty, or WezTerm with the
kitty keyboard protocol on. Other terminals fall back to the system key repeat.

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
- **Bots**: in a hosted room, press `B` to add a computer player (four speeds), alone or with friends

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
| R (or F4) | Restart |
| Q | Quit to menu |

In menus the arrow keys move and adjust, and so do vim's `h` `j` `k` `l`. Moving the
highlight ticks and opening a page chimes, at the Sound volume from Settings.

## Music

Two original built-in loops: a calm one on the menus and a driving one (126 bpm) during a
game, solo or multiplayer. The game music speeds up by as much as 10% as your stack climbs
past 8 rows or garbage is waiting, and starts over with each game. Settings → Menu music
and Game music set the volumes (0 turns one off).

To hear your own music instead, put `.mp3`, `.ogg` or `.wav` files in
`~/.config/tetris-io/music/` for the menus and `~/.config/tetris-io/music/game/` for games
(`%APPDATA%\tetris-io\music\` on Windows). They play in name order, then repeat. The
game ships no third-party music.

Keys can be rebound in Settings.

If holding a direction feels different from Jstris (auto-repeat starts late, or the piece
slides on after you let go), run `python3 scripts/keytest.py` in the terminal you play in.
It compares how long your taps look in the terminal and in your browser, which shows
whether the terminal delivers key presses or releases late, and by how many milliseconds.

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

### Guard rails

- `tests/architecture.rs` fails when `domain` or `application` reaches outwards (terminal,
  sound, files, threads, network) or an adapter reaches into `app`.
- `clippy.toml` bans the rodio calls that wait for the audio thread; one of them froze a
  test for 20 minutes and would have frozen the game at the start of a round.
- `tests/terminal_gone.rs` starts the real game in a pseudo-terminal, makes the terminal
  vanish, and requires the game to exit. Before `adapters/terminal_watch.rs` it stayed
  alive at 100% of a core.
- Every CI job has a time limit, so a hang fails in minutes.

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

## License

Copyright (C) 2026 Duyyy123

tetris-io is free software: you can redistribute it and/or modify it under the terms of the
GNU Affero General Public License as published by the Free Software Foundation, either
version 3 of the License, or (at your option) any later version. It comes with no warranty.
The full text is in [LICENSE](LICENSE).

Versions up to 0.3.2 were released under the MIT license. The bundled sounds have their own
terms: see [assets/audio/README.md](assets/audio/README.md).
