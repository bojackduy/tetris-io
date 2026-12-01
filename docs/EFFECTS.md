# Effects

Everything here is presentation: effects are drawn over the finished frame and never
change the game, its timing or the Jstris handling. The one exception is READY / GO,
which is Jstris's own start delay (see below).

| Menu | Solo | Versus |
| --- | --- | --- |
| ![menu](media/menu.gif) | ![solo](media/solo.gif) | ![versus](media/versus.gif) |

## Settings

| Setting | Values | What it does |
| --- | --- | --- |
| Effects | Full (default), Calm, Off | Calm keeps colour changes but nothing shakes, flies, blinks or slides. Off draws no effect at all. |
| Shake (%) | 0 to 200, default 100 | Scales how far the board moves. At 100 a line clear or a long hard drop moves it one row and a 4-line garbage hit swings it two columns. 0 keeps it still. |
| READY / GO | On (default), Off | The 1.8 s start caption in solo modes. Multiplayer rounds always use it, so every player starts together. |

## In the game

| Trigger | Full | Calm |
| --- | --- | --- |
| Piece locks | The piece flashes white for 0.16 s | Same |
| Hard drop of 3 rows or more | The board dips one row and springs back; a streak fades above the piece | Flash only |
| Line clear | Rows flash white, sparks fly, the board dips; 3 or more lines (or a perfect clear) also shake it sideways | Rows glow and fade |
| Clear text (Quad, T-Spin, B2B, Combo) | Pops in letter-spaced and white, fades after 2 s | Flashes, then fades |
| Garbage enters the field | The board shakes sideways, further for 4 lines or more | Nothing moves |
| Incoming attack | The red bar flashes; lines past their 500 ms delay blink brighter | Brighter, not blinking |
| Stack within 5 rows of the top | The border pulses red | Steady red |
| Back-to-back chain | The border turns gold, then orange with a glint running around it, then red-hot from x4 | Colour only |
| Top-out | The stack turns grey from the floor up before the score screen | Grey at once |
| Win (40 lines, cheese, time up, last one standing) | Confetti and a green-gold border | Border only |
| Versus: your attack lands | The target's slot flashes red | Same |
| Versus: someone is knocked out | Their place slams in inverted; `K.O.!` when it was your target | Same |
| Screen change | The old screen crumbles away over 0.3 s | Instant |

On a 24-row terminal the spare row is above the playfield, so the board jolts up
instead of dipping; with no spare row it stays level. Movement is by whole character
cells, which is coarser than a pixel-based game.

## READY / GO

From Jstris `Game.startReadyGo`: READY, GO after 900 ms, play after 1800 ms. The
piece stays hidden, the clock reads 0 and nothing reaches the game until then. Keys
are still tracked, so a direction held through the caption is already charged when
play starts. Pausing during the caption freezes it.

## Menu

Entries are slabs anchored to the right, grouped SOLO / MULTI / MORE. The selected
slab opens to three rows with its block-letter code, a description that types
itself, and how to use it; the footer repeats the description with the keys. With
Effects on Full the slabs slide in one after another, the selected one slides out,
the logo gets a moving shine, dim tetrominoes drift through the empty space, and
Enter flashes the slab before the next screen dissolves in.
