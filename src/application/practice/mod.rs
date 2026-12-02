//! Practice: set positions that only one technique solves.
//!
//! A drill is a field, a few pieces and a goal. The pieces are all there is:
//! the attempt is over when the goal is met or nothing is left to play. A
//! missed drill comes back until it is solved; from the second miss on, the
//! way to solve it is shown.

mod drills;

use rand::SeedableRng;
use rand::rngs::StdRng;

use crate::domain::board::Board;
use crate::domain::piece::{Piece, PieceType};
use crate::domain::state::{GameState, Spin};

pub use drills::generate;

/// How long the solved field stays up before the next drill.
pub const SOLVED_PAUSE_MS: u64 = 900;
/// How long a missed attempt stays up before the drill starts again.
pub const MISSED_PAUSE_MS: u64 = 800;
/// Misses on one drill before its solution is shown.
pub const MISSES_BEFORE_HINT: u32 = 2;

/// A family of drills.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pack {
    TSpinDouble,
    TSpinTriple,
    Kicks,
    PerfectClear,
    FourWide,
    /// A drill from any of the others.
    Mixed,
}

impl Pack {
    pub const ALL: [Pack; 6] = [
        Pack::TSpinDouble,
        Pack::TSpinTriple,
        Pack::Kicks,
        Pack::PerfectClear,
        Pack::FourWide,
        Pack::Mixed,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Pack::TSpinDouble => "T-Spin Double",
            Pack::TSpinTriple => "T-Spin Triple",
            Pack::Kicks => "Kicks",
            Pack::PerfectClear => "Perfect Clear",
            Pack::FourWide => "4-Wide",
            Pack::Mixed => "Mixed",
        }
    }

    /// The pack `steps` places further along the list, wrapping around.
    pub fn stepped(self, steps: i32) -> Pack {
        let len = Self::ALL.len() as i32;
        let at = Self::ALL.iter().position(|pack| *pack == self).unwrap_or(0) as i32;
        Self::ALL[(at + steps).rem_euclid(len) as usize]
    }
}

/// What solves a drill.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Goal {
    /// A T-spin that clears exactly this many lines.
    TSpin { lines: u8 },
    /// One placement that clears at least this many lines.
    Clear { lines: u8 },
    /// A placement that leaves the field empty.
    PerfectClear,
    /// This many placements in a row that each clear a line.
    Combo { clears: u8 },
}

impl Goal {
    pub fn label(self) -> String {
        match self {
            Goal::TSpin { lines: 1 } => "T-Spin Single".to_string(),
            Goal::TSpin { lines: 2 } => "T-Spin Double".to_string(),
            Goal::TSpin { .. } => "T-Spin Triple".to_string(),
            Goal::Clear { lines: 1 } => "Clear 1 line".to_string(),
            Goal::Clear { lines } => format!("Clear {lines} lines"),
            Goal::PerfectClear => "Perfect Clear".to_string(),
            Goal::Combo { clears } => format!("Combo of {clears}"),
        }
    }
}

/// One position to solve.
#[derive(Debug, Clone)]
pub struct Drill {
    /// The pack it belongs to (never [`Pack::Mixed`]).
    pub pack: Pack,
    pub goal: Goal,
    /// A few words on how, shown under the goal: two short lines.
    pub note: [&'static str; 2],
    pub board: Board,
    /// The pieces, in the order they are dealt.
    pub pieces: Vec<PieceType>,
    /// One way to solve it: where each piece rests, in the order they are
    /// played (which differs from `pieces` when the hold is needed).
    pub solution: Vec<Piece>,
}

impl Drill {
    /// The game as the drill starts.
    pub fn state(&self) -> GameState {
        GameState::scripted(self.board.clone(), &self.pieces, None)
    }
}

/// Where an attempt stands after a placement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Still playable.
    Open,
    Solved,
    Missed,
}

/// Judges the last placement of an attempt against the drill's goal.
pub fn judge(goal: Goal, state: &GameState) -> Verdict {
    let ended = state.game_over || state.out_of_pieces;
    let Some(lock) = state.last_lock.as_ref() else {
        return if ended {
            Verdict::Missed
        } else {
            Verdict::Open
        };
    };
    let cleared = lock.cleared_rows.len();
    let solved = match goal {
        Goal::TSpin { lines } => lock.spin == Spin::Full && cleared == usize::from(lines),
        Goal::Clear { lines } => cleared >= usize::from(lines),
        Goal::PerfectClear => lock.perfect_clear,
        Goal::Combo { clears } => state.combo >= u32::from(clears),
    };
    if solved {
        return Verdict::Solved;
    }
    let lost = ended
        || match goal {
            // The combo broke.
            Goal::Combo { .. } => cleared == 0,
            // The T is gone.
            Goal::TSpin { .. } => {
                state.active.kind != PieceType::T
                    && state.hold != Some(PieceType::T)
                    && !state.queue.contains(&PieceType::T)
            }
            _ => false,
        };
    if lost { Verdict::Missed } else { Verdict::Open }
}

/// What the player is doing with the current drill.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Playing,
    /// Solved at this time on the session clock; the next drill follows.
    Solved {
        at_ms: u64,
    },
    /// Missed at this time; the same drill starts again.
    Missed {
        at_ms: u64,
    },
}

/// What to show a player who keeps missing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hint {
    /// Where the piece in play goes.
    Place([(i32, i32); 4]),
    /// The piece to play now is not the one in play: hold first.
    Hold,
}

