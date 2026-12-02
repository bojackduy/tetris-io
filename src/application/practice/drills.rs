//! Builds drills. Procedural generators build positions around their answer
//! and verify them through the real rules; named setups come from `blueprints`.

use rand::RngExt;
use rand::rngs::StdRng;
use rand::seq::SliceRandom;

use crate::domain::board::{BOARD_HEIGHT, BOARD_WIDTH, Board};
use crate::domain::piece::{Piece, PieceType, Rotation};
use crate::domain::reach::{Route, play, routes};
use crate::domain::state::{GameState, Spin};

use super::blueprints;
use super::{CATALOG, Category, Drill, Goal, Pack};

const WIDTH: i32 = BOARD_WIDTH as i32;
/// Board row of the floor.
const FLOOR: i32 = BOARD_HEIGHT as i32 - 1;
/// Tallest field a drill starts with, so the piece has room to come in.
const MAX_ROWS: usize = 14;
/// Tries before giving up on a pack and handing out the plainest drill.
const TRIES: usize = 20_000;

/// A new drill from `pack`.
pub fn generate(pack: Pack, rng: &mut StdRng) -> Drill {
    for _ in 0..TRIES {
        let actual = match pack {
            Pack::Mixed => {
                let choices: Vec<Pack> = CATALOG
                    .iter()
                    .map(|info| info.pack)
                    .filter(|p| !matches!(p, Pack::Mixed | Pack::PracticalOpeners))
                    .collect();
                choices[rng.random_range(0..choices.len())]
            }
            Pack::PracticalOpeners => {
                let choices: Vec<Pack> = CATALOG
                    .iter()
                    .filter(|info| {
                        info.category == Category::Openers && info.pack != Pack::PracticalOpeners
                    })
                    .map(|info| info.pack)
                    .collect();
                choices[rng.random_range(0..choices.len())]
            }
            other => other,
        };
        let drill = match actual {
            Pack::TSpinDouble => t_spin_double(rng),
            Pack::TSpinTriple => t_spin_triple(rng),
            Pack::TSpinBasics => t_spin_basics(rng),
            Pack::Kicks => kick(None, Pack::Kicks, rng),
            Pack::JKicks => kick(Some(PieceType::J), Pack::JKicks, rng),
            Pack::LKicks => kick(Some(PieceType::L), Pack::LKicks, rng),
            Pack::SKicks => kick(Some(PieceType::S), Pack::SKicks, rng),
            Pack::ZKicks => kick(Some(PieceType::Z), Pack::ZKicks, rng),
            Pack::IKicks => kick(Some(PieceType::I), Pack::IKicks, rng),
            Pack::PerfectClear => perfect_clear(rng),
            Pack::FourWide => four_wide(3, Pack::FourWide, rng),
            Pack::FourWide6 => four_wide(6, Pack::FourWide6, rng),
            Pack::Finesse => finesse(false, rng),
            Pack::SituationalFinesse => finesse(true, rng),
            other => blueprints::for_pack(other, rng),
        };
        if let Some(mut drill) = drill {
            // Blueprints apply their own hold swap; procedural drills swap here.
            if matches!(
                actual,
                Pack::TSpinDouble
                    | Pack::TSpinTriple
                    | Pack::TSpinBasics
                    | Pack::PerfectClear
                    | Pack::FourWide
                    | Pack::FourWide6
            ) {
                deal_out_of_order(&mut drill.pieces, rng);
            }
            return drill;
        }
    }
    plainest(pack)
}

/// A field being drawn, in rows counted up from the floor.
#[derive(Debug, Clone, Default)]
struct Sketch {
    rows: Vec<[bool; BOARD_WIDTH]>,
}

impl Sketch {
    fn at(&self, x: i32, row: i32) -> bool {
        (0..WIDTH).contains(&x)
            && row >= 0
            && self
                .rows
                .get(row as usize)
                .is_some_and(|cells| cells[x as usize])
    }

    fn put(&mut self, x: i32, row: i32, filled: bool) {
        if !(0..WIDTH).contains(&x) || row < 0 {
            return;
        }
        let row = row as usize;
        if self.rows.len() <= row {
            if !filled {
                return;
            }
            self.rows.resize(row + 1, [false; BOARD_WIDTH]);
        }
        self.rows[row][x as usize] = filled;
    }

