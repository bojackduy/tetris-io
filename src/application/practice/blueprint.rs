//! Authoring base for named Practice forms.
//!
//! Each category keeps its forms in its own file under `packs/`. Forms are
//! written as visual 10-column ASCII grids (`FormKind::Grid` or `FormKind::Phases`)
//! or compact step lists (`FormKind::Steps`). At runtime, eligible forms are
//! randomly mirrored, shifted onto rubble rows, and dealt in varied hold-playable
//! bag orders. Every form is verified through the real SRS rules by `verify_forms`.

use rand::RngExt;
use rand::rngs::StdRng;
use rand::seq::SliceRandom;

use crate::domain::board::{BOARD_HEIGHT, BOARD_WIDTH, Board};
use crate::domain::piece::{Piece, PieceType, Rotation};
use crate::domain::reach::{play, routes};
use crate::domain::state::GameState;

use super::{Drill, Goal, Pack, same_cells};

const WIDTH: i32 = BOARD_WIDTH as i32;
const FLOOR: i32 = BOARD_HEIGHT as i32 - 1;

/// One explicit step: `(kind, rotation, left_x, bottom_row_above_floor)` on
/// the board as it stands when that piece is placed.
pub type Step = (PieceType, u8, i32, i32);

/// One visual phase of a multi-phase form: a 10-column ASCII grid (bottom row
/// = floor) and the character order in which pieces are placed.
#[derive(Debug, Clone, Copy)]
pub struct Phase {
    pub rows: &'static [&'static str],
    pub order: &'static str,
}

/// How a form's board and reference solution are defined.
#[derive(Debug, Clone, Copy)]
pub enum FormKind {
    /// Single 10-column ASCII grid: `'#'` = starting terrain, `'.'` = empty,
    /// chars in `order` = pieces in solution play order. Handles line clears
    /// between pieces automatically as long as no later piece reuses an
    /// already-cleared original cell.
    Grid {
        rows: &'static [&'static str],
        order: &'static str,
    },
    /// Multi-phase ASCII grids: `start` defines the initial `'#'` terrain
    /// (empty `&[]` for empty-board openers); each [`Phase`] overlays its
    /// `order` pieces onto the board left after the previous phase's clears.
    #[allow(dead_code)] // Available to category pack modules for multi-bag continuations.
    Phases {
        start: &'static [&'static str],
        phases: &'static [Phase],
    },
}

/// How a form's piece queue is dealt to the player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueOrder {
    /// Always deal in exact solution order.
    Exact,
    /// Occasionally swap one adjacent pair so Hold is needed.
    HoldSwap,
    /// Deal varied hold-playable 7-bag orders (best for real empty-board openers).
    BagShuffle,
}

/// One practice form belonging to a [`Pack`].
#[derive(Debug, Clone, Copy)]
pub struct Form {
    pub pack: Pack,
    /// Short form title shown on line 1 of the drill note (<= 18 chars).
    pub name: &'static str,
    /// Concise guidance shown on line 2 of the drill note (<= 18 chars).
    pub tip: &'static str,
    pub goal: Goal,
    pub kind: FormKind,
    /// Safe to mirror horizontally (`S <-> Z`, `J <-> L`).
    pub mirror: bool,
    /// Max random rubble rows added underneath (`0` for openers and PCs).
    pub rubble: u8,
    pub queue: QueueOrder,
}

/// Converts `(kind, rot, left_x, bottom_row)` into a `Piece` in board coords.
pub fn piece_at(kind: PieceType, rot: u8, left_x: i32, bottom_row: i32) -> Piece {
    let origin = Piece {
        kind,
        rotation: Rotation(rot % 4),
        x: 0,
        y: 0,
    };
    let blocks = origin.blocks();
    let min_x = blocks.iter().map(|b| b.0).min().unwrap_or(0);
    let max_y = blocks.iter().map(|b| b.1).max().unwrap_or(0);
    Piece {
        x: left_x - min_x,
        y: FLOOR - bottom_row - max_y,
        ..origin
    }
}

fn mirror_kind(kind: PieceType) -> PieceType {
    match kind {
        PieceType::S => PieceType::Z,
        PieceType::Z => PieceType::S,
        PieceType::J => PieceType::L,
        PieceType::L => PieceType::J,
        other => other,
    }
}

/// Finds the exact `Piece` whose 4 cells are the horizontal mirror of `piece`.
pub fn mirror_piece(piece: Piece) -> Piece {
    let kind = mirror_kind(piece.kind);
    let want: [(i32, i32); 4] = piece.blocks().map(|(x, y)| (WIDTH - 1 - x, y));
    for rot in 0..4 {
        for x in -2..WIDTH {
            for y in -2..=FLOOR {
                let candidate = Piece {
                    kind,
                    rotation: Rotation(rot),
                    x,
                    y,
                };
                if same_cells(candidate.blocks(), want) {
                    return candidate;
                }
            }
        }
    }
    piece
}

