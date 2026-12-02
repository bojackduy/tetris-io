//! Visual effects: what they draw at fixed moments, and that they never
//! outlive their time or touch the screen when switched off.

use std::time::{Duration, Instant};

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Color;
use tetris_io::adapters::fx::{
    FxLevel, GameFx, GameRects, big_text_width, dissolve, draw_ready_go,
};
use tetris_io::adapters::menu::{MenuAnim, render_menu};
use tetris_io::adapters::render::{RenderContext, game_rects, render_game};
use tetris_io::application::flow::{GameMode, menu_items};
use tetris_io::application::session::{GameSessionState, READY_GO, ReadyGo, ready_go};
use tetris_io::domain::board::{BOARD_HEIGHT, BOARD_WIDTH, VISIBLE_START_Y};
use tetris_io::domain::command::Command;
use tetris_io::domain::events::Event;
use tetris_io::domain::piece::PieceType;
use tetris_io::domain::rules::{RulesConfig, step};
use tetris_io::domain::state::{GameState, LockRecord};

const RULES: RulesConfig = RulesConfig {
    gravity_ms: 1000,
    soft_drop_factor: 120,
    lock_delay_ms: 500,
    lock_reset_limit: 0,
};
const BOTTOM: i32 = BOARD_HEIGHT as i32 - 1;
const WHITE: Color = Color::Rgb(255, 255, 255);
const GREY: Color = Color::Rgb(106, 106, 106);

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

fn ctx() -> RenderContext {
    RenderContext {
        time_ms: 0,
        time_label: "Time",
        enhanced_input: true,
        ghost: false,
        grid_style: 1,
        key_presses: 0,
        lock_delay_ms: 500,
        mode_label: "ENDLESS",
        lines_target: None,
        hide_active: false,
        restart_key: crossterm::event::KeyCode::Char('r'),
    }
}

/// A game whose first piece is an I: flat on columns 3..=6 after a hard drop.
fn state_starting_with_i() -> GameState {
    (1..200)
        .map(GameState::new)
        .find(|state| state.active.kind == PieceType::I)
        .expect("some seed starts with I")
}

fn hard_drop(state: &mut GameState) -> Vec<Event> {
    step(state, RULES, 1, &[Command::HardDrop], false)
}

/// The playfield with `fx` drawn over it at `now`.
fn frame(
    size: (u16, u16),
    state: &GameState,
    fx: Option<&GameFx>,
    now: Instant,
) -> (Buffer, GameRects) {
    let mut terminal = Terminal::new(TestBackend::new(size.0, size.1)).expect("terminal");
    let mut rects = GameRects::default();
    terminal
        .draw(|f| {
            rects = render_game(f, state, ctx());
            if let Some(fx) = fx {
                fx.draw(f.buffer_mut(), &rects, state, now);
            }
        })
        .expect("draw");
    (terminal.backend().buffer().clone(), rects)
}

/// Screen position of a board cell.
fn at(rects: &GameRects, x: i32, y: i32) -> (u16, u16) {
    (
        rects.board.x + 2 * x as u16,
        rects.board.y + (y as usize - VISIBLE_START_Y) as u16,
    )
}

fn symbols(buf: &Buffer, rect: Rect) -> String {
    (rect.top()..rect.bottom())
        .flat_map(|y| (rect.left()..rect.right()).map(move |x| (x, y)))
        .map(|at| buf[at].symbol())
        .collect()
}

// ------------------------------------------------------------ the lock record

#[test]
fn a_placement_records_what_the_effects_need() {
    let mut state = state_starting_with_i();
    hard_drop(&mut state);
    let lock = state.last_lock.clone().expect("lock record");
    assert_eq!((lock.seq, lock.kind), (0, PieceType::I));
    assert_eq!(
        lock.cells,
        [(3, BOTTOM), (4, BOTTOM), (5, BOTTOM), (6, BOTTOM)]
    );
    assert_eq!(lock.drop_rows as i32, BOTTOM - 1, "an I spawns on row 1");
    assert!(lock.cleared_rows.is_empty() && lock.garbage_rows == 0);

    // Fill the rest of the bottom row except where the next piece lands; no clear.
    state.receive_garbage(3);
    step(
        &mut state,
        RulesConfig {
            gravity_ms: u64::MAX / 4,
            ..RULES
        },
        600,
        &[],
        false,
    );
    hard_drop(&mut state);
    let lock = state.last_lock.clone().expect("lock record");
    assert_eq!(
        (lock.seq, lock.garbage_rows),
        (1, 3),
        "garbage that entered is recorded"
    );

    let mut state = state_starting_with_i();
    for x in (0..BOARD_WIDTH as i32).filter(|x| !(3..=6).contains(x)) {
        state.board.set(x, BOTTOM, Some(PieceType::O));
    }
    hard_drop(&mut state);
    assert_eq!(
        state.last_lock.expect("lock record").cleared_rows,
        [BOTTOM as usize],
        "cleared rows are given as they were before the clear"
    );
}

