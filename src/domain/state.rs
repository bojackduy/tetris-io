use std::collections::VecDeque;

use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

use super::board::{BOARD_HEIGHT, BOARD_WIDTH, Board, DEADLINE_Y};
use super::garbage::{GarbageChunk, GarbageConfig, GarbageQueue};
use super::piece::{Piece, PieceType, Rotation};
use super::rng::{BagRng, OwnRng, PieceRng};

const SPAWN_X: i32 = 3;
// Verified in Jstris getBlockSets(): I cells sit on row VISIBLE_START_Y (y=1),
// while O/T/S/Z/J/L straddle DEADLINE_Y (y=0) and VISIBLE_START_Y (y=1).
pub const SPAWN_Y: i32 = DEADLINE_Y;
const SOLID_INTERVAL_MS: u64 = 3000;
const SOLID_ROWS_MAX: u32 = 20;

/// What the last placement did, kept only so the presentation can animate it.
/// The rules never read it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LockRecord {
    /// Counts placements, so a viewer can tell a new lock from the last one.
    pub seq: u32,
    pub kind: PieceType,
    /// Cells of the piece as it locked, in board coordinates.
    pub cells: [(i32, i32); 4],
    /// Rows a hard drop travelled; 0 for a piece that locked where it was.
    pub drop_rows: u32,
    /// Board rows that were full and got cleared (coordinates before the clear).
    pub cleared_rows: Vec<usize>,
    /// Garbage rows that entered the field after this placement.
    pub garbage_rows: u32,
    /// The T-spin this placement counted as, if any.
    pub spin: Spin,
    /// The placement left the field empty.
    pub perfect_clear: bool,
}

/// How a placement counted, as far as T-spins go.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Spin {
    #[default]
    None,
    Mini,
    Full,
}

/// Cheese rows shown at once in a Cheese Race (Jstris `maxCheeseHeight`).
pub const CHEESE_MAX_HEIGHT: u32 = 9;
/// Below this many rows, a clear brings the next row up at once (Jstris `minCheeseHeight`).
pub const CHEESE_MIN_HEIGHT: u32 = 3;

/// Where a Cheese Race's garbage rows come from.
#[derive(Debug, Clone)]
pub struct Cheese {
    last_hole: Option<usize>,
    rng: OwnRng,
}

/// A clone is for trying a move out: same field, piece and queue, but its own
/// random generators (see [`OwnRng`]), so later pieces and garbage holes differ.
#[derive(Debug, Clone)]
pub struct GameState {
    pub board: Board,
    pub active: Piece,
    pub hold: Option<PieceType>,
    pub hold_used: bool,
    pub queue: VecDeque<PieceType>,
    pub rng: BagRng,
    pub garbage_rng: OwnRng,
    pub garbage_queue: GarbageQueue,
    pub garbage_config: GarbageConfig,
    pub pieces_placed: u32,
    pub game_over: bool,
    pub gravity_accum_ms: u64,
    pub soft_drop_accum_millirows: u64,
    pub lock_delay_ms: u64,
    pub lock_reset_count: u32,
    pub grounded: bool,
    pub lock_started: bool,
    pub elapsed_since_spawn_ms: u64,
    pub elapsed_since_first_contact_ms: u64,
    pub combo: u32,
    pub b2b: u32,
    pub last_clear_label: Option<String>,
    pub last_action_rotation: bool,
    pub lines: u32,
    pub score: u32,
    pub attack: u32,
    pub finesse_faults: u32,
    pub piece_manual_inputs: u32,
    pub last_clear_was_pc: bool,
    pub level: u32,
    pub garbage_rows: [bool; BOARD_HEIGHT],
    /// Cheese Race: garbage lines still to clear, on the field or not yet shown
    /// (Jstris `linesRemaining`).
    pub garbage_remaining: u32,
    /// Cheese Race: where the next garbage row comes from.
    pub cheese: Option<Cheese>,
    /// Jstris `gDelay`: how long an attack waits before it can enter the field.
    pub garbage_delay_ms: u64,
    /// Solid rows waiting for the next lock (Jstris `solidToAdd`).
    pub solid_to_add: u32,
    /// Milliseconds since solid garbage started rising, and rows raised so far.
    pub solid_clock: Option<(u64, u32)>,
    pub last_lock: Option<LockRecord>,
    /// Rows the current hard drop has travelled; handed to `last_lock`.
    pub pending_drop_rows: u32,
    /// A set position: only the pieces in `queue` (and the hold) exist, and
    /// none are dealt after them.
    pub scripted: bool,
    /// A set position has no piece left to play.
    pub out_of_pieces: bool,
}