    /// Fills a row but for `holes`.
    fn fill_row(&mut self, row: i32, holes: &[i32]) {
        for x in 0..WIDTH {
            self.put(x, row, !holes.contains(&x));
        }
    }

    /// Rows up to a column's highest cell.
    fn height(&self, x: i32) -> i32 {
        (0..self.rows.len() as i32)
            .rev()
            .find(|row| self.at(x, *row))
            .map_or(0, |row| row + 1)
    }

    /// Raises or cuts a column to `height`; gaps lower down stay as they are.
    fn set_height(&mut self, x: i32, height: i32) {
        let top = self.height(x);
        for row in top..height {
            self.put(x, row, true);
        }
        for row in height..top {
            self.put(x, row, false);
        }
    }

    fn has_full_row(&self) -> bool {
        self.rows.iter().any(|cells| cells.iter().all(|cell| *cell))
    }

    /// Nothing floats: every cell connects to the floor through other cells.
    fn grounded(&self) -> bool {
        let mut held = vec![[false; BOARD_WIDTH]; self.rows.len()];
        let mut todo: Vec<(i32, i32)> = (0..WIDTH)
            .filter(|x| self.at(*x, 0))
            .map(|x| (x, 0))
            .collect();
        while let Some((x, row)) = todo.pop() {
            if !self.at(x, row) || held[row as usize][x as usize] {
                continue;
            }
            held[row as usize][x as usize] = true;
            todo.extend([(x - 1, row), (x + 1, row), (x, row - 1), (x, row + 1)]);
        }
        (0..self.rows.len() as i32)
            .all(|row| (0..WIDTH).all(|x| !self.at(x, row) || held[row as usize][x as usize]))
    }

    /// The field as a board: given cells look like garbage, to set them apart
    /// from the pieces the player adds.
    fn board(&self) -> Board {
        let mut board = Board::new();
        for (row, cells) in self.rows.iter().enumerate() {
            for (x, filled) in cells.iter().enumerate() {
                if *filled {
                    board.set_garbage(x as i32, FLOOR - row as i32, Some(PieceType::O));
                }
            }
        }
        board
    }

    fn fits(&self) -> bool {
        self.rows.len() <= MAX_ROWS && !self.has_full_row() && self.grounded()
    }
}

/// A piece's cells as (column, row above the floor).
fn cells(piece: Piece) -> [(i32, i32); 4] {
    piece.blocks().map(|(x, y)| (x, FLOOR - y))
}

/// The pose of `kind` that has its `block`-th cell on (`x`, `row`).
fn piece_on(kind: PieceType, rotation: Rotation, block: usize, x: i32, row: i32) -> Piece {
    let origin = Piece {
        kind,
        rotation,
        x: 0,
        y: 0,
    };
    let (dx, dy) = origin.blocks()[block];
    Piece {
        x: x - dx,
        y: FLOOR - row - dy,
        ..origin
    }
}

fn same_place(a: Piece, b: Piece) -> bool {
    let (mut a_cells, mut b_cells) = (a.blocks(), b.blocks());
    a_cells.sort_unstable();
    b_cells.sort_unstable();
    a.kind == b.kind && a_cells == b_cells
}

fn game(board: &Board, pieces: &[PieceType]) -> GameState {
    GameState::scripted(board.clone(), pieces, None)
}

/// Every resting place of the piece in play, with the game after it locks there.
fn outcomes(state: &GameState) -> Vec<(Route, GameState)> {
    routes(state)
        .into_iter()
        .map(|route| {
            let mut after = state.clone();
            play(&mut after, &route);
            (route, after)
        })
        .collect()
}

fn lines_cleared(after: &GameState) -> usize {
    after
        .last_lock
        .as_ref()
        .map_or(0, |lock| lock.cleared_rows.len())
}

/// A way to T-spin exactly `lines` with the piece in play.
fn t_spin(state: &GameState, lines: usize) -> Option<(Route, GameState)> {
    outcomes(state).into_iter().find(|(_, after)| {
        after
            .last_lock
            .as_ref()
            .is_some_and(|lock| lock.spin == Spin::Full && lock.cleared_rows.len() == lines)
    })
}

