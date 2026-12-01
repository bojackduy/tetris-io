//! Multiplayer garbage rules, checked against shipped Jstris `game.js`
//! (`addIntoGarbageQueue`, `addGarbageFromQueue`, `placeBlock`, `addGarbage`,
//! `addSolidGarbage`, `solidStartRaising`).

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::style::Color;
use tetris_io::adapters::net::Matrix;
use tetris_io::adapters::render::{
    OpponentSlot, RenderContext, SlotGrid, VersusView, render_versus, slot_grid,
};
use tetris_io::app::versus::snapshot_matrix;
use tetris_io::domain::board::{BOARD_HEIGHT, BOARD_WIDTH};
use tetris_io::domain::command::Command;
use tetris_io::domain::events::Event;
use tetris_io::domain::piece::PieceType;
use tetris_io::domain::rules::{RulesConfig, step};
use tetris_io::domain::state::GameState;

const RULES: RulesConfig = RulesConfig {
    gravity_ms: 1000,
    soft_drop_factor: 120,
    lock_delay_ms: 500,
    lock_reset_limit: 0,
};
const BOTTOM: i32 = BOARD_HEIGHT as i32 - 1;

fn versus_state(seed: u64) -> GameState {
    let mut state = GameState::new(seed);
    state.garbage_delay_ms = 500; // Jstris default `gDelay`
    state
}

/// A game whose first piece is an I: flat on columns 3..=6 after a hard drop.
fn state_starting_with_i() -> GameState {
    (1..200)
        .map(versus_state)
        .find(|state| state.active.kind == PieceType::I)
        .expect("some seed starts with I")
}

fn hard_drop(state: &mut GameState) -> Vec<Event> {
    step(state, RULES, 1, &[Command::HardDrop], false)
}

fn wait(state: &mut GameState, ms: u64) {
    // No gravity: only timers advance.
    let rules = RulesConfig {
        gravity_ms: u64::MAX / 4,
        ..RULES
    };
    step(state, rules, ms, &[], false);
}

fn garbage_cells(state: &GameState, y: i32) -> usize {
    (0..BOARD_WIDTH as i32)
        .filter(|x| state.board.is_garbage_cell(*x, y))
        .count()
}

#[test]
fn attack_waits_out_the_garbage_delay_before_entering_the_field() {
    let mut state = versus_state(3);
    state.receive_garbage(3);
    assert_eq!(state.pending_garbage(), 3);

    wait(&mut state, 499);
    hard_drop(&mut state); // 1 ms more: exactly 500 ms in the queue
    assert_eq!(
        state.pending_garbage(),
        3,
        "500 ms is not yet more than gDelay"
    );
    assert_eq!(garbage_cells(&state, BOTTOM), 0);

    wait(&mut state, 5);
    hard_drop(&mut state);
    assert_eq!(state.pending_garbage(), 0);
    let holes: Vec<Vec<i32>> = (0..3)
        .map(|i| {
            (0..BOARD_WIDTH as i32)
                .filter(|x| state.board.get(*x, BOTTOM - i).is_none())
                .collect()
        })
        .collect();
    assert!(
        holes.iter().all(|row| row.len() == 1),
        "one hole per garbage row: {holes:?}"
    );
    assert!(
        holes[0] == holes[1] && holes[1] == holes[2],
        "one attack shares one hole column"
    );
    assert_eq!(
        garbage_cells(&state, BOTTOM - 3),
        0,
        "exactly three rows were added"
    );
}

#[test]
fn a_younger_attack_stays_queued_behind_the_delay() {
    let mut state = versus_state(3);
    state.receive_garbage(2);
    wait(&mut state, 400);
    state.receive_garbage(4);
    wait(&mut state, 200);
    hard_drop(&mut state);
    assert_eq!(
        state.pending_garbage(),
        4,
        "only the 600 ms old attack entered"
    );
    assert_eq!(garbage_cells(&state, BOTTOM - 1), 9);
    assert_eq!(garbage_cells(&state, BOTTOM - 2), 0);
}

