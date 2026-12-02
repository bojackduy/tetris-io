//! The computer player: where to put the current piece.
//!
//! Every placement reachable by rotating, shifting and hard dropping (with or
//! without hold) is played on a copy of the game through the real rules, and
//! the resulting field is scored. The bot keeps the rightmost column open and
//! stacks the rest flat so an I piece clears four lines; when the stack gets
//! high it stops waiting and clears whatever it can.
//!
//! The four classic features (height, lines, holes, bumpiness) are the ones
//! from Yiyuan Lee's "Tetris AI: The (Near) Perfect Bot"; the weights here are
//! tuned for sending garbage rather than for surviving forever.

use crate::domain::board::{BOARD_HEIGHT, BOARD_WIDTH, Board};
use crate::domain::command::Command;
use crate::domain::events::Event;
use crate::domain::rules::{RulesConfig, step};
use crate::domain::state::GameState;

/// The column kept open for I pieces.
const WELL: usize = BOARD_WIDTH - 1;
/// Stack height from which the bot stops building and plays to survive.
const DANGER_HEIGHT: usize = 13;
/// First placements that get a second look with the next piece.
const SHORTLIST: usize = 6;

/// One way to place the current piece, played out on a copy of the game.
struct Placement {
    commands: Vec<Command>,
    after: GameState,
    /// What the placement earned: lines and attack.
    gain: f64,
    /// How good the field it leaves is.
    field: f64,
}

/// The commands that place the current piece where the bot wants it, ending
/// in a hard drop. Empty when the game is over.
pub fn plan(state: &GameState, rules: RulesConfig) -> Vec<Command> {
    if state.game_over {
        return Vec::new();
    }
    let mut first = placements(state, rules, true);
    first.sort_by(|a, b| (b.gain + b.field).total_cmp(&(a.gain + a.field)));
    first.truncate(SHORTLIST);
    // Judge each by the best the next piece can then do.
    let mut best: Option<(f64, Vec<Command>)> = None;
    for option in first {
        let follow = placements(&option.after, rules, false)
            .into_iter()
            .map(|next| next.gain + next.field)
            .fold(f64::NEG_INFINITY, f64::max);
        let value = if follow.is_finite() {
            option.gain + follow
        } else {
            option.gain + option.field - 1000.0
        };
        if best.as_ref().is_none_or(|(top, _)| value > *top) {
            best = Some((value, option.commands));
        }
    }
    best.map_or_else(|| vec![Command::HardDrop], |(_, commands)| commands)
}

fn placements(state: &GameState, rules: RulesConfig, with_hold: bool) -> Vec<Placement> {
    let danger = tallest(&column_heights(&state.board)) >= DANGER_HEIGHT;
    let mut found = Vec::new();
    for hold in [false, true] {
        if hold && !with_hold {
            break;
        }
        for turns in 0..4 {
            for shift in -(BOARD_WIDTH as i32)..=BOARD_WIDTH as i32 {
                let commands = route(hold, turns, shift);
                let mut after = state.clone();
                let events = step(&mut after, rules, 0, &commands, false);
                // A shift past the wall lands where a shorter one does.
                let moved = events.iter().filter(|e| matches!(e, Event::Moved)).count();
                if moved != shift.unsigned_abs() as usize || after.game_over {
                    continue;
                }
                found.push(Placement {
                    gain: gain(&events, danger),
                    field: field(&after.board),
                    commands,
                    after,
                });
            }
        }
    }
    found
}

fn route(hold: bool, turns: u8, shift: i32) -> Vec<Command> {
    let mut commands = Vec::with_capacity(8);
    if hold {
        commands.push(Command::Hold);
    }
    match turns {
        1 => commands.push(Command::RotateRight),
        2 => commands.push(Command::Rotate180),
        3 => commands.push(Command::RotateLeft),
        _ => {}
    }
    let sideways = if shift < 0 {
        Command::MoveLeft
    } else {
        Command::MoveRight
    };
    commands.extend(std::iter::repeat_n(sideways, shift.unsigned_abs() as usize));
    commands.push(Command::HardDrop);
    commands
}

fn gain(events: &[Event], danger: bool) -> f64 {
    let lines: u32 = events
        .iter()
        .map(|e| match e {
            Event::LinesCleared(n) => u32::from(*n),
            _ => 0,
        })
        .sum();
    let attack: u32 = events
        .iter()
        .map(|e| match e {
            Event::OutgoingGarbage(n) => *n,
            _ => 0,
        })
        .sum();
    let cleared = if danger {
        2.5 * f64::from(lines)
    } else if lines >= 4 {
        9.0
    } else {
        0.0
    };
    cleared + 1.5 * f64::from(attack)
}

fn field(board: &Board) -> f64 {
    let heights = column_heights(board);
    let top = tallest(&heights);
    let total: usize = heights.iter().sum();
    let (holes, buried) = holes(board, &heights);
    let danger = top >= DANGER_HEIGHT;
    // The well does not count as a bump while the bot is building for a quad.
    let flat = if danger { BOARD_WIDTH } else { WELL };
    let bumps: usize = heights[..flat]
        .windows(2)
        .map(|pair| pair[0].abs_diff(pair[1]))
        .sum();
    let mut value =
        -0.30 * total as f64 - 4.0 * holes as f64 - 0.3 * buried as f64 - 0.40 * bumps as f64;
    if danger {
        value -= 3.0 * (top - DANGER_HEIGHT) as f64;
    } else {
        // Filling the well without clearing wastes it.
        value -= 2.0 * heights[WELL] as f64;
    }
    value
}