/// The game after the piece in play comes to rest as `piece`, if it can.
fn placed(state: &GameState, piece: Piece) -> Option<GameState> {
    let route = routes(state)
        .into_iter()
        .find(|route| same_place(route.piece, piece))?;
    let mut after = state.clone();
    play(&mut after, &route);
    Some(after)
}

/// Rows of rubble from the floor up: one gap each, never two in a line.
fn rubble(sketch: &mut Sketch, rows: i32, rng: &mut StdRng) {
    let mut last = rng.random_range(0..WIDTH);
    for row in 0..rows {
        let mut hole = rng.random_range(0..WIDTH - 1);
        if hole >= last {
            hole += 1;
        }
        sketch.fill_row(row, &[hole]);
        last = hole;
    }
}

/// A bumpy top: columns rise up to 3 cells above `from`, except the `open` ones.
fn surface(sketch: &mut Sketch, from: i32, open: &[i32], rng: &mut StdRng) {
    let mut extra: i32 = rng.random_range(0..=2);
    for x in 0..WIDTH {
        // Mostly level with the column before: a stack, not a comb.
        extra = (extra + [-1, 0, 0, 0, 1][rng.random_range(0..5)]).clamp(0, 3);
        if !open.contains(&x) {
            sketch.set_height(x, from + extra);
        }
    }
}

/// Picks a piece to rest with one cell on `over`, a cell with nothing under
/// it, and shapes the field under the rest of the piece to hold it there. The
/// `open` columns are left alone.
fn add_roof(
    sketch: &mut Sketch,
    over: (i32, i32),
    open: &[i32],
    rng: &mut StdRng,
) -> Option<Piece> {
    let mut options = Vec::new();
    for kind in [
        PieceType::I,
        PieceType::O,
        PieceType::S,
        PieceType::Z,
        PieceType::J,
        PieceType::L,
    ] {
        for turn in 0..4 {
            for block in 0..4 {
                options.push(piece_on(kind, Rotation(turn), block, over.0, over.1));
            }
        }
    }
    options.shuffle(rng);
    let piece = options.into_iter().find(|piece| {
        let cells = cells(*piece);
        cells
            .iter()
            .all(|&(x, row)| (0..WIDTH).contains(&x) && row >= over.1 && !open.contains(&x))
            && cells.iter().any(|&(x, _)| x != over.0)
    })?;
    let cells = cells(piece);
    for x in 0..WIDTH {
        let Some(lowest) = cells
            .iter()
            .filter(|cell| cell.0 == x)
            .map(|cell| cell.1)
            .min()
        else {
            continue;
        };
        if x == over.0 {
            // Nothing in the piece's way, and nothing under the roof cell.
            for row in over.1..sketch.rows.len() as i32 {
                sketch.put(x, row, false);
            }
        } else {
            // Solid up to the piece.
            sketch.set_height(x, lowest);
        }
    }
    Some(piece)
}

/// Checks a T-spin position against the rules and makes the drill: the slot
/// as it is, or with `roof` still to be placed first.
fn t_spin_drill(sketch: &Sketch, lines: u8, pack: Pack, roof: Option<Piece>) -> Option<Drill> {
    if !sketch.fits() {
        return None;
    }
    let board = sketch.board();
    let goal = Goal::TSpin { lines };
    let ready = t_spin(&game(&board, &[PieceType::T]), lines.into());
    let Some(roof) = roof else {
        let (route, _) = ready?;
        return Some(Drill {
            pack,
            goal,
            note: ["the slot is ready:", "spin the T in"],
            board,
            pieces: vec![PieceType::T],
            solution: vec![route.piece],
        });
    };
    // Without the roof there must be no such T-spin to be had.
    if ready.is_some() {
        return None;
    }
    let built = placed(&game(&board, &[roof.kind, PieceType::T]), roof)?;
    if lines_cleared(&built) > 0 {
        return None;
    }
    let (route, _) = t_spin(&built, lines.into())?;
    Some(Drill {
        pack,
        goal,
        note: ["build the roof", "first, then spin"],
        board,
        pieces: vec![roof.kind, PieceType::T],
        solution: vec![roof, route.piece],
    })
}