/// Identifies the `(PieceType, rot, left_x, bottom_row)` matching 4 `(x, row_above_floor)` cells.
fn identify_cells(cells: &[(i32, i32)]) -> Option<Step> {
    if cells.len() != 4 {
        return None;
    }
    let want: [(i32, i32); 4] = [
        (cells[0].0, FLOOR - cells[0].1),
        (cells[1].0, FLOOR - cells[1].1),
        (cells[2].0, FLOOR - cells[2].1),
        (cells[3].0, FLOOR - cells[3].1),
    ];
    let min_x = cells.iter().map(|c| c.0).min()?;
    let min_r = cells.iter().map(|c| c.1).min()?;
    for kind in PieceType::ALL {
        for rot in 0..4 {
            let candidate = piece_at(kind, rot, min_x, min_r);
            if same_cells(candidate.blocks(), want) {
                return Some((kind, rot, min_x, min_r));
            }
        }
    }
    None
}

/// Compiles a single ASCII grid into `(starting_terrain_rows_as_bool, steps)`.
fn compile_phase(
    board: &mut Vec<[bool; BOARD_WIDTH]>,
    rows: &[&str],
    order: &str,
) -> Option<Vec<Step>> {
    let h = rows.len();
    if board.len() < h {
        board.resize(h, [false; BOARD_WIDTH]);
    }
    let mut cur_orig: Vec<usize> = (0..board.len()).collect();
    let mut steps = Vec::with_capacity(order.chars().count());
    for ch in order.chars() {
        let mut cells = Vec::with_capacity(4);
        for (idx, line) in rows.iter().enumerate() {
            let orig_r = h - 1 - idx;
            for (x, c) in line.chars().enumerate().take(BOARD_WIDTH) {
                if c == ch {
                    let cur_r = cur_orig.iter().position(|&r| r == orig_r)?;
                    cells.push((x as i32, cur_r as i32));
                }
            }
        }
        let step_spec = identify_cells(&cells)?;
        for &(x, r) in &cells {
            let r = r as usize;
            if board[r][x as usize] {
                return None;
            }
            board[r][x as usize] = true;
        }
        // Clear full rows and shift surviving original row ids down.
        let mut next_board = Vec::with_capacity(board.len());
        let mut next_orig = Vec::with_capacity(cur_orig.len());
        for (r, row) in board.iter().enumerate() {
            if !row.iter().all(|&filled| filled) {
                next_board.push(*row);
                next_orig.push(cur_orig[r]);
            }
        }
        *board = next_board;
        cur_orig = next_orig;
        steps.push(step_spec);
    }
    Some(steps)
}

fn parse_terrain(rows: &[&str]) -> Vec<[bool; BOARD_WIDTH]> {
    let h = rows.len();
    let mut out = vec![[false; BOARD_WIDTH]; h];
    for (idx, line) in rows.iter().enumerate() {
        let r = h - 1 - idx;
        for (x, ch) in line.chars().enumerate().take(BOARD_WIDTH) {
            if ch == '#' {
                out[r][x] = true;
            }
        }
    }
    out
}

/// Resolves a [`FormKind`] into `(starting_terrain_bottom_up, steps)`.
pub fn compile(kind: FormKind) -> Option<(Vec<[bool; BOARD_WIDTH]>, Vec<Step>)> {
    match kind {
        FormKind::Grid { rows, order } => {
            let start = parse_terrain(rows);
            let mut sim = start.clone();
            let steps = compile_phase(&mut sim, rows, order)?;
            Some((start, steps))
        }
        FormKind::Phases { start, phases } => {
            let terrain = parse_terrain(start);
            let mut sim = terrain.clone();
            let mut all_steps = Vec::new();
            for phase in phases {
                let mut part = compile_phase(&mut sim, phase.rows, phase.order)?;
                all_steps.append(&mut part);
            }
            Some((terrain, all_steps))
        }
    }
}