fn tallest(heights: &[usize; BOARD_WIDTH]) -> usize {
    heights.iter().copied().max().unwrap_or(0)
}

/// Filled height of each column, counted from the floor.
fn column_heights(board: &Board) -> [usize; BOARD_WIDTH] {
    let cells = board.cells();
    let mut heights = [0; BOARD_WIDTH];
    for (x, height) in heights.iter_mut().enumerate() {
        if let Some(top) = (0..BOARD_HEIGHT).find(|y| cells[*y][x].is_some()) {
            *height = BOARD_HEIGHT - top;
        }
    }
    heights
}

/// Empty cells with a filled cell somewhere above them, and how many filled
/// cells sit on top of such holes.
fn holes(board: &Board, heights: &[usize; BOARD_WIDTH]) -> (usize, usize) {
    let cells = board.cells();
    let (mut holes, mut buried) = (0, 0);
    for (x, height) in heights.iter().enumerate() {
        let mut above = 0;
        for row in &cells[BOARD_HEIGHT - height..] {
            if row[x].is_some() {
                above += 1;
            } else {
                holes += 1;
                buried += above;
            }
        }
    }
    (holes, buried)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RULES: RulesConfig = RulesConfig {
        gravity_ms: 900,
        soft_drop_factor: 120,
        lock_delay_ms: 500,
        lock_reset_limit: 0,
    };

    /// Plays `pieces` placements alone; returns (pieces placed, lines, attack).
    fn play(seed: u64, pieces: u32, garbage_every: u32) -> (u32, u32, u32) {
        let mut state = GameState::new(seed);
        let (mut lines, mut attack) = (0, 0);
        for n in 0..pieces {
            if state.game_over {
                break;
            }
            if garbage_every > 0 && n % garbage_every == garbage_every - 1 {
                state.receive_garbage(1);
            }
            let commands = plan(&state, RULES);
            // Garbage waits 500 ms before it may enter; let that time pass.
            for event in step(&mut state, RULES, 600, &[], false)
                .into_iter()
                .chain(step(&mut state, RULES, 0, &commands, false))
            {
                match event {
                    Event::LinesCleared(n) => lines += u32::from(n),
                    Event::OutgoingGarbage(n) => attack += n,
                    _ => {}
                }
            }
        }
        (state.pieces_placed, lines, attack)
    }

    #[test]
    fn the_bot_survives_alone_and_sends_garbage() {
        let mut report = String::new();
        for seed in [1, 2, 3, 4, 5, 6, 7, 8] {
            let (placed, lines, attack) = play(seed, 400, 0);
            report += &format!("seed {seed}: {placed} pieces, {lines} lines, {attack} attack\n");
            assert_eq!(placed, 400, "topped out alone:\n{report}");
            assert!(attack >= 30, "too little attack:\n{report}");
        }
        println!("{report}");
    }

    #[test]
    fn the_bot_holds_out_under_steady_garbage() {
        let mut report = String::new();
        for seed in [11, 12, 13, 14] {
            // A garbage line every 4 pieces: as if an opponent sent a quad every 16.
            let (placed, lines, attack) = play(seed, 300, 4);
            report += &format!("seed {seed}: {placed} pieces, {lines} lines, {attack} attack\n");
            assert!(placed >= 150, "buried too soon:\n{report}");
        }
        println!("{report}");
    }

    #[test]
    fn a_whole_cheese_race_can_be_dug_to_the_end() {
        let mut report = String::new();
        for (seed, target) in [(21, 10), (22, 18)] {
            let mut state = GameState::new(seed);
            state.seed_cheese(target, seed);
            let mut most_rows = state.cheese_height();
            while state.garbage_remaining > 0 && !state.game_over && state.pieces_placed < 600 {
                let commands = plan(&state, RULES);
                step(&mut state, RULES, 0, &commands, false);
                most_rows = most_rows.max(state.cheese_height());
                assert!(state.cheese_height() <= state.garbage_remaining);
            }
            report += &format!(
                "{target} lines: {} left after {} pieces, game over {}, most rows at once {most_rows}\n",
                state.garbage_remaining, state.pieces_placed, state.game_over
            );
            assert_eq!(state.garbage_remaining, 0, "{report}");
            assert_eq!(most_rows, 9, "never more than nine rows at once:\n{report}");
        }
        println!("{report}");
    }

    #[test]
    fn a_plan_always_ends_in_a_hard_drop_and_places_one_piece() {
        let mut state = GameState::new(9);
        for _ in 0..50 {
            let commands = plan(&state, RULES);
            assert_eq!(commands.last(), Some(&Command::HardDrop));
            let before = state.pieces_placed;
            step(&mut state, RULES, 0, &commands, false);
            assert_eq!(state.pieces_placed, before + 1);
        }
    }
}