#[test]
fn a_line_clear_holds_garbage_back_until_a_placement_clears_nothing() {
    let mut state = state_starting_with_i();
    for x in (0..BOARD_WIDTH as i32).filter(|x| !(3..=6).contains(x)) {
        state.board.set(x, BOTTOM, Some(PieceType::O));
    }
    // A leftover block, so the clear is not a perfect clear (which attacks).
    state.board.set(0, BOTTOM - 1, Some(PieceType::O));
    state.receive_garbage(2);
    wait(&mut state, 600);

    let events = hard_drop(&mut state);
    assert!(events.contains(&Event::LinesCleared(1)), "{events:?}");
    assert_eq!(
        state.pending_garbage(),
        2,
        "a single sends nothing, so nothing is cancelled"
    );
    assert_eq!(
        garbage_cells(&state, BOTTOM),
        0,
        "garbage must not enter on a clearing placement"
    );

    let events = hard_drop(&mut state);
    assert!(!events.iter().any(|e| matches!(e, Event::LinesCleared(_))));
    assert_eq!(state.pending_garbage(), 0);
    assert_eq!(garbage_cells(&state, BOTTOM), 9);
}

#[test]
fn garbage_pushing_the_stack_off_the_top_does_not_end_the_game_by_itself() {
    let mut state = versus_state(3);
    for y in 0..=BOTTOM {
        state.board.set(0, y, Some(PieceType::J));
    }
    state.receive_garbage(2);
    wait(&mut state, 600);
    let events = hard_drop(&mut state);
    assert_eq!(state.pending_garbage(), 0);
    assert!(
        !state.game_over && !events.contains(&Event::GameOver),
        "Jstris only ends the game when the next piece cannot spawn"
    );
}

#[test]
fn solid_garbage_rises_one_row_now_then_one_every_three_seconds() {
    let mut state = versus_state(3);
    state.start_solid_garbage();
    hard_drop(&mut state);
    assert_eq!(
        state.board.solid_rows(),
        1,
        "profile [0, 3]: the first row is immediate"
    );
    assert!(state.board.is_solid_row(BOTTOM as usize));
    assert!((0..BOARD_WIDTH as i32).all(|x| state.board.get(x, BOTTOM).is_some()));

    wait(&mut state, 2990);
    hard_drop(&mut state);
    assert_eq!(state.board.solid_rows(), 1, "2.99 s: no second row yet");
    wait(&mut state, 3010);
    hard_drop(&mut state);
    assert_eq!(
        state.board.solid_rows(),
        3,
        "rows due at 3 s and 6 s arrive with the next lock"
    );

    // A full solid row is never cleared, and attacks stack on top of it.
    let events = hard_drop(&mut state);
    assert!(!events.iter().any(|e| matches!(e, Event::LinesCleared(_))));
    state.receive_garbage(1);
    wait(&mut state, 600);
    let solid = state.board.solid_rows() as i32;
    hard_drop(&mut state);
    let solid_now = state.board.solid_rows() as i32;
    assert_eq!(
        garbage_cells(&state, BOTTOM - solid_now),
        9,
        "attack row sits just above the solid rows"
    );
    assert!((0..BOARD_WIDTH as i32).all(|x| state.board.get(x, BOTTOM).is_some()));
    assert!(solid_now >= solid);
}

#[test]
fn solid_garbage_stops_at_twenty_rows() {
    let mut state = versus_state(3);
    state.start_solid_garbage();
    wait(&mut state, 500_000);
    // Rows already raised by a lock plus rows still waiting for one.
    assert_eq!(state.board.solid_rows() + state.solid_to_add as usize, 20);
}

// ------------------------------------------------------------ opponent boards

#[test]
fn snapshot_holds_the_visible_field_with_jstris_colour_ids() {
    let mut state = state_starting_with_i();
    state.board.set(0, BOTTOM, Some(PieceType::Z));
    state.board.set(1, BOTTOM, Some(PieceType::T));
    state.receive_garbage(1);
    wait(&mut state, 600);
    hard_drop(&mut state); // I lands on row 19 (now 18 after garbage), garbage enters below
    let matrix = snapshot_matrix(&state);
    let bottom = matrix[19];
    assert_eq!(
        bottom.iter().filter(|c| **c == 8).count(),
        9,
        "garbage is colour 8: {bottom:?}"
    );
    assert_eq!(&matrix[18][..2], &[1, 7], "Z is 1, T is 7");
    assert_eq!(&matrix[18][3..7], &[5, 5, 5, 5], "the locked I is colour 5");
    // Spawning pieces can straddle the hidden row above the field.
    let visible = state
        .active
        .blocks()
        .iter()
        .filter(|(_, y)| *y >= 1)
        .count();
    let drawn = matrix[..4].iter().flatten().filter(|c| **c != 0).count();
    assert!(
        visible > 0 && drawn == visible,
        "the falling piece is in the snapshot"
    );
}