// ------------------------------------------------------------------- effects

#[test]
fn effects_off_leaves_the_frame_exactly_as_rendered() {
    let t0 = Instant::now();
    let mut state = state_starting_with_i();
    let mut fx = GameFx::new(FxLevel::Off, 200, t0);
    for x in (0..BOARD_WIDTH as i32).filter(|x| !(3..=6).contains(x)) {
        state.board.set(x, BOTTOM, Some(PieceType::O));
    }
    hard_drop(&mut state);
    fx.observe(&state, t0);
    fx.finish(false, t0);
    assert_eq!(fx.finish_secs(), 0.0, "no closing animation to wait for");
    for after in [0, 30, 120, 400] {
        let (plain, _) = frame((80, 24), &state, None, t0);
        let (with_fx, _) = frame((80, 24), &state, Some(&fx), t0 + ms(after));
        assert_eq!(plain, with_fx, "{after} ms after the clear");
    }
}

#[test]
fn a_locked_piece_flashes_white_and_a_long_drop_leaves_a_fading_trail() {
    let t0 = Instant::now();
    let mut state = state_starting_with_i();
    let mut fx = GameFx::new(FxLevel::Full, 100, t0);
    hard_drop(&mut state);
    fx.observe(&state, t0);

    let i_colour = Color::Rgb(15, 155, 215);
    let (plain, rects) = frame((80, 30), &state, None, t0);
    let cell = at(&rects, 4, BOTTOM);
    assert_eq!(plain[cell].fg, i_colour);
    let above = at(&rects, 4, BOTTOM - 1);
    assert_ne!(plain[above].symbol(), "▒");

    let (early, _) = frame((80, 30), &state, Some(&fx), t0 + ms(10));
    let Color::Rgb(r, g, b) = early[cell].fg else {
        panic!("flash colour is rgb");
    };
    assert!(
        r > 150 && g > 200 && b > 230,
        "flash is near white, got {r},{g},{b}"
    );
    assert_eq!(early[above].symbol(), "▒", "trail above the piece");

    let (late, _) = frame((80, 30), &state, Some(&fx), t0 + ms(400));
    assert_eq!(late, plain, "everything has settled 0.4 s later");
}

#[test]
fn a_line_clear_flashes_the_rows_throws_sparks_and_then_is_gone() {
    let t0 = Instant::now();
    let mut state = state_starting_with_i();
    for x in (0..BOARD_WIDTH as i32).filter(|x| !(3..=6).contains(x)) {
        state.board.set(x, BOTTOM, Some(PieceType::O));
    }
    state.board.set(0, BOTTOM - 1, Some(PieceType::O));
    let mut fx = GameFx::new(FxLevel::Full, 0, t0);
    assert!(hard_drop(&mut state).contains(&Event::LinesCleared(1)));
    fx.observe(&state, t0);

    let (plain, rects) = frame((80, 24), &state, None, t0);
    let (flash, _) = frame((80, 24), &state, Some(&fx), t0 + ms(20));
    for x in 0..BOARD_WIDTH as i32 {
        let cell = at(&rects, x, BOTTOM);
        assert_eq!(
            (flash[cell].symbol(), flash[cell].fg),
            ("█", WHITE),
            "column {x}"
        );
    }
    let (mid, _) = frame((80, 24), &state, Some(&fx), t0 + ms(150));
    let sparks = symbols(&mid, rects.playfield)
        .chars()
        .filter(|c| matches!(c, '*' | '+'))
        .count();
    assert!(sparks >= 2, "sparks fly from the cleared row, saw {sparks}");

    let (calm, _) = {
        let mut calm = GameFx::new(FxLevel::Calm, 100, t0);
        calm.observe(&state, t0);
        frame((80, 24), &state, Some(&calm), t0 + ms(150))
    };
    assert_eq!(
        symbols(&calm, rects.playfield),
        symbols(&plain, rects.playfield),
        "calm: colour only"
    );

    let (late, _) = frame((80, 24), &state, Some(&fx), t0 + ms(900));
    assert_eq!(
        symbols(&late, rects.playfield),
        symbols(&plain, rects.playfield)
    );
    assert_eq!(
        late[at(&rects, 0, BOTTOM)].fg,
        plain[at(&rects, 0, BOTTOM)].fg
    );
}