/// T-Spin basics (SRS): ready T-Spin Single or T-Spin Double slots.
fn t_spin_basics(rng: &mut StdRng) -> Option<Drill> {
    let base = rng.random_range(0..=3);
    let (low, high) = (base, base + 1);
    let x = rng.random_range(2..=7);
    let side = if rng.random_bool(0.5) { 1 } else { -1 };
    let (over, entry) = (x + side, x - side);
    let mut sketch = Sketch::default();
    rubble(&mut sketch, base, rng);
    if rng.random_bool(0.5) {
        // Ready T-Spin Single: leave one extra gap on the bottom row so only
        // the upper row clears.
        let extra_gap = if x > 3 { 0 } else { 9 };
        sketch.fill_row(low, &[x, extra_gap]);
        sketch.fill_row(high, &[x - 1, x, x + 1]);
        surface(&mut sketch, high + 1, &[x, entry, over], rng);
        sketch.put(over, high + 1, true);
        if sketch.height(over + side) < high + 2 {
            sketch.set_height(over + side, high + 2);
        }
        t_spin_drill(&sketch, 1, Pack::TSpinBasics, None)
    } else {
        sketch.fill_row(low, &[x]);
        sketch.fill_row(high, &[x - 1, x, x + 1]);
        surface(&mut sketch, high + 1, &[x, entry, over], rng);
        sketch.put(over, high + 1, true);
        if sketch.height(over + side) < high + 2 {
            sketch.set_height(over + side, high + 2);
        }
        t_spin_drill(&sketch, 2, Pack::TSpinBasics, None)
    }
}

/// A T-spin double: two rows with a T-shaped gap, and a cell hanging over one
/// side of it.
fn t_spin_double(rng: &mut StdRng) -> Option<Drill> {
    let base = rng.random_range(0..=3);
    let (low, high) = (base, base + 1);
    let x = rng.random_range(2..=7);
    let side = if rng.random_bool(0.5) { 1 } else { -1 };
    let (over, entry) = (x + side, x - side);
    let mut sketch = Sketch::default();
    rubble(&mut sketch, base, rng);
    sketch.fill_row(low, &[x]);
    sketch.fill_row(high, &[x - 1, x, x + 1]);
    surface(&mut sketch, high + 1, &[x, entry, over], rng);
    if rng.random_bool(0.5) {
        // The roof, and the column next to it that holds it up.
        sketch.put(over, high + 1, true);
        if sketch.height(over + side) < high + 2 {
            sketch.set_height(over + side, high + 2);
        }
        t_spin_drill(&sketch, 2, Pack::TSpinDouble, None)
    } else {
        let roof = add_roof(&mut sketch, (over, high + 1), &[x, entry], rng)?;
        t_spin_drill(&sketch, 2, Pack::TSpinDouble, Some(roof))
    }
}

/// A T-spin triple: a well three deep with a notch in its side, and a cell
/// over its mouth so that the T can only turn into it.
fn t_spin_triple(rng: &mut StdRng) -> Option<Drill> {
    let base = rng.random_range(0..=2);
    let shelf = base + 3;
    let flip = rng.random_bool(0.5);
    let mirror = |x: i32| if flip { WIDTH - 1 - x } else { x };
    let well = rng.random_range(3..=8);
    let (mouth, wall) = (mirror(well), mirror(well + 1));
    let approach = [mirror(well - 3), mirror(well - 2), mirror(well - 1)];
    let mut sketch = Sketch::default();
    rubble(&mut sketch, base, rng);
    sketch.fill_row(base, &[mouth]);
    sketch.fill_row(base + 1, &[mirror(well - 1), mouth]);
    sketch.fill_row(base + 2, &[mouth]);
    surface(
        &mut sketch,
        shelf,
        &[approach[0], approach[1], approach[2], mouth, wall],
        rng,
    );
    if rng.random_bool(0.5) {
        sketch.set_height(wall, shelf + 2 + rng.random_range(0..=1));
        sketch.put(mouth, shelf + 1, true);
        t_spin_drill(&sketch, 3, Pack::TSpinTriple, None)
    } else {
        sketch.set_height(wall, shelf + 1);
        let roof = add_roof(&mut sketch, (mouth, shelf + 1), &approach, rng)?;
        t_spin_drill(&sketch, 3, Pack::TSpinTriple, Some(roof))
    }
}