impl GameState {
    pub fn new(seed: u64) -> Self {
        let mut rng = BagRng::new(seed);
        let garbage_rng = OwnRng(StdRng::seed_from_u64(seed ^ 0xD1B54A32D192ED03));
        let mut queue = VecDeque::new();
        for _ in 0..6 {
            queue.push_back(rng.next_piece());
        }
        let active = Piece::new(queue.pop_front().unwrap_or(PieceType::I), SPAWN_X, SPAWN_Y);
        Self {
            board: Board::new(),
            active,
            hold: None,
            hold_used: false,
            queue,
            rng,
            garbage_rng,
            garbage_queue: GarbageQueue::default(),
            garbage_config: GarbageConfig::default(),
            pieces_placed: 0,
            game_over: false,
            gravity_accum_ms: 0,
            soft_drop_accum_millirows: 0,
            lock_delay_ms: 0,
            lock_reset_count: 0,
            grounded: false,
            lock_started: false,
            elapsed_since_spawn_ms: 0,
            elapsed_since_first_contact_ms: 0,
            combo: 0,
            b2b: 0,
            last_clear_label: None,
            last_action_rotation: false,
            lines: 0,
            score: 0,
            attack: 0,
            finesse_faults: 0,
            piece_manual_inputs: 0,
            last_clear_was_pc: false,
            level: 1,
            garbage_rows: [false; BOARD_HEIGHT],
            garbage_remaining: 0,
            cheese: None,
            garbage_delay_ms: 0,
            solid_to_add: 0,
            solid_clock: None,
            last_lock: None,
            pending_drop_rows: 0,
            scripted: false,
            out_of_pieces: false,
        }
    }

    /// A set position: this field, these pieces in this order (the first is
    /// in play), and nothing after them.
    pub fn scripted(board: Board, pieces: &[PieceType], hold: Option<PieceType>) -> Self {
        let mut state = Self::new(0);
        state.board = board;
        state.queue = pieces.iter().skip(1).copied().collect();
        state.hold = hold;
        state.scripted = true;
        match pieces.first() {
            Some(first) => state.reset_active(*first),
            None => state.out_of_pieces = true,
        }
        state
    }

    pub fn reset_active(&mut self, kind: PieceType) {
        self.active = Piece {
            kind,
            rotation: Rotation(0),
            x: SPAWN_X,
            y: SPAWN_Y,
        };
        self.gravity_accum_ms = 0;
        self.soft_drop_accum_millirows = 0;
        self.lock_delay_ms = 0;
        self.lock_reset_count = 0;
        self.grounded = false;
        self.lock_started = false;
        self.elapsed_since_spawn_ms = 0;
        self.elapsed_since_first_contact_ms = 0;
        self.last_action_rotation = false;
        self.piece_manual_inputs = 0;
    }

    pub fn add_finesse_inputs(&mut self, inputs: u32) {
        self.piece_manual_inputs = self.piece_manual_inputs.saturating_add(inputs);
    }

    pub fn pop_next(&mut self) -> PieceType {
        if self.scripted {
            // A set position ends with its pieces: the held one is the last
            // to come out, and after it there is nothing to play.
            if let Some(next) = self.queue.pop_front().or_else(|| self.hold.take()) {
                return next;
            }
            self.out_of_pieces = true;
            return self.active.kind;
        }
        while self.queue.len() < 6 {
            self.queue.push_back(self.rng.next_piece());
        }
        self.queue
            .pop_front()
            .unwrap_or_else(|| self.rng.next_piece())
    }

    pub fn peek_next(&self, count: usize) -> Vec<PieceType> {
        self.queue.iter().take(count).copied().collect()
    }

    /// Starts a Cheese Race of `target_lines` garbage lines, as Jstris's
    /// `cheeseModeStart` does: only [`CHEESE_MAX_HEIGHT`] rows are on the field
    /// at once, and the rest rise as the player digs.
    pub fn seed_cheese(&mut self, target_lines: u32, seed: u64) {
        if target_lines == 0 {
            return;
        }
        self.garbage_rows = [false; BOARD_HEIGHT];
        self.garbage_remaining = target_lines;
        self.cheese = Some(Cheese {
            last_hole: None,
            rng: OwnRng(StdRng::seed_from_u64(seed ^ 0x9E3779B97F4A7C15)),
        });
        for _ in 0..target_lines.min(CHEESE_MAX_HEIGHT) {
            self.add_cheese_row();
        }
    }