/// True when `deal` can be played in the exact order `solution` using a 1-slot Hold.
pub fn playable_with_hold(deal: &[PieceType], solution: &[PieceType]) -> bool {
    if deal.len() != solution.len() {
        return false;
    }
    let mut q = deal.iter().copied();
    let Some(mut active) = q.next() else {
        return true;
    };
    let mut hold: Option<PieceType> = None;
    for &want in solution {
        if active == want {
            if let Some(next) = q.next().or_else(|| hold.take()) {
                active = next;
            }
        } else if hold == Some(want) {
            hold = Some(active);
            if let Some(next) = q.next().or_else(|| hold.take()) {
                active = next;
            }
        } else if hold.is_none() {
            hold = Some(active);
            let Some(next) = q.next() else {
                return false;
            };
            if next != want {
                return false;
            }
            if let Some(after) = q.next().or_else(|| hold.take()) {
                active = after;
            }
        } else {
            return false;
        }
    }
    true
}

/// Produces a varied queue order that is guaranteed playable into `solution` with Hold.
fn shuffle_queue(solution: &[PieceType], mode: QueueOrder, rng: &mut StdRng) -> Vec<PieceType> {
    let mut deal = solution.to_vec();
    match mode {
        QueueOrder::Exact => deal,
        QueueOrder::HoldSwap => {
            if deal.len() >= 2 && rng.random_bool(0.35) {
                let at = rng.random_range(0..deal.len() - 1);
                deal.swap(at, at + 1);
            }
            if playable_with_hold(&deal, solution) {
                deal
            } else {
                solution.to_vec()
            }
        }
        QueueOrder::BagShuffle => {
            // Try random swaps within each 7-piece bag so the player sees varied
            // realistic bag orders while the reference solution remains playable.
            for bag_start in (0..deal.len()).step_by(7) {
                let bag_end = (bag_start + 7).min(deal.len());
                let mut indices: Vec<usize> = (bag_start..bag_end.saturating_sub(1)).collect();
                indices.shuffle(rng);
                for idx in indices {
                    if rng.random_bool(0.5) {
                        deal.swap(idx, idx + 1);
                        if !playable_with_hold(&deal, solution) {
                            deal.swap(idx, idx + 1);
                        }
                    }
                }
            }
            deal
        }
    }
}

/// Builds a [`Drill`] from `form` with explicit `mirrored` and `rubble_rows`.
pub fn instantiate(
    form: &Form,
    mirrored: bool,
    rubble_rows: usize,
    rng: &mut StdRng,
) -> Option<Drill> {
    let (terrain, raw_steps) = compile(form.kind)?;
    let mut board = Board::new();
    let mut last_hole = rng.random_range(0..BOARD_WIDTH);
    for row in 0..rubble_rows {
        let mut hole = rng.random_range(0..BOARD_WIDTH - 1);
        if hole >= last_hole {
            hole += 1;
        }
        last_hole = hole;
        let y = FLOOR - row as i32;
        for x in 0..BOARD_WIDTH {
            if x != hole {
                board.set_garbage(x as i32, y, Some(PieceType::O));
            }
        }
    }
    for (r, row) in terrain.iter().enumerate() {
        let y = FLOOR - (r + rubble_rows) as i32;
        if y < 1 {
            return None;
        }
        for (x, &filled) in row.iter().enumerate() {
            if filled {
                let bx = if mirrored { BOARD_WIDTH - 1 - x } else { x };
                board.set_garbage(bx as i32, y, Some(PieceType::O));
            }
        }
    }
    let mut solution = Vec::with_capacity(raw_steps.len());
    let mut sol_kinds = Vec::with_capacity(raw_steps.len());
    for &(kind, rot, lx, brow) in &raw_steps {
        let p = piece_at(kind, rot, lx, brow + rubble_rows as i32);
        let p = if mirrored { mirror_piece(p) } else { p };
        sol_kinds.push(p.kind);
        solution.push(p);
    }
    // Verify the reference solution plays cleanly through the real SRS rules.
    let mut state = GameState::scripted(board.clone(), &sol_kinds, None);
    for planned in &solution {
        let route = routes(&state).into_iter().find(|r| {
            r.piece.kind == planned.kind && same_cells(r.piece.blocks(), planned.blocks())
        })?;
        play(&mut state, &route);
    }
    let pieces = shuffle_queue(&sol_kinds, form.queue, rng);
    Some(Drill {
        pack: form.pack,
        goal: form.goal,
        note: [form.name, form.tip],
        board,
        pieces,
        solution,
    })
}

/// Picks a random form from `forms` and instantiates it with variation.
pub fn pick(forms: &[&Form], rng: &mut StdRng) -> Option<Drill> {
    if forms.is_empty() {
        return None;
    }
    let form = forms[rng.random_range(0..forms.len())];
    let mirrored = form.mirror && rng.random_bool(0.5);
    let rubble = if form.rubble > 0 {
        rng.random_range(0..=usize::from(form.rubble))
    } else {
        0
    };
    instantiate(form, mirrored, rubble, rng)
}