/// A gap that S, Z, J, L or I only fills by turning at the last moment: the
/// piece is cut out of a solid block, with a way in that ends one turn short.
fn kick(only: Option<PieceType>, pack: Pack, rng: &mut StdRng) -> Option<Drill> {
    const KINDS: [PieceType; 5] = [
        PieceType::S,
        PieceType::Z,
        PieceType::J,
        PieceType::L,
        PieceType::I,
    ];
    let kind = only.unwrap_or_else(|| KINDS[rng.random_range(0..KINDS.len())]);
    let height = rng.random_range(3..=5);
    let inside = |piece: Piece| {
        cells(piece)
            .iter()
            .all(|&(x, row)| (0..WIDTH).contains(&x) && (0..height).contains(&row))
    };
    // Where the piece ends up: inside the block, not far below its top.
    let target = Piece {
        kind,
        rotation: Rotation(rng.random_range(0..4)),
        x: rng.random_range(-2..WIDTH),
        y: FLOOR - height + rng.random_range(-1..=1),
    };
    if !inside(target) {
        return None;
    }
    // Where it turns from: a quarter turn away and close by.
    let mut ways_in = Vec::new();
    for turn in [1, 3] {
        for dx in -2..=2 {
            for dy in -3..=1 {
                ways_in.push(Piece {
                    rotation: Rotation((target.rotation.0 + turn) % 4),
                    x: target.x + dx,
                    y: target.y + dy,
                    ..target
                });
            }
        }
    }
    ways_in.shuffle(rng);
    ways_in.truncate(12);
    for way_in in ways_in {
        if !cells(way_in)
            .iter()
            .all(|&(x, row)| (0..WIDTH).contains(&x) && row >= 0)
        {
            continue;
        }
        let mut sketch = Sketch::default();
        for row in 0..height {
            sketch.fill_row(row, &[]);
        }
        for (x, row) in cells(target) {
            sketch.put(x, row, false);
        }
        // The way in is open to the sky.
        let mut shaft = [false; BOARD_WIDTH];
        for (x, row) in cells(way_in) {
            shaft[x as usize] = true;
            for above in row..height {
                sketch.put(x, above, false);
            }
        }
        // A row the piece is not meant to complete has a gap of its own,
        // away from the way in, so nothing dropped down there completes it.
        for row in 0..height {
            let meant = cells(target).iter().any(|cell| cell.1 == row);
            let gap = (0..WIDTH).any(|x| !shaft[x as usize] && !sketch.at(x, row));
            if !meant && !gap {
                let x = rng.random_range(0..WIDTH);
                if shaft[x as usize] {
                    continue;
                }
                sketch.put(x, row, false);
            }
        }
        // Bumps on top, away from the way in.
        let mut extra: i32 = rng.random_range(0..=1);
        for x in 0..WIDTH {
            extra = (extra + [-1, 0, 0, 0, 1][rng.random_range(0..5)]).clamp(0, 2);
            if !shaft[x as usize] && sketch.at(x, height - 1) {
                sketch.set_height(x, height + extra);
            }
        }
        if !sketch.fits() {
            continue;
        }
        let board = sketch.board();
        let (hits, others): (Vec<_>, Vec<_>) = outcomes(&game(&board, &[kind]))
            .into_iter()
            .partition(|(route, _)| same_place(route.piece, target));
        // It gets there, and only by a turn.
        let Some((route, after)) = hits.first() else {
            continue;
        };
        if hits.iter().any(|(route, _)| !route.by_turn) {
            continue;
        }
        // Nowhere else does as well.
        let cleared = lines_cleared(after);
        if cleared == 0
            || others
                .iter()
                .any(|(_, after)| lines_cleared(after) >= cleared)
        {
            continue;
        }
        return Some(Drill {
            pack,
            goal: Goal::Clear {
                lines: cleared as u8,
            },
            note: ["only a late turn", "gets it in"],
            board,
            pieces: vec![kind],
            solution: vec![route.piece],
        });
    }
    None
}