    /// Cheese rows on the field now (Jstris `cheeseLevel`).
    pub fn cheese_height(&self) -> u32 {
        self.garbage_rows.iter().filter(|row| **row).count() as u32
    }

    /// Raises one cheese row from the floor. Its hole is never under the hole
    /// of the row above it (Jstris `randomExcept(0, 9, lastHolePos)`).
    fn add_cheese_row(&mut self) {
        let Some(cheese) = self.cheese.as_mut() else {
            return;
        };
        let mut hole = cheese.rng.0.random_range(0..BOARD_WIDTH - 1);
        if cheese.last_hole.is_some_and(|last| hole >= last) {
            hole += 1;
        }
        cheese.last_hole = Some(hole);
        self.board.insert_garbage(1, &[hole]);
        self.garbage_rows.copy_within(1.., 0);
        self.garbage_rows[BOARD_HEIGHT - 1] = true;
    }

    /// Cheese Race, after a piece locks (Jstris `checkLineClears`). A placement
    /// that cleared nothing brings the cheese back up to [`CHEESE_MAX_HEIGHT`]
    /// rows; one that cleared lines adds a single row, and only when fewer than
    /// [`CHEESE_MIN_HEIGHT`] are left. Rows never outnumber the lines still to clear.
    pub fn cheese_after_lock(&mut self, cleared_lines: bool) {
        if self.cheese.is_none() {
            return;
        }
        let height = self.cheese_height();
        let hidden = self.garbage_remaining.saturating_sub(height);
        let rows = if cleared_lines {
            u32::from(hidden > 0 && height < CHEESE_MIN_HEIGHT)
        } else {
            CHEESE_MAX_HEIGHT.saturating_sub(height).min(hidden)
        };
        for _ in 0..rows {
            self.add_cheese_row();
        }
    }

    pub fn apply_row_clear_mask(&mut self, cleared_mask: &[bool; BOARD_HEIGHT]) -> u32 {
        if self.garbage_remaining == 0 {
            return 0;
        }

        let mut cleared_garbage = 0u32;
        let mut dst = BOARD_HEIGHT as i32 - 1;
        for src in (0..BOARD_HEIGHT as i32).rev() {
            if cleared_mask[src as usize] {
                if self.garbage_rows[src as usize] {
                    cleared_garbage = cleared_garbage.saturating_add(1);
                }
            } else {
                if dst != src {
                    self.garbage_rows[dst as usize] = self.garbage_rows[src as usize];
                }
                dst -= 1;
            }
        }
        while dst >= 0 {
            self.garbage_rows[dst as usize] = false;
            dst -= 1;
        }

        self.garbage_remaining = self.garbage_remaining.saturating_sub(cleared_garbage);
        cleared_garbage
    }

    /// How much pressure the player is under, 0 to 1: how far the stack is past
    /// 8 rows (18 rows is full pressure), plus an eighth per waiting garbage line.
    pub fn pressure(&self) -> f32 {
        let cells = self.board.cells();
        let top = (0..BOARD_HEIGHT)
            .find(|y| cells[*y].iter().any(Option::is_some))
            .unwrap_or(BOARD_HEIGHT);
        let height = (BOARD_HEIGHT - top) as f32;
        let stack = ((height - 8.0) / 10.0).clamp(0.0, 1.0);
        let garbage = self.pending_garbage() as f32 / 8.0;
        (stack + garbage).min(1.0)
    }

    pub fn pending_garbage(&self) -> u32 {
        self.garbage_queue.total_lines()
    }

    /// Queued lines that will enter the field on the next placement.
    pub fn ready_garbage(&self) -> u32 {
        self.garbage_queue.ready_lines(self.garbage_delay_ms)
    }

    pub fn receive_garbage(&mut self, lines: u32) {
        if lines == 0 {
            return;
        }
        let hole = self.garbage_rng.0.random_range(0..BOARD_WIDTH);
        self.garbage_queue.push(GarbageChunk {
            lines,
            hole,
            age_ms: 0,
        });
    }

    pub fn cancel_garbage(&mut self, lines: u32) -> u32 {
        self.garbage_queue.cancel_lines(lines)
    }