#[test]
fn garbage_shakes_the_board_by_the_shake_setting_and_only_when_effects_are_full() {
    let t0 = Instant::now();
    let mut state = GameState::new(3);
    state.receive_garbage(4);
    step(
        &mut state,
        RulesConfig {
            gravity_ms: u64::MAX / 4,
            ..RULES
        },
        600,
        &[],
        false,
    );
    hard_drop(&mut state);
    assert_eq!(state.last_lock.as_ref().map(|l| l.garbage_rows), Some(4));

    let swing = |level, pct| {
        let mut fx = GameFx::new(level, pct, t0);
        fx.observe(&state, t0);
        let widest = (0..40)
            .map(|i| fx.offset(t0 + ms(i * 8)).0.abs())
            .max()
            .unwrap_or(0);
        (widest, fx.offset(t0 + ms(400)))
    };
    assert_eq!(
        swing(FxLevel::Full, 100),
        (2, (0, 0)),
        "4 lines: two columns, settled by 0.4 s"
    );
    assert_eq!(swing(FxLevel::Full, 200).0, 4);
    assert_eq!(swing(FxLevel::Full, 0).0, 0);
    assert_eq!(swing(FxLevel::Calm, 200).0, 0);

    let mut fx = GameFx::new(FxLevel::Full, 100, t0);
    fx.observe(&state, t0);
    let (plain, rects) = frame((80, 24), &state, None, t0);
    let (shaken, _) = frame((80, 24), &state, Some(&fx), t0 + ms(5));
    let corner = (rects.board_box.x, rects.board_box.y);
    assert_eq!(plain[corner].symbol(), "┏");
    assert_eq!(
        shaken[(corner.0 + 2, corner.1)].symbol(),
        "┏",
        "the board moved"
    );
    // The HUD beside it holds still, so it stays readable.
    let hud = Rect {
        width: 14,
        ..rects.playfield
    };
    assert_eq!(symbols(&shaken, hud), symbols(&plain, hud));
    assert_ne!(shaken[corner].symbol(), "┏");
}

/// A lock that cleared `cleared` rows while the shown combo is `combo`.
fn clear_with_combo(state: &mut GameState, seq: u32, cleared: usize, combo: u32, label: &str) {
    state.combo = combo + 1;
    state.last_clear_label = Some(label.to_string());
    state.last_lock = Some(LockRecord {
        seq,
        kind: PieceType::T,
        cells: [(3, BOTTOM), (4, BOTTOM), (5, BOTTOM), (4, BOTTOM - 1)],
        drop_rows: 10,
        cleared_rows: (0..cleared).map(|i| BOTTOM as usize - i).collect(),
        garbage_rows: 0,
        spin: tetris_io::domain::state::Spin::None,
        perfect_clear: false,
    });
}

/// Columns the board is off by, sampled every 4 ms for half a second.
fn swing(fx: &GameFx, t0: Instant) -> Vec<i32> {
    (0..125)
        .map(|i| fx.offset(t0 + ms(i * 4)))
        .map(|(dx, dy)| {
            assert_eq!(dy, 0, "the board never moves vertically");
            dx
        })
        .collect()
}

#[test]
fn the_board_only_moves_for_big_moments_and_never_for_long() {
    let t0 = Instant::now();
    let moved = |cleared: usize, combo: u32, label: &str| {
        let mut state = GameState::new(3);
        let mut fx = GameFx::new(FxLevel::Full, 100, t0);
        clear_with_combo(&mut state, 0, cleared, combo, label);
        fx.observe(&state, t0);
        let path = swing(&fx, t0);
        let widest = path.iter().map(|dx| dx.abs()).max().unwrap_or(0);
        let last = path
            .iter()
            .rposition(|dx| *dx != 0)
            .map_or(0, |i| (i as u64 + 1) * 4);
        (widest, last)
    };
    // Everyday placements leave the board exactly where it is.
    let mut state = state_starting_with_i();
    let mut fx = GameFx::new(FxLevel::Full, 200, t0);
    hard_drop(&mut state);
    fx.observe(&state, t0);
    assert!(
        swing(&fx, t0).iter().all(|dx| *dx == 0),
        "a hard drop does not move the board"
    );
    assert_eq!(moved(1, 0, "Single"), (0, 0));
    assert_eq!(moved(2, 1, "Double | Combo x1"), (0, 0));
    assert_eq!(moved(3, 0, "Triple"), (0, 0));

    // Big clears: one column, there and back, done in 80 ms.
    assert_eq!(moved(4, 0, "Quad | B2B x1"), (1, 80));
    assert_eq!(moved(2, 0, "T-Spin Double | B2B x1"), (1, 80));
    // Combos from x2: one punch out and back per clear, 40 ms; two columns from x7.
    assert_eq!(moved(1, 2, "Single | Combo x2"), (1, 40));
    assert_eq!(moved(1, 6, "Single | Combo x6"), (1, 40));
    assert_eq!(moved(1, 7, "Single | Combo x7"), (2, 40));
    assert_eq!(moved(1, 15, "Single | Combo x15"), (2, 40));
    // A quad inside a combo still gets the full wobble.
    assert_eq!(moved(4, 5, "Quad | B2B x1 | Combo x5"), (1, 80));

    // The punches alternate sides as the combo climbs, so a run of clears
    // rocks the board left, right, left.
    let punch = |combo: u32| {
        let mut state = GameState::new(3);
        let mut fx = GameFx::new(FxLevel::Full, 100, t0);
        clear_with_combo(&mut state, 0, 1, combo, "Single");
        fx.observe(&state, t0);
        [0, 39, 40].map(|at| fx.offset(t0 + ms(at)).0)
    };
    assert_eq!(punch(3), [1, 1, 0]);
    assert_eq!(punch(4), [-1, -1, 0]);
    assert_eq!(punch(7), [2, 2, 0]);
    assert_eq!(punch(8), [-2, -2, 0]);
    let mut state = GameState::new(3);
    clear_with_combo(&mut state, 0, 1, 3, "Single | Combo x3");
    // Calm and the shake setting switch it off.
    for (level, pct) in [(FxLevel::Calm, 200), (FxLevel::Full, 0)] {
        let mut fx = GameFx::new(level, pct, t0);
        fx.observe(&state, t0);
        assert!(swing(&fx, t0).iter().all(|dx| *dx == 0));
    }
}

