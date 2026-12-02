use std::time::{Duration, Instant};

use crate::domain::state::GameState;
use crate::domain::timing::{GO_AT_MS, READY_GO_MS};

use super::flow::GameMode;
use super::practice::PracticeRun;

#[derive(Debug)]
pub struct GameSessionState {
    pub mode: GameMode,
    pub state: GameState,
    pub start_time: Instant,
    pub last_frame: Instant,
    pub paused_at: Option<Instant>,
    pub paused_total: Duration,
    pub game_over_time: Option<u64>,
    pub game_over_ms: Option<u64>,
    pub time_up: bool,
    /// The drills being worked through, in Practice.
    pub practice: Option<PracticeRun>,
}

#[derive(Debug)]
pub struct NetSessionState {
    pub state: GameState,
    pub start_time: Instant,
    pub last_frame: Instant,
    pub end_ms: Option<u64>,
}

pub const READY_GO: Duration = Duration::from_millis(READY_GO_MS);
const GO_AT: Duration = Duration::from_millis(GO_AT_MS);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadyGo {
    Ready,
    Go,
}

/// Which caption shows `now` for a game that starts at `start`, and how long
/// it has been up. `None` once play has begun.
pub fn ready_go(start: Instant, now: Instant) -> Option<(ReadyGo, Duration)> {
    let left = start
        .checked_duration_since(now)
        .filter(|left| !left.is_zero())?;
    let shown = READY_GO.saturating_sub(left);
    Some(if shown < GO_AT {
        (ReadyGo::Ready, shown)
    } else {
        (ReadyGo::Go, shown - GO_AT)
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionEnd {
    TimeUp,
    GoalReached,
}

impl GameSessionState {
    pub fn new(seed: u64, mode: GameMode) -> Self {
        let now = Instant::now();
        let mut state = GameState::new(seed);
        if let GameMode::Cheese { target } = mode {
            state.seed_cheese(target, seed);
        }
        let mut practice = None;
        if let GameMode::Practice { pack } = mode {
            let (run, first) = PracticeRun::new(pack, seed);
            state = first;
            practice = Some(run);
        }
        Self {
            mode,
            practice,
            state,
            start_time: now,
            last_frame: now,
            paused_at: None,
            paused_total: Duration::from_secs(0),
            game_over_time: None,
            game_over_ms: None,
            time_up: false,
        }
    }

    /// Delays play until the READY / GO caption has run.
    pub fn arm_countdown(&mut self, now: Instant) {
        self.start_time = now + READY_GO;
        self.last_frame = self.start_time;
    }

    /// The caption showing at `now`, if play has not started yet.
    pub fn ready_go(&self, now: Instant) -> Option<(ReadyGo, Duration)> {
        ready_go(self.start_time, self.paused_at.unwrap_or(now))
    }

    pub fn elapsed_ms(&self, now: Instant) -> u64 {
        self.game_over_ms.unwrap_or_else(|| {
            let effective_now = self.paused_at.unwrap_or(now);
            let elapsed = effective_now
                .duration_since(self.start_time)
                .saturating_sub(self.paused_total);
            elapsed.as_millis() as u64
        })
    }

    pub fn elapsed_secs(&self, now: Instant) -> u64 {
        self.game_over_time
            .unwrap_or_else(|| self.elapsed_ms(now) / 1000)
    }

    pub fn remaining_ms(&self, now: Instant) -> Option<u64> {
        let limit_ms = self.mode.time_limit_secs()?.saturating_mul(1000);
        Some(limit_ms.saturating_sub(self.elapsed_ms(now)))
    }

    pub fn pause(&mut self, now: Instant) {
        if self.paused_at.is_none() {
            self.paused_at = Some(now);
        }
    }

    pub fn resume(&mut self, now: Instant) {
        if let Some(paused_at) = self.paused_at.take() {
            if let Some(left) = self.start_time.checked_duration_since(paused_at) {
                // Paused during READY / GO: the caption picks up where it stopped.
                self.start_time = now + left;
                self.last_frame = self.start_time;
                return;
            }
            self.paused_total = self
                .paused_total
                .saturating_add(now.duration_since(paused_at));
            self.last_frame = now;
        }
    }

    pub fn apply_mode_end_if_reached(&mut self, now: Instant) -> Option<SessionEnd> {
        if let Some(limit) = self.mode.time_limit_secs()
            && self.elapsed_ms(now) >= limit.saturating_mul(1000)
        {
            self.game_over_time = Some(limit);
            self.game_over_ms = Some(limit.saturating_mul(1000));
            self.time_up = true;
            self.state.game_over = true;
            return Some(SessionEnd::TimeUp);
        }

        if let GameMode::FortyLines { target } = self.mode
            && self.state.lines >= target
        {
            let ms = self.elapsed_ms(now);
            self.game_over_ms = Some(ms);
            self.game_over_time = Some(ms / 1000);
            self.time_up = true;
            self.state.game_over = true;
            return Some(SessionEnd::GoalReached);
        }

        if let GameMode::Cheese { .. } = self.mode
            && self.state.garbage_remaining == 0
        {
            let ms = self.elapsed_ms(now);
            self.game_over_ms = Some(ms);
            self.game_over_time = Some(ms / 1000);
            self.state.game_over = true;
            return Some(SessionEnd::GoalReached);
        }

        None
    }
}

impl NetSessionState {
    pub fn new(seed: u64) -> Self {
        let now = Instant::now();
        Self {
            state: GameState::new(seed),
            start_time: now,
            last_frame: now,
            end_ms: None,
        }
    }

    /// Multiplayer rounds always count down, so every player starts together.
    pub fn arm_countdown(&mut self, now: Instant) {
        self.start_time = now + READY_GO;
        self.last_frame = self.start_time;
    }

    pub fn ready_go(&self, now: Instant) -> Option<(ReadyGo, Duration)> {
        ready_go(self.start_time, now)
    }

    pub fn elapsed_ms(&self, now: Instant) -> u64 {
        self.end_ms
            .unwrap_or_else(|| now.duration_since(self.start_time).as_millis() as u64)
    }

    pub fn elapsed_secs(&self, now: Instant) -> u64 {
        self.elapsed_ms(now) / 1000
    }

    /// Freeze the match clock; the result screen keeps showing the final time.
    pub fn finish(&mut self, now: Instant) {
        if self.end_ms.is_none() {
            self.end_ms = Some(self.elapsed_ms(now));
        }
    }
}
