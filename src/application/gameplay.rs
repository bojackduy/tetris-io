use std::time::{Duration, Instant};

use crate::domain::command::Command;
use crate::domain::events::Event;
use crate::domain::rules::{RulesConfig, step};
use crate::domain::state::GameState;
use crate::domain::timing::clamp_dt_ms;

use super::practice::Phase;
use super::session::GameSessionState;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SinglePlayerStep {
    Continue { events: Vec<Event> },
    Ended,
}

pub fn frame_dt_ms(last_frame: &mut Instant, now: Instant, max_dt_ms: u64) -> u64 {
    let dt = now.duration_since(*last_frame);
    let whole_ms = dt.as_millis() as u64;
    // Keep the fractional millisecond. Polling input faster than rendering must not slow gravity.
    *last_frame += Duration::from_millis(whole_ms);
    clamp_dt_ms(whole_ms, max_dt_ms)
}

pub fn advance_single_player(
    session: &mut GameSessionState,
    now: Instant,
    cfg: RulesConfig,
    dt_ms: u64,
    commands: &[Command],
    soft_drop_active: bool,
) -> SinglePlayerStep {
    if session.apply_mode_end_if_reached(now).is_some() {
        return SinglePlayerStep::Ended;
    }

    // Practice never ends: a drill is solved or missed, and another follows.
    let now_ms = session.elapsed_ms(now);
    if let Some(run) = session.practice.as_mut() {
        // While a result is up, or in the frame a drill is dealt, nothing moves.
        if run.advance(&mut session.state, now_ms) || run.phase != Phase::Playing {
            return SinglePlayerStep::Continue { events: Vec::new() };
        }
        let events = step(&mut session.state, cfg, dt_ms, commands, soft_drop_active);
        run.observe(&session.state, now_ms);
        return SinglePlayerStep::Continue { events };
    }

    let events = step(&mut session.state, cfg, dt_ms, commands, soft_drop_active);
    if events.iter().any(|e| matches!(e, Event::GameOver)) {
        let ms = session.elapsed_ms(now);
        session.game_over_ms = Some(ms);
        session.game_over_time = Some(ms / 1000);
        return SinglePlayerStep::Ended;
    }
    SinglePlayerStep::Continue { events }
}

pub fn advance_sim_state(
    state: &mut GameState,
    cfg: RulesConfig,
    dt_ms: u64,
    commands: &[Command],
    soft_drop_active: bool,
) -> Vec<Event> {
    step(state, cfg, dt_ms, commands, soft_drop_active)
}