#[test]
fn a_combo_shows_a_growing_counter_sets_the_frame_on_fire_and_shatters_when_it_breaks() {
    let t0 = Instant::now();
    let mut state = GameState::new(3);
    let mut fx = GameFx::new(FxLevel::Full, 0, t0);
    let digits = |buf: &Buffer, rects: &GameRects| {
        symbols(
            buf,
            Rect {
                y: rects.callout.y + 1,
                height: 3,
                ..rects.callout
            },
        )
        .chars()
        .filter(|c| "█▀▄".contains(*c))
        .count()
    };

    // Combo x1 is just the text line.
    clear_with_combo(&mut state, 0, 1, 1, "Single | Combo x1");
    fx.observe(&state, t0);
    let (buf, rects) = frame((80, 24), &state, Some(&fx), t0 + ms(300));
    assert_eq!(digits(&buf, &rects), 0);
    let quiet_frame = buf[(rects.board_box.x, rects.board_box.y + 10)].fg;

    // From x2 the counter is drawn in block digits, white at first, then its colour.
    clear_with_combo(&mut state, 1, 2, 2, "Double | Combo x2");
    let t1 = t0 + ms(500);
    fx.observe(&state, t1);
    let (pop, _) = frame((80, 24), &state, Some(&fx), t1 + ms(10));
    let (settled, _) = frame((80, 24), &state, Some(&fx), t1 + ms(400));
    assert!(digits(&settled, &rects) >= 6, "block digit for 2");
    let text = symbols(&settled, rects.callout);
    assert!(text.contains("Double") && text.contains("COMBO"), "{text}");
    let digit_cell = (rects.callout.x..rects.callout.right())
        .map(|x| (x, rects.callout.y + 1))
        .find(|at| "█▀▄".contains(settled[*at].symbol()))
        .expect("digit");
    assert_eq!(
        settled[digit_cell].fg,
        Color::Rgb(255, 215, 0),
        "x2 is gold"
    );
    let Color::Rgb(_, _, blue) = pop[(digit_cell.0 + 1, digit_cell.1)].fg else {
        panic!("rgb");
    };
    assert!(blue > 200, "it flashes white as it lands");
    assert_eq!(
        settled[(rects.board_box.x, rects.board_box.y + 10)].fg,
        quiet_frame,
        "no fire below x3"
    );

    // From x3 the frame burns and flickers; the count changes colour as it climbs.
    clear_with_combo(&mut state, 2, 1, 6, "Single | Combo x6");
    let t2 = t1 + ms(500);
    fx.observe(&state, t2);
    let wall = (rects.board_box.x, rects.board_box.y + 10);
    let (a, _) = frame((80, 24), &state, Some(&fx), t2 + ms(400));
    let (b, _) = frame((80, 24), &state, Some(&fx), t2 + ms(700));
    assert_ne!(a[wall].fg, quiet_frame);
    let frame_colours = |buf: &Buffer| -> Vec<Color> {
        (rects.board_box.top()..rects.board_box.bottom())
            .map(|y| buf[(rects.board_box.x, y)].fg)
            .collect()
    };
    assert_ne!(frame_colours(&a), frame_colours(&b), "the fire flickers");
    assert!(
        symbols(&a, rects.board).matches('\'').count()
            + symbols(&a, rects.board).matches('.').count()
            >= 2,
        "embers from x5"
    );
    let six = (rects.callout.x..rects.callout.right())
        .map(|x| (x, rects.callout.y + 1))
        .find(|at| "█▀▄".contains(a[*at].symbol()))
        .expect("digit");
    assert_eq!(a[six].fg, Color::Rgb(255, 60, 40), "x6 is red");

    // Calm: steady colour, nothing flickers or flies.
    let mut calm = GameFx::new(FxLevel::Calm, 100, t0);
    calm.observe(&state, t2);
    let (c1, _) = frame((80, 24), &state, Some(&calm), t2 + ms(400));
    let (c2, _) = frame((80, 24), &state, Some(&calm), t2 + ms(700));
    assert_eq!(c1, c2);
    assert_eq!(c1[wall].fg, Color::Rgb(255, 60, 40));
    assert!(digits(&c1, &rects) >= 6);

    // A placement that clears nothing ends it: the number bursts into pieces.
    state.combo = 0;
    let t3 = t2 + ms(1000);
    fx.observe(&state, t3);
    let (broken, _) = frame((80, 24), &state, Some(&fx), t3 + ms(120));
    assert_eq!(digits(&broken, &rects), 0, "the counter is gone");
    let shards = symbols(&broken, rects.playfield)
        .chars()
        .filter(|c| matches!(c, '*' | '+'))
        .count();
    assert!(shards >= 4, "shards fly, saw {shards}");
    assert_eq!(broken[wall].fg, quiet_frame, "the fire is out");
    let (after, _) = frame((80, 24), &state, Some(&fx), t3 + ms(1200));
    let shards = symbols(&after, rects.playfield)
        .chars()
        .filter(|c| matches!(c, '*' | '+'))
        .count();
    assert_eq!(shards, 0);
}

