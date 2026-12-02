# Multiplayer rooms

Rooms hold 2 to 12 players. Everyone plays their own board; the room carries attacks,
board snapshots and results. The design follows Jstris's live rooms. Jstris references
below are function names in the shipped `game.js` (`?id=d3c4920197a642c1286d`, read
2026-12-01 after deobfuscation); the Jstris server is closed, so only what the client
shows could be checked.

![Naming yourself, adding two bots in the lobby and starting a round](media/bots.gif)

## Playing

Host Room and Join Room both ask for your name first. There is no default name: the field
starts with the one you used last time, and `Enter` waits until it is not empty.

1. **Host:** `Host Room` opens a room on local port 7878 (another free port if it is
   taken) and puts you in the lobby. The lobby shows the LAN address to share.
2. **Join:** `Join Room`, then type the address:
   - `192.168.1.6:7878` for the same network;
   - an `http://` or `https://` URL when the host publishes the port through an HTTP
     tunnel, e.g. the URL printed by `ngrok http 7878` or
     `cloudflared tunnel --url http://localhost:7878`;
   - `ws://` / `wss://` URLs and a bare tunnel hostname (`abc.ngrok-free.app`) also work.
3. **Lobby:** `N` renames you (kept for next time), the host presses `Enter` to start a
   round, `Esc` leaves. The host leaving closes the room.
   The host can fill places with computer players: `B` adds a bot, `←` `→` pick its level
   first (Easy 0.5, Normal 1, Hard 1.8, Expert 3 pieces per second), `X` removes the last
   one. A bot joins through the room's socket like anyone else, so it follows the same
   garbage rules and shows up in the results. All levels choose placements the same way
   (see `src/application/bot.rs`); only the speed differs.
4. **Round:** last player standing wins. `Esc` leaves the room; a live round cannot be
   paused.
5. **Chat:** `T` opens a field for a message in the lobby, on the results and while you
   watch; during a round `Enter` opens it too (and `T`, unless you bound it to a game
   action). `Enter` sends, `Esc` cancels. While you type in a round your piece keeps
   falling. The lobby keeps the last lines, with who joined and left; in a round the
   newest line shows on the bottom row for six seconds.
6. **Watching:** `S` in the lobby switches you between playing and watching, from the
   next round on. A watcher sees every contestant's board instead of one of their own,
   is not dealt pieces, cannot be attacked and is in no result. Two players are still
   needed to start; watchers do not count. Someone who joins while a round is running
   watches it and plays the next one.

## Transport

WebSocket over HTTP/1.1, one connection per player to the host's port, so any HTTP
reverse proxy or tunnel that passes `Upgrade: websocket` works. `https`/`wss` uses
rustls with the bundled web roots. A plain HTTP request to the port (a browser opening
the tunnel URL) gets a short `200 text/plain` answer. Both sides ping every 20 s so
tunnels do not drop an idle lobby. Frames above 4 KiB are refused by the host.

The player who runs the room connects with a secret path only that process knows; no
other connection can become host, whatever order they arrive in.

Players must run the same protocol version: 4 since tetris-io 0.4.0 (chat and watching),
3 since 0.3.4 (rand 0.10 deals different pieces from the same seed). A joiner whose Set name carries
another `v` leaves the room at once and gets a Notice saying which version the room runs;
from then on the host sends it nothing else. A joiner whose Welcome carries another `v`
hangs up and shows a popup with the update commands.

## Messages

Text frames are JSON objects with a numeric type `t`. The ids and the two binary
layouts are Jstris's (`Live.handleResponse`, `Live.onMessage`, `Live.sendAttack`,
`Live.sendSnapshot`, `Live.sendGameOverEvent`, `Live.sendStats`).

### Server to client

| `t` | Meaning | Fields |
| --- | --- | --- |
| 1 | Welcome | `cid` your id, `v` protocol version, `av` the host's tetris-io version (from 0.3.4) |
| 12 | Room joined | `rc` your slot, `h` host cid, `conf` `{gdm, gDelay, sg, max}` |
| 4 | Room state | `players` `{cid: {n, rc, w, pl, p, sp}}`, `h`, `play`, `gid`. Also sent right after a round starts |
| 2 | Player joined | `cid`, `n` name, `rc`, `w` wins, `pl` playing, `p` place, `sp` watches instead of playing |
| 3 | Player left | `cid` |
| 8 | Name changed | `cid`, `n` |
| 5 | Round start | `seed` (decimal string), `gid` round id |
| 7 | Player out | `cid`, `p` place |
| 9 | Round end | `r` `{gid, res: [{c, n, pl, w, t, a, r, p}]}` |
| 15 | Results update | same as 9, sent when the winner's stats arrive |
| 13 | Incoming attack | `a` lines, `cid` sender |
| 17 | Solid garbage starts | none |
| 6 | Chat | `cid` who said it, `m` text (one line, 120 characters at most) |
| 6 | Notice | `cid` 0, `m` text from the room itself |