    /// Moves queued attacks that have waited out the delay into the field. Rows
    /// pushed off the top are lost; the game only ends when the next piece
    /// cannot spawn, as in Jstris.
    /// Returns the number of rows that entered.
    pub fn apply_ready_garbage(&mut self) -> u32 {
        let mut rows = 0;
        for chunk in self.garbage_queue.take_ready(self.garbage_delay_ms) {
            let holes = vec![chunk.hole; chunk.lines.min(BOARD_HEIGHT as u32) as usize];
            self.board.insert_garbage(chunk.lines, &holes);
            rows += chunk.lines;
        }
        rows
    }

    /// Jstris `solidStartRaising` with the default profile `[0, 3]`: one solid
    /// row at once, then one every 3 s, 20 in total.
    pub fn start_solid_garbage(&mut self) {
        self.solid_clock = Some((0, 0));
    }

    pub fn tick_timers(&mut self, dt_ms: u64) {
        self.garbage_queue.tick(dt_ms);
        let Some((elapsed, raised)) = self.solid_clock.as_mut() else {
            return;
        };
        *elapsed = elapsed.saturating_add(dt_ms);
        while *raised < SOLID_ROWS_MAX && *elapsed >= u64::from(*raised) * SOLID_INTERVAL_MS {
            *raised += 1;
            self.solid_to_add += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pressure_rises_with_the_stack_and_with_waiting_garbage() {
        let mut state = GameState::new(1);
        assert_eq!(state.pressure(), 0.0, "empty field");
        let fill = |state: &mut GameState, rows: usize| {
            for y in BOARD_HEIGHT - rows..BOARD_HEIGHT {
                state.board.set(0, y as i32, Some(PieceType::O));
            }
        };
        fill(&mut state, 8);
        assert_eq!(state.pressure(), 0.0, "8 rows is still calm");
        fill(&mut state, 13);
        assert!(
            (state.pressure() - 0.5).abs() < 1e-6,
            "{}",
            state.pressure()
        );
        fill(&mut state, 18);
        assert_eq!(state.pressure(), 1.0);

        let mut state = GameState::new(1);
        state.receive_garbage(4);
        assert!((state.pressure() - 0.5).abs() < 1e-6, "4 lines waiting");
        state.receive_garbage(20);
        assert_eq!(state.pressure(), 1.0, "never above 1");
    }

    #[test]
    fn new_game_spawns_at_top_of_visible_field() {
        let state = GameState::new(1);

        assert_eq!(state.active.x, SPAWN_X);
        assert_eq!(state.active.y, SPAWN_Y);
        assert_eq!(state.active.rotation, Rotation(0));
        // Bottom row of every spawned piece sits on the top visible row (VISIBLE_START_Y),
        // while non-I pieces have their top row in the single deadline buffer row (DEADLINE_Y).
        let max_y = state.active.blocks().iter().map(|&(_, y)| y).max().unwrap();
        assert_eq!(max_y, super::super::board::VISIBLE_START_Y as i32);
    }

    #[test]
    fn reset_active_restores_spawn_and_clears_piece_timers() {
        let mut state = GameState::new(1);
        state.active.x = 0;
        state.active.y = BOARD_HEIGHT as i32 - 2;
        state.active.rotation = Rotation(3);
        state.gravity_accum_ms = 91;
        state.soft_drop_accum_millirows = 800;
        state.lock_delay_ms = 499;
        state.lock_reset_count = 15;
        state.grounded = true;
        state.lock_started = true;
        state.last_action_rotation = true;
        state.elapsed_since_spawn_ms = 19_999;
        state.elapsed_since_first_contact_ms = 4999;

        for kind in PieceType::ALL {
            state.reset_active(kind);

            assert_eq!(state.active, Piece::new(kind, SPAWN_X, SPAWN_Y));
            assert_eq!(state.gravity_accum_ms, 0);
            assert_eq!(state.soft_drop_accum_millirows, 0);
            assert_eq!(state.lock_delay_ms, 0);
            assert_eq!(state.lock_reset_count, 0);
            assert!(!state.grounded);
            assert!(!state.lock_started);
            assert!(!state.last_action_rotation);
            assert_eq!(state.elapsed_since_spawn_ms, 0);
            assert_eq!(state.elapsed_since_first_contact_ms, 0);
        }
    }

    fn hole_columns(state: &GameState) -> Vec<usize> {
        let cells = state.board.cells();
        (0..BOARD_HEIGHT)
            .filter(|y| state.garbage_rows[*y])
            .map(|y| {
                (0..BOARD_WIDTH)
                    .find(|x| cells[y][*x].is_none())
                    .expect("a hole")
            })
            .collect()
    }

    /// Clears the top `rows` cheese rows the way a line clear does. Cheese is
    /// always dug from the top: a lower hole sits under a filled cell.
    fn dig(state: &mut GameState, rows: usize) {
        let mut mask = [false; BOARD_HEIGHT];
        let top = (0..BOARD_HEIGHT)
            .find(|y| state.garbage_rows[*y])
            .expect("cheese");
        for (y, cleared) in mask.iter_mut().enumerate().skip(top).take(rows) {
            for x in 0..BOARD_WIDTH {
                state.board.set(x as i32, y as i32, Some(PieceType::I));
            }
            *cleared = true;
        }
        assert_eq!(state.board.clear_full_rows(), rows);
        assert_eq!(state.apply_row_clear_mask(&mask), rows as u32);
    }

    #[test]
    fn a_long_cheese_race_shows_nine_rows_and_never_fills_the_field() {
        for target in [10, 20, 100, 1000] {
            let mut state = GameState::new(1);
            state.seed_cheese(target, u64::from(target));
            assert_eq!(state.garbage_remaining, target);
            assert_eq!(state.cheese_height(), CHEESE_MAX_HEIGHT, "target {target}");
            // Everything above the nine rows is empty: there is room to play.
            let cells = state.board.cells();
            let top = BOARD_HEIGHT - CHEESE_MAX_HEIGHT as usize;
            assert!(
                cells[..top]
                    .iter()
                    .all(|row| row.iter().all(Option::is_none))
            );
        }
    }

    #[test]
    fn two_cheese_rows_on_top_of_each_other_never_share_the_hole_column() {
        for seed in 0..200 {
            let mut state = GameState::new(seed);
            state.seed_cheese(100, seed);
            for _ in 0..30 {
                dig(&mut state, 1);
                state.cheese_after_lock(false);
            }
            let holes = hole_columns(&state);
            assert_eq!(holes.len(), 9);
            assert!(
                holes.windows(2).all(|pair| pair[0] != pair[1]),
                "seed {seed}: {holes:?}"
            );
        }
    }

    #[test]
    fn cheese_rises_as_jstris_does_after_each_placement() {
        let mut state = GameState::new(1);
        state.seed_cheese(100, 3);

        // A clear leaves the field alone while three or more rows remain...
        dig(&mut state, 4);
        state.cheese_after_lock(true);
        assert_eq!((state.cheese_height(), state.garbage_remaining), (5, 96));
        // ...and the next placement without a clear brings it back to nine.
        state.cheese_after_lock(false);
        assert_eq!((state.cheese_height(), state.garbage_remaining), (9, 96));

        // Dug down under three rows: one row comes up at once, even on a clear.
        dig(&mut state, 4);
        state.cheese_after_lock(true);
        dig(&mut state, 3);
        state.cheese_after_lock(true);
        assert_eq!((state.cheese_height(), state.garbage_remaining), (3, 89));
    }

    #[test]
    fn the_end_of_a_cheese_race_runs_out_of_rows_instead_of_adding_more() {
        let mut state = GameState::new(1);
        state.seed_cheese(10, 3);
        assert_eq!(state.cheese_height(), 9, "the tenth row is still hidden");
        dig(&mut state, 2);
        state.cheese_after_lock(false);
        assert_eq!(
            (state.cheese_height(), state.garbage_remaining),
            (8, 8),
            "the last row came up"
        );
        dig(&mut state, 4);
        state.cheese_after_lock(false);
        assert_eq!(
            (state.cheese_height(), state.garbage_remaining),
            (4, 4),
            "nothing left to add"
        );
        dig(&mut state, 4);
        state.cheese_after_lock(true);
        assert_eq!((state.cheese_height(), state.garbage_remaining), (0, 0));
    }

    #[test]
    fn cheese_stays_at_bottom_below_spawn() {
        let mut state = GameState::new(1);
        state.seed_cheese(5, 7);

        assert_eq!(state.garbage_remaining, 5);
        for y in 0..BOARD_HEIGHT {
            let filled = state.board.cells()[y]
                .iter()
                .filter(|cell| cell.is_some())
                .count();
            if y >= BOARD_HEIGHT - 5 {
                assert!(state.garbage_rows[y]);
                assert_eq!(filled, BOARD_WIDTH - 1);
            } else {
                assert!(!state.garbage_rows[y]);
                assert_eq!(filled, 0);
            }
        }
        assert!(
            state
                .active
                .blocks()
                .iter()
                .all(|&(x, y)| state.board.get(x, y).is_none())
        );
    }
}