#[test]
fn slots_follow_jstris_rows_and_adapt_to_the_terminal() {
    let grid = |rows, cols, big, shown| SlotGrid {
        rows,
        cols,
        big,
        shown,
    };
    // 80x24: 24 columns beside the playfield.
    assert_eq!(
        slot_grid(1, 24, 22),
        grid(1, 1, true, 1),
        "1v1 shows the opponent full size"
    );
    assert_eq!(slot_grid(2, 24, 22), grid(1, 2, false, 2));
    assert_eq!(
        slot_grid(3, 24, 22),
        grid(2, 2, false, 3),
        "too narrow for one row of three"
    );
    assert_eq!(
        slot_grid(5, 24, 22),
        grid(2, 2, false, 4),
        "the fifth is summarised as +1 more"
    );
    // 100 columns: 44 beside the playfield.
    assert_eq!(slot_grid(2, 44, 22), grid(1, 2, true, 2));
    assert_eq!(
        slot_grid(3, 44, 22),
        grid(1, 3, false, 3),
        "Jstris: up to 3 slots in one row"
    );
    assert_eq!(
        slot_grid(4, 44, 22),
        grid(2, 2, false, 4),
        "Jstris: 4 to 10 slots in two rows"
    );
    assert_eq!(slot_grid(7, 44, 22), grid(2, 4, false, 7));
    assert_eq!(
        slot_grid(11, 64, 22),
        grid(2, 5, false, 10),
        "three rows do not fit 22 lines"
    );
    assert_eq!(slot_grid(0, 44, 22).shown, 0);
    assert_eq!(slot_grid(3, 5, 22).shown, 0, "no room at all");
}

fn buffer_text(terminal: &Terminal<TestBackend>) -> Vec<String> {
    let buffer = terminal.backend().buffer();
    (0..buffer.area.height)
        .map(|y| {
            (0..buffer.area.width)
                .map(|x| buffer[(x, y)].symbol())
                .collect()
        })
        .collect()
}