#[test]
fn a_high_stack_turns_the_border_red_and_back_to_back_heats_it_up() {
    let t0 = Instant::now();
    let fx = GameFx::new(FxLevel::Calm, 100, t0);
    let mut state = GameState::new(3);
    let border = |state: &GameState| {
        let (buf, rects) = frame((80, 24), state, Some(&fx), t0 + ms(50));
        buf[(rects.board_box.x, rects.board_box.y + 5)].fg
    };
    let quiet = border(&state);
    state.b2b = 2;
    assert_eq!(
        border(&state),
        Color::Rgb(255, 140, 0),
        "back-to-back x2 glows orange"
    );
    state.b2b = 0;
    state
        .board
        .set(0, VISIBLE_START_Y as i32 + 6, Some(PieceType::O));
    assert_eq!(border(&state), quiet, "six rows of air is not danger yet");
    state
        .board
        .set(0, VISIBLE_START_Y as i32 + 3, Some(PieceType::O));
    assert_eq!(
        border(&state),
        Color::Rgb(255, 70, 90),
        "stack within five rows of the top"
    );
}

#[test]
fn losing_turns_the_stack_to_stone_and_winning_drops_confetti() {
    let t0 = Instant::now();
    let mut state = state_starting_with_i();
    hard_drop(&mut state);
    let later = t0 + Duration::from_secs(5);

    let mut lost = GameFx::new(FxLevel::Full, 100, t0);
    lost.observe(&state, t0);
    lost.finish(false, later);
    assert!((0.5..1.5).contains(&lost.finish_secs()));
    let (start, rects) = frame((80, 24), &state, Some(&lost), later + ms(10));
    let block = at(&rects, 4, BOTTOM);
    assert_eq!(start[block].fg, WHITE, "the sweep starts at the floor");
    let (done, _) = frame((80, 24), &state, Some(&lost), later + ms(700));
    assert_eq!(done[block].fg, GREY);

    let confetti = |level| {
        let mut won = GameFx::new(level, 100, t0);
        won.observe(&state, t0);
        won.finish(true, later);
        let (buf, rects) = frame((80, 24), &state, Some(&won), later + ms(600));
        let (plain, _) = frame((80, 24), &state, None, later);
        let changed = symbols(&buf, rects.playfield)
            .chars()
            .zip(symbols(&plain, rects.playfield).chars())
            .filter(|(a, b)| a != b)
            .count();
        (
            changed,
            buf[(rects.board_box.x, rects.board_box.y + 5)].fg
                != plain[(rects.board_box.x, rects.board_box.y + 5)].fg,
        )
    };
    let (pieces, border) = confetti(FxLevel::Full);
    assert!(
        pieces >= 8 && border,
        "confetti over a celebrating border, saw {pieces}"
    );
    assert_eq!(confetti(FxLevel::Calm), (0, true), "calm: the border only");
}

