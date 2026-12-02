# Effects and screens

Everything here is presentation: effects are drawn over the finished frame and never
change the game, its timing or the Jstris handling. The one exception is READY / GO,
which is Jstris's own start delay (see below).

| Combo | Solo | Versus |
| --- | --- | --- |
| ![combo](media/combo.gif) | ![solo](media/solo.gif) | ![versus](media/versus.gif) |

| Menu | Pages | A room with bots |
| --- | --- | --- |
| ![menu](media/menu.gif) | ![pages](media/pages.gif) | ![bots](media/bots.gif) |

`cargo run --release --example fx_demo` plays the in-game effects on a scripted board
(add `calm` or `off` to compare levels).

## Settings

| Setting | Values | What it does |
| --- | --- | --- |
| Effects | Full (default), Calm, Off | Calm keeps colour changes but nothing shakes, flies, blinks or slides. Off draws no effect at all. |
| Shake (%) | 0 to 200, default 100 | Scales how far the board moves. 0 keeps it still. |
| READY / GO | On (default), Off | The 1.8 s start caption in solo modes. Multiplayer rounds always use it, so every player starts together. |

## When the board moves

The board only moves sideways, never up or down, and only for moments that matter.
Ordinary placements leave it exactly where it is, because that is where the next
piece is being aimed. The HUD beside the board never moves.

| Moment | Movement at Shake 100 | Lasts |
| --- | --- | --- |
| Hard drop, single, double, triple | none | - |
| Clear inside a combo of x2 or more | one column out and back; sides alternate as the combo climbs | 40 ms |
| Clear inside a combo of x7 or more | two columns out and back | 40 ms |
| Quad, T-spin clear | one column right, then left | 80 ms |
| Perfect clear, 4 or more garbage lines entering | two columns, dying away | 160 ms |
| Fewer than 4 garbage lines entering | one column right, then left | 80 ms |

## Combos

| Combo | What you see (Full) | Calm |
| --- | --- | --- |
| x1 | The usual text line | Same |
| x2 and up | A block-digit counter beside the board that flashes white and throws sparks each time it grows; cleared rows flash in the combo's colour; the board punches sideways | Counter and colour only |
| x3 and up | The board frame burns, hotter as the combo climbs | Frame in the combo's colour |
| x5 and up | Embers rise along the walls | - |
| Broken | The counter bursts into pieces | Counter disappears |

The counter is gold up to x3, orange to x5, red to x7, magenta beyond, and cycles
through all of them from x10.

## Other in-game effects

| Trigger | Full | Calm |
| --- | --- | --- |
| Piece locks | The piece flashes white for 0.16 s | Same |
| Hard drop of 2 rows or more | A streak fades above the piece | Flash only |
| Line clear | Rows flash white and throw sparks | Rows glow and fade |
| Clear text (Quad, T-Spin, B2B) | Pops in letter-spaced and white, fades after 2 s | Flashes, then fades |
| Incoming attack | The red bar flashes; lines past their 500 ms delay blink brighter | Brighter, not blinking |
| Stack within 5 rows of the top | The frame pulses red | Steady red |
| Back-to-back chain | The frame turns gold, then orange with a glint running around it, then red-hot from x4 | Colour only |
| Top-out | The stack turns grey from the floor up before the score screen | Grey at once |
| Win (40 lines, cheese, time up, last one standing) | Confetti and a green-gold frame | Frame only |
| Versus: your attack lands | The target's slot flashes red | Same |
| Versus: someone is knocked out | Their place slams in inverted; `K.O.!` when it was your target | Same |
| Screen change | The old screen crumbles away over 0.3 s | Instant |

## Cost

Measured on the release build through a pseudo-terminal (80x24, macOS):

| | Off | Calm | Full |
| --- | --- | --- | --- |
| Key press to the placed piece on screen (median of 12 hard drops) | 0.2 ms | 0.2 ms | 0.3 ms |
| Bytes sent to the terminal in the 0.3 s after a hard drop | 2.4 KB | 2.6 KB | 4.0 KB |
| Peak output during a x9 combo at 2.2 pieces per second (`fx_demo`) | 11 KB/s | 19 KB/s | 60 to 80 KB/s |

Fades step through three or four shades instead of changing every frame, sparks move
30 times a second, and the fire flickers 8 times a second in five shades, so most
cells keep their colour from one frame to the next. Movement is by whole character
cells, which is coarser than a pixel-based game.

## Sound and music

| When | What you hear |
| --- | --- |
| The highlight moves in a menu | A soft tick |
| A page opens or closes | A two-note chime |
| Menu pages | The menu music, an original 8-bar loop at 112 bpm |
| A game, solo or multiplayer | The game music, an original loop at 126 bpm. It starts over with each game and is silent on pause and result screens |
| The stack passes 8 rows, or garbage is waiting | The game music speeds up in steps of 2%, to 10% at most (18 rows, or 8 waiting lines) |

Sound, menu music and game music each have a volume in Settings; 0 turns one off. Files in
`~/.config/tetris-io/music/` (menus) and `~/.config/tetris-io/music/game/` (games) replace
the built-in music.

## READY / GO

From Jstris `Game.startReadyGo`: READY, GO after 900 ms, play after 1800 ms. The
piece stays hidden, the clock reads 0 and nothing reaches the game until then. Keys
are still tracked, so a direction held through the caption is already charged when
play starts. Pausing during the caption freezes it.

## Screens

Every screen shares one look: a coloured header slab with a block-letter code, rows as
slabs, and a footer bar with the keys. Each menu entry keeps its colour on the page it
opens and, for game modes, on the clock and mode tag during play.

| Screen | What it shows |
| --- | --- |
| Menu | Slabs grouped SOLO / MULTI / MORE; the selected one opens to three rows with a description that types itself |
| Settings | Two columns (handling, sound, look on the left; keys on the right), bars for the three volumes and shake, the selected value between arrows |
| High scores | Gold, silver and bronze rows; scores count up |
| Name popup | Before hosting or joining: a field for the name others will see, over the menu. `Enter` waits until it is not empty |
| Join | An address field, the error if any, and example addresses |
| Version popup | Over the join page when the room runs another version: which version it runs and the commands that update yours |
| Lobby | Players in their colours with host star and wins; how to invite (LAN address, tunnel command); a status line that says what happens next. The host's footer shows the bot keys: `B` add, `←` `→` speed, `X` remove. Under the invite panel, the chat: who joined, who left and what was said; watchers are counted apart and tagged |
| Watching | For a watcher or someone who joined mid-round: every contestant's board, how many still play, and why you are not playing |
| Chat row | In a round, the bottom row: the newest line for six seconds, or the field while you type |
| Practice browser | Searchable list of 60 drills across 7 categories (`OPENERS`, `METHODS`, `MID-GAME`, `STACKING`, `PERFECT CLEARS`, `SRS`, `MISC`), with a live filter bar and a detail panel on the right |
| Practice | The game with a goal panel where the live stats go: the goal (with step progress on chains), two lines on how, drill time, solved, streak, best streak and misses. `H` (or two misses) outlines the answer in gold in the field. See [PRACTICE.md](PRACTICE.md) |
| Save score | The score in block digits and the name field |
| Game | A heavy board frame, HOLD / NEXT tabs, the clock in the mode's colour; the footer names the restart key you bound |
| Pause, game over, round results | The dimmed game behind a panel with a coloured title bar |

With Effects on Full, page rows slide in and the header wipes in; on wide terminals dim
tetrominoes drift down the margins. Calm and Off draw the same pages standing still.