/// The end of a perfect clear: a few pieces that empty the field between
/// them. A full block of rows is taken apart piece by piece, last one first,
/// and each must be placeable in the field as it then stands.
fn perfect_clear(rng: &mut StdRng) -> Option<Drill> {
    let rows = rng.random_range(2..=4) as usize;
    let count = [2, 3, 3, 3, 4, 4][rng.random_range(0..6)];
    // 0 is the given field; n is a cell of the n-th piece taken out.
    let mut picture = vec![[0u8; BOARD_WIDTH]; rows];
    let mut kinds = PieceType::ALL;
    kinds.shuffle(rng);
    let mut pieces = Vec::new();
    let mut solution = Vec::new();
    let mut start = Board::new();
    for step in 1..=count {
        let kind = kinds[usize::from(step) - 1];
        let mut options = Vec::new();
        for turn in 0..4 {
            for x in -2..WIDTH {
                for y in FLOOR - rows as i32 - 2..=FLOOR {
                    let piece = Piece {
                        kind,
                        rotation: Rotation(turn),
                        x,
                        y,
                    };
                    let free = cells(piece).iter().all(|&(x, row)| {
                        (0..WIDTH).contains(&x)
                            && (0..rows as i32).contains(&row)
                            && picture[row as usize][x as usize] == 0
                    });
                    if free {
                        options.push(piece);
                    }
                }
            }
        }
        options.shuffle(rng);
        let found = options.into_iter().take(40).find_map(|piece| {
            let mut drawn = picture.clone();
            for (x, row) in cells(piece) {
                drawn[row as usize][x as usize] = step;
            }
            // The field before this piece: rows no later piece touches are
            // full by then and gone.
            let kept: Vec<usize> = (0..rows)
                .filter(|row| drawn[*row].iter().any(|cell| *cell > 0))
                .collect();
            let mut sketch = Sketch::default();
            for (real, row) in kept.iter().enumerate() {
                for x in 0..WIDTH {
                    sketch.put(x, real as i32, drawn[*row][x as usize] == 0);
                }
            }
            let lowest = cells(piece).iter().map(|cell| cell.1).min()? as usize;
            let dropped = lowest - kept.iter().position(|row| *row == lowest)?;
            let real = Piece {
                y: piece.y + dropped as i32,
                ..piece
            };
            let board = sketch.board();
            placed(&game(&board, &[kind]), real)?;
            Some((drawn, real, board))
        });
        let (drawn, real, board) = found?;
        picture = drawn;
        pieces.insert(0, kind);
        solution.insert(0, real);
        start = board;
    }
    // Played forwards, it must end on an empty field.
    let mut state = game(&start, &pieces);
    for piece in &solution {
        state = placed(&state, *piece)?;
    }
    let cleared = state.last_lock.as_ref()?.perfect_clear;
    let tall_enough = start
        .cells()
        .iter()
        .filter(|row| row.iter().any(Option::is_some))
        .count()
        >= 2;
    (cleared && tall_enough).then_some(Drill {
        pack: Pack::PerfectClear,
        goal: Goal::PerfectClear,
        note: ["use every piece,", "leave nothing"],
        board: start,
        pieces,
        solution,
    })
}