Result rows: `c` cid, `n` name, `pl` place, `w` wins, `t` seconds survived (negative =
left mid-round, as in Jstris), `a` lines sent, `r` lines received, `p` pieces placed.

### Client to server

| `t` | Meaning | Fields |
| --- | --- | --- |
| 8 | Set name | `n` (15 characters at most), `v` protocol version |
| 5 | Start a round | host only; needs two members who are not watching |
| 6 | Say something | `m` text; the room cleans it and sends it to everyone |
| 18 | Watch or play | `on` true to watch from the next round. Not a Jstris id |
| 7 | I topped out | `g` round id, `d` `{pcs}` |
| 14 | Final stats | `gid`, `d` `{pcs}` (the winner, after round end) |

### Binary frames

Attack, client to server, 11 bytes (Jstris "targets" mode):

| Byte | 0 | 1 | 2 | 3 | 4 | 5-6 | 7-10 |
| --- | --- | --- | --- | --- | --- | --- | --- |
| | `13` | line attack | clear type, bit 7 = back-to-back | combo attack | combo | round id, big endian | target cid, big endian |

Snapshot, both directions, 103 bytes: `2`, slot `rc`, pending garbage lines, then the
20x10 visible field top row first, two cells per byte with the first cell in the low
nibble. Cell values: 0 empty, 1 Z, 2 L, 3 O, 4 S, 5 I, 6 J, 7 T, 8 garbage, 9 solid. The
host overwrites `rc` with the sender's slot before relaying.

## Rules taken from Jstris

| Rule | Jstris source | Here |
| --- | --- | --- |
| Attack waits 500 ms (`gDelay`) in the queue | `addIntoGarbageQueue`, `addGarbageFromQueue` | `GarbageQueue::take_ready` |
| Queued attacks enter only on a placement that clears nothing | `placeBlock`: `comboCounter === -1` with `gblock` 0 | `lock_piece` |
| Your attack first cancels your queue, oldest first; the rest is sent | `blockOrSendAttack`, `deleteFromGarbageQueue` | `cancel_garbage` |
| One attack is one block of rows sharing one random hole (`mess` 0) | `addGarbage` | `receive_garbage` |
| Rows pushed above the field are lost; the game ends only when the next piece cannot spawn | `addGarbage` (no game-over check) | `apply_ready_garbage` |
| Default distribution "targets": attacks go to one target, which moves to the next living player every 64 frames | `Live.gdm = 0`, `changeTarget`, `Game.update` | `NetRoom::step_game` (frames at the "Jstris screen" rate) |
| Solid garbage after 120 s: one row at once, then one every 3 s, 20 at most; never clearable; attacks stack above it | `conf.sg`, `solidStartRaising`, `addSolidGarbage` | `start_solid_garbage`, `Board::add_solid_row` |
| Place = players still in + 1; last one standing is 1st | `Game.getPlace` | `Room::knock_out` |
| Snapshot at least every 1000 ms, and on a new piece after 250 ms | `snapRate`, `Game.getNextBlock` | `NetRoom::step_game` |
| Everyone gets the same seed, so the same pieces | `liveSeed` | `RoundStart.seed` |
| READY, then GO after 900 ms, play after 1800 ms; times and the 120 s solid-garbage clock count from there | `Game.startReadyGo` | `ready_go`, `Room::start` |

## Opponent boards

Slots follow `GameSlots.numRows`: one row up to 3 opponents, two up to 10, three up to
39. A slot is the field with its red (incoming garbage) bar on the left and the name
underneath; the current target's name is marked `▸`; a finished board turns grey and
shows its place at 77% of its height (`SlotView.printSlotPlace`).

Terminals have no pixels, so there are two sizes: full size (2x1 characters per cell)
when every opponent fits, otherwise half-block miniatures (10x10 characters). When the
terminal is too narrow for Jstris's row count, more rows are used; what still does not
fit is summarised as `+N more`.

| Terminal | Opponents shown |
| --- | --- |
| 80x24 | 1 full size, or 4 miniatures |
| 100x24 | 2 full size, or 8 miniatures |
| 120x24 | 3 full size, or 10 miniatures |

## Differences from Jstris

1. Only the "targets" distribution mode; no divide, toAll, toMost, toSelf, random, roulette.
2. Line attack and combo attack are added together before sending (byte 3 is 0) and
   arrive as one block. How Jstris's server splits them is not visible to a client.
3. No teams, replays or live replay streaming (`transmitMode` 1 and 2); boards travel
   as snapshots only. Chat is plain text with no commands, and watching is a switch in
   the lobby rather than Jstris's spectator mode.
4. The bots are this game's own (`src/application/bot.rs`), not the ones Jstris offers
   (MisaMino, Real_Block, jez_Block). They do not T-spin.
5. Garbage messiness other than 0, wide gaps, inverted and solid attacks are not implemented.
6. Boards are reported by each player's own game, so the room cannot detect cheating.