// ---------------------------------------------------------------- READY / GO

#[test]
fn ready_go_follows_the_jstris_caption_times() {
    let t0 = Instant::now();
    let start = t0 + READY_GO;
    let phase =
        |at: u64| ready_go(start, t0 + ms(at)).map(|(phase, shown)| (phase, shown.as_millis()));
    assert_eq!(phase(0), Some((ReadyGo::Ready, 0)));
    assert_eq!(phase(899), Some((ReadyGo::Ready, 899)));
    assert_eq!(phase(900), Some((ReadyGo::Go, 0)));
    assert_eq!(phase(1799), Some((ReadyGo::Go, 899)));
    assert_eq!(phase(1800), None, "play starts 1.8 s after READY appeared");
}

#[test]
fn the_clock_starts_after_the_countdown_and_a_pause_does_not_eat_it() {
    let mut session = GameSessionState::new(7, GameMode::Endless);
    let t0 = session.start_time;
    assert_eq!(session.ready_go(t0), None, "no countdown unless armed");
    session.arm_countdown(t0);
    assert_eq!(session.elapsed_ms(t0 + ms(1700)), 0);
    assert_eq!(session.elapsed_ms(t0 + ms(2300)), 500);

    // Pause 0.5 s into READY, come back 10 s later: 1.3 s of caption is still to come.
    session.pause(t0 + ms(500));
    assert_eq!(
        session.ready_go(t0 + ms(5000)).map(|p| p.0),
        Some(ReadyGo::Ready),
        "frozen while paused"
    );
    session.resume(t0 + ms(10_500));
    assert_eq!(
        session.ready_go(t0 + ms(10_500 + 399)).map(|p| p.0),
        Some(ReadyGo::Ready)
    );
    assert_eq!(
        session.ready_go(t0 + ms(10_500 + 400)).map(|p| p.0),
        Some(ReadyGo::Go)
    );
    assert_eq!(session.ready_go(t0 + ms(10_500 + 1300)), None);
    assert_eq!(session.elapsed_ms(t0 + ms(10_500 + 1300 + 250)), 250);
}

#[test]
fn the_caption_is_drawn_over_the_board_and_the_piece_stays_hidden() {
    let state = state_starting_with_i();
    let mut terminal = Terminal::new(TestBackend::new(80, 24)).expect("terminal");
    let mut draw = |hide: bool, caption: Option<ReadyGo>| {
        let mut rects = GameRects::default();
        terminal
            .draw(|f| {
                rects = render_game(
                    f,
                    &state,
                    RenderContext {
                        hide_active: hide,
                        ..ctx()
                    },
                );
                if let Some(phase) = caption {
                    draw_ready_go(f.buffer_mut(), rects.board, phase, 0.5, FxLevel::Full);
                }
            })
            .expect("draw");
        (terminal.backend().buffer().clone(), rects)
    };
    let (shown, rects) = draw(false, None);
    let piece = at(&rects, 4, 1);
    assert_eq!(shown[piece].symbol(), "█");
    let (hidden, _) = draw(true, None);
    assert_ne!(hidden[piece].symbol(), "█", "no piece during the countdown");

    for (phase, text, scale) in [(ReadyGo::Ready, "READY", 1), (ReadyGo::Go, "GO", 2)] {
        let (buf, rects) = draw(true, Some(phase));
        let ink: Vec<u16> = (rects.board.left()..rects.board.right())
            .filter(|x| {
                (rects.board.top()..rects.board.bottom())
                    .any(|y| "█▀▄".contains(buf[(*x, y)].symbol()))
            })
            .collect();
        let width = ink.last().expect("caption") - ink[0] + 1;
        assert_eq!(
            width,
            big_text_width(text, scale),
            "{text} in block letters"
        );
        assert!(big_text_width(text, scale) <= rects.board.width);
    }
}

// --------------------------------------------------------------- transitions

#[test]
fn a_screen_change_dissolves_from_the_old_frame_to_the_new_one() {
    let area = Rect::new(0, 0, 40, 10);
    let mut old = Buffer::empty(area);
    let mut new = Buffer::empty(area);
    for y in 0..10 {
        for x in 0..40 {
            old[(x, y)].set_symbol("O");
            new[(x, y)].set_symbol("n");
        }
    }
    let at = |k: f64| {
        let mut buf = new.clone();
        dissolve(&mut buf, &old, k);
        let count = |s: &str| {
            (0..10)
                .flat_map(|y| (0..40).map(move |x| (x, y)))
                .filter(|p| buf[*p].symbol() == s)
                .count()
        };
        (count("O"), count("n"))
    };
    assert_eq!(at(0.0), (400, 0), "starts as the old screen");
    assert_eq!(at(1.0), (0, 400), "ends as the new screen");
    let (old_left, new_shown) = at(0.5);
    assert!(
        old_left > 20 && new_shown > 20 && old_left + new_shown < 400,
        "mid-way: {old_left} old, {new_shown} new, the rest crumbling"
    );
}