/// A 4-wide: a well four columns across with `residuals` cells left in it, and
/// pieces that each clear a line. The pieces are found by playing it.
fn four_wide(residuals: usize, pack: Pack, rng: &mut StdRng) -> Option<Drill> {
    const WALLS: i32 = 13;
    let left = [0, 3, 6][rng.random_range(0..3)];
    let count: usize = rng.random_range(5..=7);
    let mut sketch = Sketch::default();
    for row in 0..WALLS {
        for x in 0..WIDTH {
            sketch.put(x, row, !(left..left + 4).contains(&x));
        }
    }
    // Residual cells in the well, on the floor or on each other (keep height <= 3).
    for _ in 0..residuals {
        let mut cols: Vec<i32> = (left..left + 4)
            .filter(|x| (0..4).any(|row| !sketch.at(*x, row)))
            .collect();
        if cols.is_empty() {
            return None;
        }
        cols.shuffle(rng);
        let x = cols[0];
        let top = (0..WALLS).find(|row| !sketch.at(x, *row))?;
        sketch.put(x, top, true);
    }
    if !sketch.fits() {
        return None;
    }
    let start = sketch.board();
    let mut board = start.clone();
    let mut bag: Vec<PieceType> = Vec::new();
    let mut pieces = Vec::new();
    let mut solution = Vec::new();
    for _ in 0..count {
        if bag.is_empty() {
            bag = PieceType::ALL.to_vec();
            bag.shuffle(rng);
        }
        // The first piece of the bag that can clear a line here.
        let (at, piece, after) = bag.iter().enumerate().find_map(|(at, kind)| {
            let mut clears: Vec<_> = outcomes(&game(&board, &[*kind]))
                .into_iter()
                .filter(|(_, after)| lines_cleared(after) == 1)
                .collect();
            if clears.is_empty() {
                return None;
            }
            let (route, after) = clears.swap_remove(rng.random_range(0..clears.len()));
            Some((at, route.piece, after.board))
        })?;
        pieces.push(bag.remove(at));
        solution.push(piece);
        board = after;
    }
    Some(Drill {
        pack,
        goal: Goal::Combo {
            clears: count as u8,
        },
        note: ["every piece must", "clear a line"],
        board: start,
        pieces,
        solution,
    })
}

/// Finesse: place a single piece on the highlighted target with 0 finesse faults.
/// When `situational` is true, stepped terrain sits on the board so the player
/// must clear it cleanly on the way to the target.
fn finesse(situational: bool, rng: &mut StdRng) -> Option<Drill> {
    let kind = PieceType::ALL[rng.random_range(0..PieceType::ALL.len())];
    let mut sketch = Sketch::default();
    if situational {
        let mut h: i32 = rng.random_range(0..=2);
        for x in 0..WIDTH {
            h = (h + [-1, 0, 1][rng.random_range(0..3)]).clamp(0, 4);
            sketch.set_height(x, h);
        }
        if sketch.has_full_row() {
            sketch.put(rng.random_range(0..WIDTH), 0, false);
        }
        if !sketch.fits() {
            return None;
        }
    }
    let board = sketch.board();
    // Pick a target directly hard-droppable from the sky (no overhang above
    // any of its cells) so Jstris optimal finesse applies cleanly.
    let mut candidates: Vec<Piece> = routes(&game(&board, &[kind]))
        .into_iter()
        .map(|route| route.piece)
        .filter(|piece| {
            cells(*piece)
                .iter()
                .all(|&(x, row)| (row + 1..MAX_ROWS as i32).all(|above| !sketch.at(x, above)))
        })
        .collect();
    if candidates.is_empty() {
        return None;
    }
    let target = candidates.swap_remove(rng.random_range(0..candidates.len()));
    Some(Drill {
        pack: if situational {
            Pack::SituationalFinesse
        } else {
            Pack::Finesse
        },
        goal: Goal::Finesse,
        note: if situational {
            ["0 extra keys on", "uneven terrain"]
        } else {
            ["hit the outline", "with 0 faults"]
        },
        board,
        pieces: vec![kind],
        solution: vec![target],
    })
}

/// Now and then two neighbouring pieces swap places in the queue, so the
/// drill needs the hold. Any order that differs by such a swap can still be
/// played: hold the first, play the second, and the held one comes back.
fn deal_out_of_order(pieces: &mut [PieceType], rng: &mut StdRng) {
    if pieces.len() >= 2 && rng.random_bool(0.3) {
        let at = rng.random_range(0..pieces.len() - 1);
        pieces.swap(at, at + 1);
    }
}

/// A drill that cannot fail to be valid, for the day a generator finds
/// nothing: one row with room for a flat I.
fn plainest(pack: Pack) -> Drill {
    let mut sketch = Sketch::default();
    sketch.fill_row(0, &[3, 4, 5, 6]);
    Drill {
        pack,
        goal: Goal::Clear { lines: 1 },
        note: ["fill the gap", ""],
        board: sketch.board(),
        pieces: vec![PieceType::I],
        solution: vec![piece_on(PieceType::I, Rotation(0), 0, 3, 0)],
    }
}
