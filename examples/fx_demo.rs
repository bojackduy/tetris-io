//! Plays the in-game effects on a scripted board: a combo climbing to x9 and
//! breaking, a quad, incoming garbage and a top-out.
//!
//! `cargo run --release --example fx_demo` (any key quits; `calm` or `off` as
//! an argument picks that effects level).

use std::io;
use std::time::{Duration, Instant};

use crossterm::ExecutableCommand;
use crossterm::event::{self, Event};
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use tetris_io::adapters::fx::{FxLevel, GameFx};
use tetris_io::adapters::render::{RenderContext, render_game};
use tetris_io::domain::board::{BOARD_HEIGHT, BOARD_WIDTH};
use tetris_io::domain::command::Command;
use tetris_io::domain::piece::{Piece, PieceType};
use tetris_io::domain::rules::{RulesConfig, step};
use tetris_io::domain::state::{GameState, SPAWN_Y};

const RULES: RulesConfig = RulesConfig {
    gravity_ms: 100_000,
    soft_drop_factor: 120,
    lock_delay_ms: 500,
    lock_reset_limit: 0,
};
const BOTTOM: i32 = BOARD_HEIGHT as i32 - 1;

/// One scripted placement: what to prepare, then which piece to hard drop where.
enum Beat {
    /// Fill `rows` rows from the floor, leaving columns 3..=6 open.
    Stack(i32),
    /// Fill four rows leaving only column 0 open.
    Well,
    /// Drop a flat I into the gap (clears one row of a `Stack`).
    Flat,
    /// Drop an O in the right corner (clears nothing).
    Miss,
    /// Drop a vertical I down column 0 (a quad into a `Well`).
    Quad,
    Garbage(u32),
    /// Block the spawn so the next piece tops out.
    Choke,
}

fn play(state: &mut GameState, beat: &Beat) {
    let fill = |state: &mut GameState, rows: i32, open: std::ops::RangeInclusive<i32>| {
        for y in BOTTOM + 1 - rows..=BOTTOM {
            for x in (0..BOARD_WIDTH as i32).filter(|x| !open.contains(x)) {
                state
                    .board
                    .set(x, y, Some(PieceType::ALL[(x + y) as usize % 7]));
            }
        }
    };
    let drop = |state: &mut GameState, piece: Piece, commands: &[Command]| {
        state.active = piece;
        let mut all = commands.to_vec();
        all.push(Command::HardDrop);
        step(state, RULES, 1, &all, false);
    };
    match beat {
        Beat::Stack(rows) => fill(state, *rows, 3..=6),
        Beat::Well => fill(state, 4, 0..=0),
        Beat::Flat => drop(state, Piece::new(PieceType::I, 3, SPAWN_Y), &[]),
        Beat::Miss => drop(
            state,
            Piece::new(PieceType::O, 3, SPAWN_Y),
            &[Command::MoveRight; 5],
        ),
        Beat::Quad => {
            let mut commands = vec![Command::RotateRight];
            commands.extend([Command::MoveLeft; 8]);
            drop(state, Piece::new(PieceType::I, 3, SPAWN_Y), &commands);
        }
        Beat::Garbage(lines) => state.receive_garbage(*lines),
        Beat::Choke => {
            for y in 0..5 {
                for x in 3..7 {
                    state.board.set(x, y, Some(PieceType::S));
                }
            }
        }
    }
}

fn main() -> io::Result<()> {
    let level = match std::env::args().nth(1).as_deref() {
        Some("off") => FxLevel::Off,
        Some("calm") => FxLevel::Calm,
        _ => FxLevel::Full,
    };
    // Milliseconds between beats: a steady 2.2 pieces per second through the combo.
    let mut script: Vec<(u64, Beat)> = vec![(900, Beat::Stack(10))];
    script.extend((0..10).map(|_| (450, Beat::Flat)));
    script.extend([
        (700, Beat::Miss),
        (1300, Beat::Well),
        (500, Beat::Quad),
        (1200, Beat::Garbage(5)),
        (900, Beat::Miss),
        (1300, Beat::Choke),
        (300, Beat::Miss),
    ]);

    enable_raw_mode()?;
    io::stdout().execute(EnterAlternateScreen)?;
    let mut terminal = Terminal::new(CrosstermBackend::new(io::stdout()))?;
    let start = Instant::now();
    let mut state = GameState::new(7);
    let mut fx = GameFx::new(level, 100, start);
    let mut next = start;
    let mut beats = script.into_iter();
    let mut ended = None;
    loop {
        let now = Instant::now();
        if event::poll(Duration::from_millis(16))? && matches!(event::read()?, Event::Key(_)) {
            break;
        }
        if now >= next && ended.is_none() {
            match beats.next() {
                Some((wait, beat)) => {
                    play(&mut state, &beat);
                    next = now + Duration::from_millis(wait);
                }
                None => ended = Some(now),
            }
        }
        // Timers (garbage delay) run on real time; nothing else moves.
        step(&mut state, RULES, 16, &[], false);
        if state.game_over {
            fx.finish(false, now);
            ended.get_or_insert(now);
        }
        fx.observe(&state, now);
        terminal.draw(|f| {
            let ctx = RenderContext {
                time_ms: now.duration_since(start).as_millis() as u64,
                time_label: "Time",
                enhanced_input: true,
                ghost: false,
                grid_style: 1,
                key_presses: state.pieces_placed * 2,
                lock_delay_ms: 500,
                mode_label: "ENDLESS",
                lines_target: None,
                hide_active: state.game_over,
                restart_key: crossterm::event::KeyCode::Char('r'),
            };
            let rects = render_game(f, &state, ctx);
            fx.draw(f.buffer_mut(), &rects, &state, now);
        })?;
        if ended.is_some_and(|at| now.duration_since(at) > Duration::from_secs(2)) {
            break;
        }
    }
    disable_raw_mode()?;
    io::stdout().execute(LeaveAlternateScreen)?;
    Ok(())
}