// ---------------------------------------------------------------------- menu

fn menu(size: (u16, u16), selected: usize, anim: MenuAnim) -> (Vec<String>, Buffer, Rect) {
    let mut terminal = Terminal::new(TestBackend::new(size.0, size.1)).expect("terminal");
    let items = menu_items(150, 40, 10, tetris_io::application::practice::Pack::Kicks);
    let mut slab = Rect::default();
    terminal
        .draw(|f| slab = render_menu(f, &items, selected, anim))
        .expect("draw");
    let buf = terminal.backend().buffer().clone();
    let lines = (0..size.1)
        .map(|y| {
            (0..size.0)
                .map(|x| buf[(x, y)].symbol())
                .collect::<String>()
        })
        .collect();
    (lines, buf, slab)
}

const TITLES: [&str; 10] = [
    "ENDLESS",
    "BLITZ",
    "40 LINES",
    "CHEESE RACE",
    "PRACTICE",
    "HOST ROOM",
    "JOIN ROOM",
    "HIGH SCORES",
    "SETTINGS",
    "QUIT",
];

#[test]
fn the_menu_at_rest_lists_every_entry_and_opens_the_selected_one() {
    for selected in 0..TITLES.len() {
        let (lines, _, slab) = menu((80, 24), selected, MenuAnim::still(selected));
        let text = lines.join("\n");
        for title in TITLES {
            assert!(
                text.contains(title),
                "{title} missing with {selected} selected:\n{text}"
            );
        }
        for group in ["SOLO", "MULTI", "MORE"] {
            assert!(text.contains(group));
        }
        // The open slab is three rows: title, what it does, and how to use it.
        assert_eq!(slab.height, 3);
        let row = |dy: u16| &lines[usize::from(slab.y + dy)];
        assert!(row(0).contains(TITLES[selected]), "{}", row(0));
        assert!(row(2).contains('⏎'), "{}", row(2));
        assert!(
            lines.iter().any(|l| l.contains("↑↓")),
            "key hints in the footer"
        );
        // Every other entry is one row, pushed in by four columns.
        let other = TITLES[(selected + 1) % TITLES.len()];
        let line = lines.iter().find(|l| l.contains(other)).expect("row");
        let column = line[..line.find(other).expect("title")].chars().count() as u16;
        assert_eq!(column, slab.x + 4 + 8, "{line}");
    }
    let (lines, _, slab) = menu((80, 24), 1, MenuAnim::still(1));
    assert!(
        lines[usize::from(slab.y + 2)].contains("◂ 2:30 ▸"),
        "adjustable value with arrows"
    );
    // Practice names its pack in words: the arrows change it, nothing is typed.
    assert!(
        lines
            .iter()
            .any(|l| l.contains("PRACTICE") && l.trim_end().ends_with("Kicks")),
        "the pack shows on the closed entry"
    );
    let (practice, _, slab) = menu((80, 24), 4, MenuAnim::still(4));
    let how = &practice[usize::from(slab.y + 2)];
    assert!(
        how.contains("◂ Kicks ▸   ⏎ play") && !how.contains("type a number"),
        "{how}"
    );
    assert!(
        lines
            .iter()
            .any(|l| l.contains("40 LINES") && l.trim_end().ends_with("40"))
    );
    assert!(
        lines.iter().any(|l| l.contains("SCORE AS MUCH AS YOU CAN")),
        "footer says what it does"
    );
}