/// A practice session: the drill in play and how the player is doing.
#[derive(Debug)]
pub struct PracticeRun {
    pub pack: Pack,
    rng: StdRng,
    pub drill: Drill,
    pub phase: Phase,
    /// Session clock when this drill was first shown.
    pub drill_started_ms: u64,
    /// Misses on this drill so far.
    pub misses_here: u32,
    pub solved: u32,
    /// Drills solved in a row at the first attempt.
    pub streak: u32,
    pub best_streak: u32,
    pub misses: u32,
    /// Steps of the drill's solution played so far in this attempt; `None`
    /// once the player has left it.
    followed: Option<usize>,
    seen_lock: Option<u32>,
}

impl PracticeRun {
    /// Starts a session and returns it with the first drill's game.
    pub fn new(pack: Pack, seed: u64) -> (Self, GameState) {
        let mut rng = StdRng::seed_from_u64(seed);
        let drill = generate(pack, &mut rng);
        let state = drill.state();
        (
            Self {
                pack,
                rng,
                drill,
                phase: Phase::Playing,
                drill_started_ms: 0,
                misses_here: 0,
                solved: 0,
                streak: 0,
                best_streak: 0,
                misses: 0,
                followed: Some(0),
                seen_lock: None,
            },
            state,
        )
    }

    /// Time spent on the current drill: it runs until the drill is solved.
    pub fn clock_ms(&self, now_ms: u64) -> u64 {
        let until = match self.phase {
            Phase::Solved { at_ms } => at_ms,
            _ => now_ms,
        };
        until.saturating_sub(self.drill_started_ms)
    }

    /// Looks at the game after a step. Returns the verdict when a placement
    /// just decided the attempt.
    pub fn observe(&mut self, state: &GameState, now_ms: u64) -> Option<Verdict> {
        if self.phase != Phase::Playing {
            return None;
        }
        let seq = state.last_lock.as_ref().map(|lock| lock.seq);
        let placed = seq != self.seen_lock;
        if !placed && !state.game_over {
            return None;
        }
        self.seen_lock = seq;
        if placed && let Some(lock) = state.last_lock.as_ref() {
            self.followed = self.followed.and_then(|step| {
                let planned = self.drill.solution.get(step)?;
                same_cells(lock.cells, planned.blocks()).then_some(step + 1)
            });
        }
        match judge(self.drill.goal, state) {
            Verdict::Open => None,
            Verdict::Solved => {
                self.solved += 1;
                if self.misses_here == 0 {
                    self.streak += 1;
                    self.best_streak = self.best_streak.max(self.streak);
                }
                self.phase = Phase::Solved { at_ms: now_ms };
                Some(Verdict::Solved)
            }
            Verdict::Missed => {
                self.miss();
                self.phase = Phase::Missed { at_ms: now_ms };
                Some(Verdict::Missed)
            }
        }
    }

    /// Moves on once a result has been up long enough: the next drill after a
    /// solve, the same one after a miss. True when `state` was replaced.
    pub fn advance(&mut self, state: &mut GameState, now_ms: u64) -> bool {
        match self.phase {
            Phase::Solved { at_ms } if now_ms >= at_ms.saturating_add(SOLVED_PAUSE_MS) => {
                self.next(state, now_ms);
                true
            }
            Phase::Missed { at_ms } if now_ms >= at_ms.saturating_add(MISSED_PAUSE_MS) => {
                self.again(state);
                true
            }
            _ => false,
        }
    }

    /// The restart key: the same drill from the top. Giving up an attempt
    /// counts as a miss.
    pub fn retry(&mut self, state: &mut GameState, now_ms: u64) {
        match self.phase {
            Phase::Solved { .. } => self.next(state, now_ms),
            Phase::Missed { .. } => self.again(state),
            Phase::Playing => {
                self.miss();
                self.again(state);
            }
        }
    }

    /// Leaves the current drill for a new one.
    pub fn skip(&mut self, state: &mut GameState, now_ms: u64) {
        if !matches!(self.phase, Phase::Solved { .. }) {
            self.streak = 0;
        }
        self.next(state, now_ms);
    }

    /// The help a player who has missed this drill enough gets.
    pub fn hint(&self, state: &GameState) -> Option<Hint> {
        if self.phase != Phase::Playing || self.misses_here < MISSES_BEFORE_HINT {
            return None;
        }
        let planned = self.drill.solution.get(self.followed?)?;
        if planned.kind == state.active.kind {
            Some(Hint::Place(planned.blocks()))
        } else {
            Some(Hint::Hold)
        }
    }

    fn miss(&mut self) {
        self.misses += 1;
        self.misses_here += 1;
        self.streak = 0;
    }

    fn again(&mut self, state: &mut GameState) {
        *state = self.drill.state();
        self.phase = Phase::Playing;
        self.followed = Some(0);
        self.seen_lock = None;
    }

    fn next(&mut self, state: &mut GameState, now_ms: u64) {
        self.drill = generate(self.pack, &mut self.rng);
        self.drill_started_ms = now_ms;
        self.misses_here = 0;
        self.again(state);
    }
}

fn same_cells(mut a: [(i32, i32); 4], mut b: [(i32, i32); 4]) -> bool {
    a.sort_unstable();
    b.sort_unstable();
    a == b
}