/// Shared verification harness for every category file's unit test.
/// Checks every form in `forms` both unmirrored and mirrored:
/// - ASCII grid compiles cleanly
/// - No row starts full
/// - Every step is reachable via real SRS moves (no 180 required)
/// - Goal is Open before the last step and Solved on the last step
/// - BagShuffle / HoldSwap deal order plays cleanly with Hold
#[cfg(test)]
pub fn verify_forms(forms: &[Form]) {
    use rand::SeedableRng;

    use crate::domain::command::Command;
    use crate::domain::rules::{RulesConfig, step};

    use super::{Verdict, judge_step};

    const PLAIN: RulesConfig = RulesConfig {
        gravity_ms: 1000,
        soft_drop_factor: 20,
        lock_delay_ms: 500,
        lock_reset_limit: 0,
    };

    let mut rng = StdRng::seed_from_u64(42);
    let mut failures = Vec::new();
    for (idx, form) in forms.iter().enumerate() {
        let ways: &[bool] = if form.mirror {
            &[false, true]
        } else {
            &[false]
        };
        for &mirrored in ways {
            let Some(drill) = instantiate(form, mirrored, 0, &mut rng) else {
                failures.push(format!(
                    "form #{idx} ({:?} {:?}, mirrored={mirrored}): failed compile or SRS reachability",
                    form.pack, form.name
                ));
                continue;
            };
            if drill
                .board
                .cells()
                .iter()
                .any(|row| row.iter().all(Option::is_some))
            {
                failures.push(format!(
                    "form #{idx} ({:?} {:?}): starting board has a full row",
                    form.pack, form.name
                ));
                continue;
            }
            let mut state = drill.state();
            let mut progress = 0;
            let last_idx = drill.solution.len() - 1;
            for (step_idx, planned) in drill.solution.iter().enumerate() {
                if state.active.kind != planned.kind {
                    step(&mut state, PLAIN, 0, &[Command::Hold], false);
                }
                if state.active.kind != planned.kind {
                    failures.push(format!(
                        "form #{idx} ({:?} {:?}, mirrored={mirrored}) step {step_idx}: hold did not yield {:?} (got {:?})",
                        form.pack, form.name, planned.kind, state.active.kind
                    ));
                    break;
                }
                let Some(route) = routes(&state).into_iter().find(|r| {
                    r.piece.kind == planned.kind && same_cells(r.piece.blocks(), planned.blocks())
                }) else {
                    failures.push(format!(
                        "form #{idx} ({:?} {:?}, mirrored={mirrored}) step {step_idx} ({:?}) unreachable",
                        form.pack, form.name, planned.kind
                    ));
                    break;
                };
                play(&mut state, &route);
                let verdict = judge_step(drill.goal, &drill.solution, &state, &mut progress);
                if step_idx < last_idx && verdict != Verdict::Open {
                    failures.push(format!(
                        "form #{idx} ({:?} {:?}, mirrored={mirrored}) step {step_idx}: ended early ({verdict:?})",
                        form.pack, form.name
                    ));
                    break;
                }
                if step_idx == last_idx && verdict != Verdict::Solved {
                    let lock = state.last_lock.as_ref();
                    failures.push(format!(
                        "form #{idx} ({:?} {:?}, mirrored={mirrored}) last step {verdict:?} (progress={progress}, spin={:?}, cleared={:?}, pc={:?})",
                        form.pack,
                        form.name,
                        lock.map(|l| l.spin),
                        lock.map(|l| l.cleared_rows.len()),
                        lock.map(|l| l.perfect_clear),
                    ));
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} form verification failure(s):\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::application::practice::packs::TSD_TSD;

    #[test]
    fn multi_phase_form_compiles_across_line_clears() {
        // Phase 1 fires a TSD clearing rows 0..1; Phase 2 places a piece + TSD
        // into the newly cleared floor coordinates.
        let form = Form {
            pack: Pack::Fractal,
            name: "Phase Test",
            tip: "two phases",
            goal: TSD_TSD,
            kind: FormKind::Phases {
                start: &[
                    "###.......",
                    "##...#####",
                    "###.######",
                    "##...#####",
                    "###.######",
                ],
                phases: &[
                    Phase {
                        rows: &[
                            "###.......",
                            "##111#####",
                            "###1######",
                            "##...#####",
                            "###.######",
                        ],
                        order: "1",
                    },
                    Phase {
                        rows: &["###.......", "##111#####", "###1######"],
                        order: "1",
                    },
                ],
            },
            mirror: true,
            rubble: 0,
            queue: QueueOrder::Exact,
        };
        verify_forms(&[form]);
    }
}