#[test]
fn versus_screen_draws_opponent_boards_names_target_and_places() {
    let state = versus_state(7);
    let mut stack: Matrix = [[0; 10]; 20];
    stack[19] = [8, 8, 8, 0, 8, 8, 8, 8, 8, 8];
    stack[18] = [5, 5, 5, 5, 0, 0, 0, 0, 0, 0];
    let slots = [
        OpponentSlot {
            name: "Bo",
            matrix: Some(&stack),
            red_bar: 4,
            playing: true,
            place: 0,
            targeted: true,
            hit: 0.0,
            place_fresh: false,
        },
        OpponentSlot {
            name: "Cy",
            matrix: Some(&stack),
            red_bar: 0,
            playing: false,
            place: 3,
            targeted: false,
            hit: 0.0,
            place_fresh: false,
        },
        OpponentSlot {
            name: "Dee",
            matrix: None,
            red_bar: 0,
            playing: true,
            place: 0,
            targeted: false,
            hit: 0.0,
            place_fresh: false,
        },
    ];
    let ctx = RenderContext {
        time_ms: 12_340,
        time_label: "Time",
        enhanced_input: true,
        ghost: true,
        grid_style: 1,
        key_presses: 0,
        lock_delay_ms: 500,
        mode_label: "VERSUS",
        lines_target: None,
        hide_active: false,
        restart_key: crossterm::event::KeyCode::Char('r'),
    };
    let mut terminal = Terminal::new(TestBackend::new(100, 24)).expect("terminal");
    terminal
        .draw(|f| {
            render_versus(
                f,
                &state,
                ctx,
                VersusView {
                    slots: &slots,
                    place: 0,
                },
            );
        })
        .expect("draw");
    let text = buffer_text(&terminal);
    let find = |needle: &str| {
        text.iter()
            .enumerate()
            .find_map(|(y, line)| {
                line.find(needle)
                    .map(|at| (line[..at].chars().count() as u16, y as u16))
            })
            .unwrap_or_else(|| panic!("{needle:?} not on screen:\n{}", text.join("\n")))
    };
    // Three opponents at 100 columns: one row of half-block miniatures (10x10 + name).
    let (bo_x, name_y) = find("▸Bo");
    let (cy_x, cy_y) = find(" Cy");
    let (dee_x, dee_y) = find(" Dee");
    assert_eq!((cy_y, dee_y), (name_y, name_y));
    assert_eq!(
        (cy_x - bo_x, dee_x - cy_x),
        (11, 11),
        "slots are 11 columns apart"
    );
    assert!(
        text.iter().any(|line| line.contains("3rd")),
        "a finished player shows its place"
    );
    assert!(text.iter().any(|line| line.contains("Esc: Leave room")));

    let buffer = terminal.backend().buffer();
    // Bottom miniature row of Bo: rows 18/19 as one '▀' cell; column 0 = I over garbage.
    let cell = &buffer[(bo_x + 1, name_y - 1)];
    assert_eq!(cell.symbol(), "▀");
    assert_eq!(cell.fg, Color::Rgb(15, 155, 215), "upper half: I piece");
    assert_eq!(cell.bg, Color::Rgb(153, 153, 153), "lower half: garbage");
    // Red bar of 4 lines = two full cells to the left of the field.
    assert_eq!(buffer[(bo_x, name_y - 1)].symbol(), "█");
    assert_eq!(buffer[(bo_x, name_y - 2)].symbol(), "█");
    assert_eq!(buffer[(bo_x, name_y - 3)].symbol(), " ");
    // A finished board is painted grey, like Jstris colour 9.
    assert_eq!(buffer[(cy_x + 1, name_y - 1)].fg, Color::Rgb(106, 106, 106));
}

#[test]
fn one_opponent_is_drawn_full_size_on_a_standard_80x24_terminal() {
    let state = versus_state(7);
    let mut stack: Matrix = [[0; 10]; 20];
    stack[19] = [1; 10];
    let slots = [OpponentSlot {
        name: "Bo",
        matrix: Some(&stack),
        red_bar: 0,
        playing: true,
        place: 0,
        targeted: true,
        hit: 0.0,
        place_fresh: false,
    }];
    let ctx = RenderContext {
        time_ms: 0,
        time_label: "Time",
        enhanced_input: true,
        ghost: true,
        grid_style: 1,
        key_presses: 0,
        lock_delay_ms: 500,
        mode_label: "VERSUS",
        lines_target: None,
        hide_active: false,
        restart_key: crossterm::event::KeyCode::Char('r'),
    };
    let mut terminal = Terminal::new(TestBackend::new(80, 24)).expect("terminal");
    terminal
        .draw(|f| {
            render_versus(
                f,
                &state,
                ctx,
                VersusView {
                    slots: &slots,
                    place: 2,
                },
            );
        })
        .expect("draw");
    let text = buffer_text(&terminal);
    let (name_y, line) = text
        .iter()
        .enumerate()
        .find(|(_, l)| l.contains("▸Bo"))
        .expect("name");
    let x = line[..line.find("▸Bo").expect("x")].chars().count() as u16;
    let buffer = terminal.backend().buffer();
    // Full size: 20 character rows, two columns per cell.
    for dx in 1..=20 {
        assert_eq!(
            buffer[(x + dx, name_y as u16 - 1)].bg,
            Color::Rgb(215, 15, 55)
        );
    }
    assert_eq!(
        buffer[(x + 1, name_y as u16 - 20)].bg,
        Color::Rgb(26, 26, 30),
        "top row is empty"
    );
    assert!(
        text.iter().any(|l| l.contains("2nd")),
        "own place is shown on the main board"
    );
    assert!(x + 20 < 80, "the slot fits beside the playfield");
}
