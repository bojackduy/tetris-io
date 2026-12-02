# Practice

Drills for modern Tetris techniques across all seven categories from
[four.lol](https://four.lol/): **Openers**, **Methods**, **Mid-Game**, **Stacking**,
**Perfect Clears**, **SRS**, and **Misc** (60 packs total).

A drill is a field, a fixed queue of pieces, and a goal that only the target technique
solves: a T-Spin Double drill is not solved by clearing two lines normally, a Finesse
drill fails if you press extra keys, and a multi-step setup like DT Cannon (`TSD → TST`)
requires hitting each step in order.

![Missing a T-spin double twice, getting the answer outlined, then spinning it in](media/practice.gif)

## Playing

1. On the menu, pick **Practice** and press `Enter` to open the searchable Practice
   browser.
2. Type to filter live across names, categories, goals, and aliases (for example `tki`,
   `stsd`, `kick`, `pc`, `4w`, `finesse`). Use `↑` `↓` to move, `←` `→` to jump between
   categories, `Enter` to start, and `Esc` to clear the search or go back.
3. The goal is beside the field. You get only the pieces shown (active, hold, and NEXT).
4. **Solved:** the next drill follows after a moment.
5. **Missed:** the same drill comes back. After two misses — or any time you press `H` —
   the solution is outlined step by step in gold in the field (or says `hold first` if the
   next step uses the held piece).

| Key | What it does |
| --- | --- |
| `H` | Toggle the step-by-step gold outline (using a hint pauses the first-try streak) |
| `R` (your Restart key) | Retry the same drill from the top (counts as a miss) |
| `Tab` or `Enter` | Skip to another drill, unless bound to a game action |
| `P` or `Esc` | Pause (`Menu` returns to the Practice browser) |
| `Q` | Back to the Practice browser |

The panel counts drill time, drills solved, first-try streak (without hints), best
streak, and misses. Nothing is saved to High Scores.

## Categories (60 packs)

| Category | Packs |
| --- | --- |
| **Openers** (10) | TKI, DT Cannon, Perfect Clear Opener, Hachispin, MKO, C-Spin, BT Cannon, Mr. T-Spin's STD, Albatross, Practical Openers |
| **Methods** (14) | T-Spin Double, T-Spin Triple, Triple Double, DT Cannon (Mid-game), Fractal, Imperial Cross, Parapet, Kaidan, STMB Cave, STSD, Shachiku Train, Polymer T-Spins, Yoshihiro SD, Anchor Set |
| **Mid-Game** (4) | Finesse, Situational Finesse, Donation, Skimming |
| **Stacking** (4) | 4-Wide, Tetris (Quads), LST Stacking, ST Stacking |
| **Perfect Clears** (10) | Perfect Clear (Endings), Grace System, 2nd PC, 3rd PC, 4th PC, 5th PC, 6th PC, 7th PC, DPC, ILSZ |
| **SRS** (8) | Kicks Overview, T-Spin, T Kicks, J Kicks, L Kicks, S Kicks, Z Kicks, I Kicks |
| **Misc** (10) | Mixed (All), Gamushiro Stacking, New DT Cannon, Sailboat, Single Double PC, Triple Triple PC, Black Tea Cannon, 4-Wide 6-Residuals, Sakana's TSD → PC, Viper |

Given cells are grey so the pieces you add stand out.

## How drills work

- **Procedural packs** (T-Spin Double, T-Spin Triple, T-Spin basics, all 6 Kick packs,
  Perfect Clear endings, 4-Wide 3- and 6-residuals, Finesse, Situational Finesse) are
  generated fresh each time and verified by the real SRS rules (`src/domain/reach.rs`,
  `src/application/practice/drills.rs`).
- **Named setups & openers** (`src/application/practice/blueprints.rs`) are verified
  through the real SRS engine in both unmirrored and horizontally mirrored orientations,
  with random mirroring, optional rubble underneath, and hold-order swaps so you train
  recognition rather than memorizing one fixed sequence.
- `tests/practice.rs` and `blueprints::tests::every_blueprint_solves_cleanly_both_ways`
  verify every single pack and blueprint through the real rules.

To inspect generated drills with their answers:

```sh
cargo run --release --example drills -- 0 8      # catalog index, count, optional seed
```
