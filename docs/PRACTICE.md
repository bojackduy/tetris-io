# Practice

Drills for the techniques modern Tetris is played with. A drill is a field, a few pieces
and a goal, and only the technique it is for solves it: a T-spin double drill is not
solved by clearing two lines some other way.

![Missing a T-spin double twice, getting the answer outlined, then spinning it in](media/practice.gif)

## Playing

1. On the menu, pick **Practice**. `←` `→` choose the pack; `Enter` starts.
2. The goal is beside the field. You get exactly the pieces you can see (in play, in
   hold and under NEXT). Nothing is dealt after them.
3. **Solved:** the next drill follows after a moment.
4. **Missed:** the same drill comes back. From the second miss on, the place the piece
   goes is outlined in the field; if the piece for it is not the one in play, the panel
   says to hold first. The outline follows you step by step for as long as you follow it.

| Key | What it does |
| --- | --- |
| `R` (your Restart key) | The same drill from the top. Giving up an attempt counts as a miss |
| `Tab` or `Enter` | Skip to another drill, unless you bound that key to a game action |
| `P` or `Esc` | Pause |

The panel counts the time on the current drill, drills solved, your streak (drills in a
row solved at the first attempt), your best streak and your misses. Nothing is saved to
the high scores.

## Packs

| Pack | Goal | The field | Pieces |
| --- | --- | --- | --- |
| T-Spin Double | A T-spin that clears exactly two lines | Two rows with a T-shaped gap and a cell hanging over one side of it | The T; or first a piece to build that roof with |
| T-Spin Triple | A T-spin that clears exactly three lines | A well three deep with a notch in its side and a cell over its mouth | The T; or first a piece to build the roof with |
| Kicks | Clear the lines the gap completes (1 to 3) | A gap that S, Z, J, L or I fills only by turning at the last moment | One piece |
| Perfect Clear | Leave the field empty | The last rows of a perfect clear | 2 to 4 |
| 4-Wide | A combo as long as the queue (5 to 7) | A well four columns wide with three cells in it | 5 to 7, from a bag |
| Mixed | Any of the above | | |

Given cells are grey, like garbage, so the pieces you add stand out.

## What is different from a normal game

1. The pieces run out. When the queue is empty the held piece comes back by itself, and
   the last piece cannot be held: every piece you are given gets played.
2. About one drill in three deals two neighbouring pieces in the wrong order, so that it
   needs the hold.
3. A T-spin counts the way it counts everywhere else in the game (Jstris's rule: a mini
   that clears two lines is a double).
4. A 4-wide drill is missed on the first piece that clears nothing; a T-spin drill is
   missed as soon as the T is gone.
5. No garbage, no READY / GO, and the game does not end: leave with pause and Menu.

## How drills are made

Drills are generated, not stored, so they do not repeat. Each one is built around its
answer and then played through the real rules before it is handed out:

- `src/domain/reach.rs` lists every place the piece in play can come to rest by shifting,
  turning either way (with kicks) and falling, with the shortest way there. Half turns are
  left out, so every drill can be solved without a 180° key.
- `src/application/practice/drills.rs` builds the fields. T-spin slots are drawn directly.
  Kick drills cut the piece out of a solid block and leave a way in that ends one turn
  short. Perfect clears take a full block of rows apart piece by piece, last one first.
  4-wide queues are found by playing the well.

`tests/practice.rs` checks 250 drills of every pack:

| Guarantee | How it is checked |
| --- | --- |
| Every drill can be solved | Its own solution is played through the rules, with the hold where the order needs it, and is judged solved on the last piece and not before |
| A T-spin drill needs the spin | No placement of the T without a last turn solves it; with a roof to build, the T alone never does |
| A kick drill needs the kick | Of all resting places, only one solves it, and only by a turn |
| A perfect clear uses every piece | The gaps add up to exactly four cells per piece |
| Drills differ | At least nine in ten of each pack are different |

To look at drills with their answers:

```sh
cargo run --release --example drills -- 0 8      # pack 0 to 5, how many, optional seed
```

Making a drill takes under 10 ms.

## Not there yet

Named setups (STSD, DT cannon, fractal, imperial cross and the like), openers, skimming and
donation, and finesse drills. The techniques are the ones catalogued at
[four.lol](https://four.lol/); none of its diagrams or text are used here.