#[test]
fn the_menu_slides_in_types_its_text_and_then_holds_still() {
    let anim = |opened: f64, selected_for: f64, previous: usize| MenuAnim {
        level: FxLevel::Full,
        opened,
        selected_for,
        previous,
    };
    let (first, _, _) = menu((80, 24), 0, anim(0.0, 0.0, 0));
    let first = first.join("\n");
    assert!(
        !first.contains("QUIT") && !first.contains("SETTINGS"),
        "slabs start off screen:\n{first}"
    );
    let (mid, _, _) = menu((80, 24), 0, anim(0.2, 0.2, 0));
    let mid = mid.join("\n");
    assert!(
        mid.contains("ENDLESS") && !mid.contains("QUIT"),
        "they arrive one after another:\n{mid}"
    );

    let (typing, _, slab) = menu((80, 24), 2, anim(5.0, 0.1, 1));
    let blurb = &typing[usize::from(slab.y + 1)];
    assert!(
        blurb.contains("clear the") && !blurb.contains("as fast as you can"),
        "typed in: {blurb}"
    );
    let (_, _, sliding) = menu((80, 24), 2, anim(5.0, 0.03, 1));
    assert!(
        sliding.x > slab.x && sliding.x < slab.x + 4,
        "30 ms in, the slab is part of the way out: {} vs {}",
        sliding.x,
        slab.x
    );
    let (typing, _, _) = menu((80, 24), 2, anim(5.0, 0.03, 1));
    let leaving = typing
        .iter()
        .find(|l| l.contains("BLITZ"))
        .expect("previous slab");
    let (rest, _, rest_slab) = menu((80, 24), 2, anim(5.0, 5.0, 1));
    let settled = rest
        .iter()
        .find(|l| l.contains("BLITZ"))
        .expect("previous slab");
    assert_ne!(leaving, settled, "the previous slab is still sliding back");
    assert!(rest[usize::from(rest_slab.y + 1)].contains("as fast as you can"));

    // Calm keeps the layout but nothing slides or types.
    let calm = MenuAnim {
        level: FxLevel::Calm,
        ..anim(0.0, 0.0, 0)
    };
    let (calm, _, _) = menu((80, 24), 0, calm);
    let (still, _, _) = menu((80, 24), 0, MenuAnim::still(0));
    assert_eq!(calm, still);
}

#[test]
fn the_menu_fits_small_and_large_terminals() {
    for size in [(80, 24), (60, 20), (40, 12), (20, 5), (140, 50), (1, 1)] {
        for selected in [0, 4, 8] {
            for level in [FxLevel::Off, FxLevel::Full] {
                let anim = MenuAnim {
                    level,
                    opened: 0.13,
                    selected_for: 0.05,
                    previous: 3,
                };
                let (lines, _, slab) = menu(size, selected, anim);
                assert_eq!(lines.len(), usize::from(size.1));
                assert!(
                    slab.right() <= size.0 && slab.bottom() <= size.1,
                    "{size:?}"
                );
            }
        }
    }
    let (lines, _, _) = menu((80, 24), 8, MenuAnim::still(8));
    assert!(
        lines.iter().any(|l| l.contains("▀▀██▀▀")),
        "the block logo fits 80x24"
    );
    let (lines, _, _) = menu((80, 16), 8, MenuAnim::still(8));
    assert!(
        !lines.iter().any(|l| l.contains("▀▀██▀▀")),
        "too short: the logo makes room"
    );
    assert!(lines.join("").contains("QUIT"));
}

#[test]
fn rects_match_where_the_playfield_is_drawn() {
    let state = GameState::new(7);
    let (buf, rects) = frame((80, 24), &state, None, Instant::now());
    assert_eq!(rects, game_rects(Rect::new(0, 0, 80, 24)));
    assert_eq!((rects.board.width, rects.board.height), (20, 20));
    assert_eq!(buf[(rects.board_box.x, rects.board_box.y)].symbol(), "┏");
    assert_eq!(
        buf[(rects.board_box.right() - 1, rects.board_box.bottom() - 1)].symbol(),
        "┛"
    );
    assert!(symbols(&buf, rects.status).contains("ENDLESS"));
    assert!(
        rects
            .playfield
            .contains((rects.callout.x, rects.callout.y).into())
    );
    assert_eq!(
        rects.bar.x + 1,
        rects.board_box.x,
        "the garbage bar hugs the board"
    );
}

// ------------------------------------------------------------------ settings

#[test]
fn effect_settings_are_saved_and_survive_the_jstris_profile() {
    use tetris_io::app::config::AppConfig;
    use tetris_io::app::storage::Storage;

    let defaults = AppConfig::default();
    assert_eq!(
        (defaults.effects, defaults.shake_pct, defaults.countdown),
        (2, 100, true)
    );

    let path = std::env::temp_dir().join(format!("tetris-io-fx-{}.db", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let storage = Storage::open(path.clone()).expect("storage");
    let mut config = AppConfig {
        effects: 1,
        shake_pct: 50,
        countdown: false,
        das_ms: 100,
        ..defaults
    };
    storage.save_config(&config).expect("save");
    let loaded = storage.load_config().expect("load").expect("config");
    assert_eq!(
        (loaded.effects, loaded.shake_pct, loaded.countdown),
        (1, 50, false)
    );
    let _ = std::fs::remove_file(&path);

    // "Apply Jstris profile" resets handling, not how the game looks.
    config.apply_jstris_profile();
    assert_eq!(config.das_ms, 133);
    assert_eq!(
        (config.effects, config.shake_pct, config.countdown),
        (1, 50, false)
    );
}
