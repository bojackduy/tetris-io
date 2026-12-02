# tetris-io

**Tetris in your terminal, tuned to feel like Jstris.** Four solo modes, rooms for up to
12 players, and bots to play against.

[![npm](https://img.shields.io/npm/v/@bojackduy/tetris-io?label=npm)](https://www.npmjs.com/package/@bojackduy/tetris-io)
[![crates.io](https://img.shields.io/crates/v/tetris-io)](https://crates.io/crates/tetris-io)
[![CI](https://github.com/bojackduy/tetris-io/actions/workflows/ci.yml/badge.svg)](https://github.com/bojackduy/tetris-io/actions/workflows/ci.yml)
[![license](https://img.shields.io/badge/license-AGPL--3.0--or--later-blue)](LICENSE)

![A combo climbing to x9: the counter grows and the board frame catches fire](docs/media/combo.gif)

## Play

```bash
npx @bojackduy/tetris-io              # try it now
npm install -g @bojackduy/tetris-io   # or install it, then run: tetris-io
cargo install tetris-io               # or build it with Rust
```

Binaries for macOS, Linux and Windows are on the
[releases page](https://github.com/bojackduy/tetris-io/releases/latest). The website is
[bojackduy.github.io/tetris-io](https://bojackduy.github.io/tetris-io/).

> It plays best in a terminal that reports key releases: Ghostty, kitty, or WezTerm with
> the kitty keyboard protocol on. Other terminals fall back to the system key repeat and
> the game says `LEGACY INPUT`.

## What you get

| | |
| --- | --- |
| **Solo** | Endless, Blitz, 40 Lines, Cheese Race |
| **Practice** | Searchable catalog of 60 modern Tetris drills across 7 categories (Openers, Methods, Mid-Game, Stacking, Perfect Clears, SRS, Misc) |
| **Multiplayer** | Rooms for 2 to 12 players on your network or through a tunnel URL, with Jstris's garbage rules, chat, and watching |
| **Bots** | Press `B` in a room you host to add a computer player, at one of four speeds |
| **Handling** | Jstris's DAS 133 ms and ARR 10 ms, measured against the real site; every game key can be rebound |
| **Rules** | 7-bag, hold, five next pieces, kicks with 180° rotation, T-spins, back-to-back, combos, perfect clears |
| **Look** | Combo fire, sparks and short board shakes, at Full, Calm or Off |
| **Sound** | Effects, menu music and faster in-game music; or your own music files |

| A room with two bots | The menu |
| --- | --- |
| ![Naming yourself, adding two bots in the lobby and starting a round](docs/media/bots.gif) | ![Walking through the menu and opening Settings](docs/media/menu.gif) |

| Practice |
| --- |
| ![Missing a T-spin double twice, getting the answer outlined, then spinning it in](docs/media/practice.gif) |

## Keys

| In a game | Key | In menus | Key |
| --- | --- | --- | --- |
| Move | `←` `→` | Move | `↑` `↓` or `j` `k` |
| Soft drop | `↓` | Adjust a value | `←` `→` or `h` `l`, or type the number |
| Hard drop | `Space` | Select | `Enter` |
| Rotate right, left, 180° | `↑`, `Z`, `A` | Back | `Esc` |
| Hold | `C` | Quit | `Q` |
| Pause | `P` or `Esc` | | |
| Restart | `R` | | |
| Back to the menu | `Q` | | |

Game keys are changed in Settings. In a room: `T` chats (`Enter` too during a round) and
`S` switches between playing and watching. The host also has `B` to add a bot, `←` `→`
for its speed, `X` to remove the last one and `Enter` to start the round. In Practice:
`H` toggles the outline hint, `R` retries the drill, and `Tab` skips it.

## More

| | |
| --- | --- |
| [docs/PRACTICE.md](docs/PRACTICE.md) | The drills: what each pack trains and how they are made |
| [docs/MULTIPLAYER.md](docs/MULTIPLAYER.md) | Hosting, joining over the internet, bots, and the wire protocol |
| [docs/EFFECTS.md](docs/EFFECTS.md) | Every effect and screen, with recordings |
| [docs/JSTRIS_PARITY.md](docs/JSTRIS_PARITY.md) | How closely it follows Jstris, with the measurements |
| [assets/audio/README.md](assets/audio/README.md) | Where the sounds and music come from |

<details>
<summary><b>Use your own music</b></summary>

Put `.mp3`, `.ogg` or `.wav` files in `~/.config/tetris-io/music/` for the menus and in
`~/.config/tetris-io/music/game/` for games (`%APPDATA%\tetris-io\music\` on Windows).
They play in name order, then repeat, in place of the built-in music. Settings has a
volume for each; 0 turns it off. The game ships no third-party music.

</details>

<details>
<summary><b>Holding a key feels different from Jstris</b></summary>

The game counts a hold exactly as Jstris does, so a difference comes from the terminal:
how late it passes on a key, or how late it draws the frame.

- Run `python3 scripts/keytest.py` (in this repository) in the terminal you play in. It
  compares how long your taps last in the terminal and in your browser, which shows
  whether key presses or releases arrive late, and by how many milliseconds.
- If auto-repeat seems to start late, lower DAS in Settings by 10 to 20 ms.
- Set Settings → Jstris screen to your monitor's refresh rate: Jstris repeats once per
  frame, so its speed depends on it.

</details>

<details>
<summary><b>For developers</b></summary>

```bash
cargo run --release     # play
cargo test              # 190+ tests, including real rounds over sockets
cargo clippy --all-targets -- -D warnings
```

```mermaid
flowchart LR
  app["<b>app</b><br/>main loop, wiring, bots' threads"]
  adapters["<b>adapters</b><br/>terminal, sound, storage, network"]
  application["<b>application</b><br/>screens, menus, the bot's choice"]
  domain["<b>domain</b><br/>board, pieces, rules, garbage"]
  app --> adapters --> application --> domain
  app --> application
  adapters --> domain
  app --> domain
```

`scripts/harness.py` drives the real binary through a pseudo-terminal (keys in, screen
out) for end-to-end checks and for recording the GIFs.

Dependencies only point inwards, and four guard rails keep it that way:

| Guard | What it stops |
| --- | --- |
| `tests/architecture.rs` | `domain` or `application` touching the terminal, sound, files, threads or network |
| `clippy.toml` | The rodio calls that wait for the audio thread (one froze a test for 20 minutes) |
| `tests/terminal_gone.rs` | The game staying alive at 100% CPU after its terminal vanishes |
| Time limits on CI jobs | A hang that would otherwise run for hours |

Releasing is one command: `scripts/release.sh 0.3.8` sets the version in `Cargo.toml`,
commits, tags and pushes. The Release workflow then builds five binaries, creates the
GitHub release and publishes to crates.io and npm. Run that workflow by hand on a branch
to rehearse it without publishing.

Built with Rust 2024, [Ratatui](https://ratatui.rs/) and crossterm, rodio, rusqlite,
tungstenite and rustls.

</details>

## License

Copyright (C) 2026 Duyyy123. Free software under the
[GNU Affero General Public License](LICENSE), version 3 or later, with no warranty.
Versions up to 0.3.2 were released under the MIT license. The bundled sounds have their
own terms: see [assets/audio/README.md](assets/audio/README.md).

tetris-io is a fan-made game. Tetris is a registered trademark of The Tetris Company;
this project is not affiliated with or endorsed by The Tetris Company or by Jstris.
