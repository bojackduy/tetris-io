use std::time::{Duration, Instant};

use tetris_io::application::flow::GameMode;
use tetris_io::application::gameplay::{SinglePlayerStep, advance_single_player};
use tetris_io::application::session::{GameSessionState, NetSessionState};
use tetris_io::domain::command::Command;
use tetris_io::domain::rules::RulesConfig;

const RULES: RulesConfig = RulesConfig {
    gravity_ms: 1000,
    soft_drop_factor: 120,
    lock_delay_ms: 500,
    lock_reset_limit: 0,
};

#[test]
fn solo_clock_stops_when_the_stack_tops_out() {
    let mut session = GameSessionState::new(7, GameMode::Endless);
    let start = session.start_time;
    let mut ended_at = None;
    for piece in 1..=40u64 {
        let now = start + Duration::from_millis(piece * 100);
        let step = advance_single_player(&mut session, now, RULES, 1, &[Command::HardDrop], false);
        if step == SinglePlayerStep::Ended {
            ended_at = Some(now);
            break;
        }
    }
    let ended_at = ended_at.expect("stacking in the middle must top out");
    let at_end = session.elapsed_ms(ended_at);
    assert_eq!(at_end, ended_at.duration_since(start).as_millis() as u64);
    assert_eq!(
        session.elapsed_ms(ended_at + Duration::from_secs(30)),
        at_end,
        "clock kept running on the game-over screen"
    );
}

#[test]
fn versus_clock_stops_when_the_match_is_decided() {
    let mut session = NetSessionState::new(7);
    let start: Instant = session.start_time;
    let end = start + Duration::from_millis(12_345);
    session.finish(end);
    assert_eq!(session.elapsed_ms(end + Duration::from_secs(30)), 12_345);
    // A later call must not move the recorded end time.
    session.finish(end + Duration::from_secs(5));
    assert_eq!(session.elapsed_ms(end + Duration::from_secs(30)), 12_345);
}
