use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph},
};

use crate::adapters::fx::{
    ACCENT_BLITZ, ACCENT_CHEESE, ACCENT_ENDLESS, ACCENT_HOST, ACCENT_PRACTICE, ACCENT_SPRINT,
    GameRects, dim, rgb,
};
use crate::adapters::input::keycode_label;
use crate::adapters::net::{Matrix, ResultRow};
use crate::adapters::screens::{overlay_options, overlay_panel};
use crate::domain::{
    board::{BOARD_WIDTH, VISIBLE_HEIGHT, VISIBLE_START_Y},
    piece::{Piece, PieceType},
    rules::ghost_piece,
    state::GameState,
};

const LEFT_COL_WIDTH: u16 = 18;
const GARBAGE_BAR_WIDTH: u16 = 1;
const BOARD_BOX_WIDTH: u16 = BOARD_WIDTH as u16 * 2 + 2;
const RIGHT_COL_WIDTH: u16 = 14;
const TOTAL_PLAY_WIDTH: u16 =
    LEFT_COL_WIDTH + GARBAGE_BAR_WIDTH + BOARD_BOX_WIDTH + RIGHT_COL_WIDTH;

#[derive(Debug, Clone, Copy)]
pub struct RenderContext {
    pub time_ms: u64,
    pub time_label: &'static str,
    pub enhanced_input: bool,
    pub ghost: bool,
    pub grid_style: u8,
    pub key_presses: u32,
    pub lock_delay_ms: u64,
    pub mode_label: &'static str,
    pub lines_target: Option<u32>,
    /// READY / GO is showing: the piece and its ghost stay hidden.
    pub hide_active: bool,
    /// Shown in the hints; rebindable in Settings.
    pub restart_key: crossterm::event::KeyCode,
}

fn format_time_jstris(time_ms: u64) -> String {
    let total_secs = time_ms / 1000;
    let mins = total_secs / 60;
    let secs = total_secs % 60;
    let centis = (time_ms % 1000) / 10;
    format!("{mins}:{secs:02}.{centis:02}")
}

fn calc_pps(pieces: u32, time_ms: u64) -> f64 {
    if pieces == 0 || time_ms == 0 {
        0.0
    } else {
        f64::from(pieces) / (time_ms as f64 / 1000.0)
    }
}

fn calc_kpp(key_presses: u32, pieces: u32) -> f64 {
    if pieces == 0 {
        0.0
    } else {
        f64::from(key_presses) / f64::from(pieces)
    }
}

pub fn render_game(frame: &mut Frame, state: &GameState, ctx: RenderContext) -> GameRects {
    let area = frame.area();
    render_game_at(frame, area, state, ctx);
    game_rects(area)
}

/// Where [`render_game`] puts the parts of the playfield inside `area`.
pub fn game_rects(area: Rect) -> GameRects {
    let (left, bar, board_box, right, status) = playfield_layout(area);
    let inner = |r: Rect| Rect {
        x: r.x + 1,
        y: r.y + 1,
        width: r.width.saturating_sub(2),
        height: r.height.saturating_sub(2),
    };
    GameRects {
        playfield: Rect {
            x: left.x,
            y: left.y,
            width: right.right().saturating_sub(left.x),
            height: left.height,
        },
        board_box,
        board: inner(board_box),
        bar: inner(Rect {
            x: bar.x.saturating_sub(1),
            width: bar.width + 2,
            ..bar
        }),
        status,
        // Third block of the left column; see `render_left`.
        callout: Rect {
            x: left.x,
            y: left.y + 6,
            width: left.width,
            height: 4.min(left.height.saturating_sub(6)),
        },
    }
}

fn playfield_layout(area: Rect) -> (Rect, Rect, Rect, Rect, Rect) {
    let board_height = VISIBLE_HEIGHT as u16 + 2;
    let show_status = area.height > board_height;
    let status_h = u16::from(show_status);

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(0),
            Constraint::Length(board_height),
            Constraint::Length(status_h),
            Constraint::Min(0),
        ])
        .split(area);

    let total_w = TOTAL_PLAY_WIDTH.min(area.width);
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Min(0),
            Constraint::Length(total_w),
            Constraint::Min(0),
        ])
        .split(rows[1]);

    let columns = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length(LEFT_COL_WIDTH),
            Constraint::Length(GARBAGE_BAR_WIDTH),
            Constraint::Length(BOARD_BOX_WIDTH),
            Constraint::Length(RIGHT_COL_WIDTH),
        ])
        .split(cols[1]);

    (columns[0], columns[1], columns[2], columns[3], rows[2])
}

fn render_game_at(frame: &mut Frame, area: Rect, state: &GameState, ctx: RenderContext) {
    let (left, garbage_bar, board_area, right, status_area) = playfield_layout(area);
    render_left(frame, left, state, ctx);
    render_garbage_bar(frame, garbage_bar, state);
    render_board(frame, board_area, state, ctx);
    render_next(frame, right, state);
    if status_area.height > 0 {
        render_status_bar(frame, status_area, ctx);
    }
}

fn render_garbage_bar(frame: &mut Frame, area: Rect, state: &GameState) {
    let pending = state.pending_garbage().min(VISIBLE_HEIGHT as u32) as usize;
    let mut lines = Vec::with_capacity(VISIBLE_HEIGHT + 2);
    lines.push(Line::from(" "));
    for row in 0..VISIBLE_HEIGHT {
        let from_bottom = VISIBLE_HEIGHT - row;
        if from_bottom <= pending {
            lines.push(Line::from(Span::styled(
                "█",
                Style::default().fg(Color::Rgb(215, 15, 55)),
            )));
        } else {
            lines.push(Line::from(" "));
        }
    }
    lines.push(Line::from(" "));
    frame.render_widget(Paragraph::new(lines), area);
}

const BOX_EDGE: Color = Color::Rgb(90, 90, 104);

/// A box title as an inverted tab.
fn chip(label: &'static str) -> Span<'static> {
    Span::styled(
        label,
        Style::default()
            .fg(Color::Rgb(12, 12, 16))
            .bg(Color::Rgb(200, 200, 212))
            .add_modifier(Modifier::BOLD),
    )
}

/// The colour a mode has on the menu.
fn mode_accent(mode_label: &str) -> Color {
    rgb(match mode_label {
        "ENDLESS" => ACCENT_ENDLESS,
        "BLITZ" => ACCENT_BLITZ,
        "40 LINES" => ACCENT_SPRINT,
        "CHEESE" => ACCENT_CHEESE,
        "PRACTICE" => ACCENT_PRACTICE,
        _ => ACCENT_HOST,
    })
}

fn render_status_bar(frame: &mut Frame, area: Rect, ctx: RenderContext) {
    let input_span = if ctx.enhanced_input {
        Span::styled(
            "● ENHANCED DAS/ARR",
            Style::default().fg(Color::Rgb(89, 177, 1)),
        )
    } else {
        Span::styled(
            "▲ LEGACY INPUT (OS repeat — terminal lacks key-release)",
            Style::default()
                .fg(Color::Rgb(227, 159, 2))
                .add_modifier(Modifier::BOLD),
        )
    };
    let line = Line::from(vec![
        Span::styled(
            format!(" {} ", ctx.mode_label),
            Style::default()
                .fg(Color::Rgb(12, 12, 16))
                .bg(mode_accent(ctx.mode_label))
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw("  "),
        Span::styled(
            // A live round cannot be paused or restarted.
            if ctx.mode_label == "VERSUS" {
                "Esc: Leave room   ".to_string()
            } else if ctx.mode_label == "PRACTICE" {
                format!(
                    "{}: Retry  H: Hint  Tab: Skip  P/Esc: Pause   ",
                    keycode_label(ctx.restart_key)
                )
            } else {
                format!(
                    "{}: Restart  P/Esc: Pause   ",
                    keycode_label(ctx.restart_key)
                )
            },
            Style::default().fg(Color::DarkGray),
        ),
        input_span,
    ]);
    frame.render_widget(Paragraph::new(line).alignment(Alignment::Center), area);
}

/// What the practice panel shows next to the field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PracticeView<'a> {
    pub goal: &'a str,
    /// Two short lines on how.
    pub note: [&'a str; 2],
    /// Solved (`true`) or missed (`false`), while a result is up.
    pub result: Option<bool>,
    /// True when a finesse drill failed because extra keys were pressed.
    pub finesse_fault: bool,
    /// True for finesse drills, where the outline is the target itself.
    pub is_finesse: bool,
    /// The solution starts with the hold.
    pub hold_first: bool,
    /// Where the piece in play goes, for a player who keeps missing (or Finesse).
    pub hint: Option<[(i32, i32); 4]>,
    pub solved: u32,
    pub streak: u32,
    pub best: u32,
    pub misses: u32,
}

/// Rows of the left column above the practice panel: hold box and callout.
const PRACTICE_PANEL_TOP: u16 = 11;
const HINT_GOLD: Color = Color::Rgb(227, 159, 2);

/// A practice drill: the game as usual, with the goal and the session's
/// numbers where the live stats go, and the solution outlined when asked.
pub fn render_practice(
    frame: &mut Frame,
    state: &GameState,
    ctx: RenderContext,
    view: PracticeView,
) -> GameRects {
    let area = frame.area();
    render_game_at(frame, area, state, ctx);
    let rects = game_rects(area);
    let (left, ..) = playfield_layout(area);
    let panel = Rect {
        y: left.y + PRACTICE_PANEL_TOP.min(left.height),
        height: left.height.saturating_sub(PRACTICE_PANEL_TOP),
        ..left
    };
    frame.render_widget(Clear, panel);
    let dim = Style::default().fg(Color::Rgb(120, 120, 132));
    let bold = Style::default()
        .fg(Color::White)
        .add_modifier(Modifier::BOLD);
    let accent = Style::default()
        .fg(rgb(ACCENT_PRACTICE))
        .add_modifier(Modifier::BOLD);
    let coloured = |colour: Color| Style::default().fg(colour).add_modifier(Modifier::BOLD);
    let (first, second) = match view.result {
        Some(true) => (
            Span::styled("✓ SOLVED", coloured(Color::Rgb(89, 177, 1))),
            Span::styled("next one coming", dim),
        ),
        Some(false) if view.finesse_fault => (
            Span::styled("✗ EXTRA KEYS", coloured(Color::Rgb(215, 15, 55))),
            Span::styled("try 0 faults", dim),
        ),
        Some(false) => (
            Span::styled("✗ MISSED", coloured(Color::Rgb(215, 15, 55))),
            Span::styled("same one again", dim),
        ),
        None if view.hold_first => (
            Span::styled("hold first", coloured(HINT_GOLD)),
            Span::styled("the other piece", dim),
        ),
        None if view.hint.is_some() && !view.is_finesse => (
            Span::styled("it goes where", coloured(HINT_GOLD)),
            Span::styled("the outline is", dim),
        ),
        None => (
            Span::styled(view.note[0].to_string(), dim),
            Span::styled(view.note[1].to_string(), dim),
        ),
    };
    let row = |label: &'static str, value: String| {
        Line::from(vec![
            Span::styled(format!("{label:<8}"), dim),
            Span::styled(value, bold),
        ])
    };
    let lines = vec![
        Line::from(Span::styled("GOAL", dim)),
        Line::from(Span::styled(view.goal.to_string(), accent)),
        Line::from(first),
        Line::from(second),
        Line::default(),
        Line::from(vec![
            Span::styled(format!("{:<8}", ctx.time_label), dim),
            Span::styled(format_time_jstris(ctx.time_ms), accent),
        ]),
        row("Solved", view.solved.to_string()),
        row("Streak", view.streak.to_string()),
        row("Best", view.best.to_string()),
        row("Misses", view.misses.to_string()),
    ];
    frame.render_widget(Paragraph::new(lines), panel);

    // The outline: empty cells the piece should end on.
    if let Some(cells) = view.hint {
        let active = state.active.blocks();
        let buf = frame.buffer_mut();
        for (x, y) in cells {
            let visible = (0..BOARD_WIDTH as i32).contains(&x)
                && (VISIBLE_START_Y as i32..(VISIBLE_START_Y + VISIBLE_HEIGHT) as i32).contains(&y);
            if !visible
                || state.board.get(x, y).is_some()
                || (!ctx.hide_active && block_at(active, x, y).is_some())
            {
                continue;
            }
            let (sx, sy) = (
                rects.board.x + x as u16 * 2,
                rects.board.y + (y as usize - VISIBLE_START_Y) as u16,
            );
            for sx in [sx, sx + 1] {
                if sx < rects.board.right()
                    && sy < rects.board.bottom()
                    && let Some(cell) = buf.cell_mut((sx, sy))
                {
                    cell.set_symbol("▒");
                    cell.set_style(Style::default().fg(HINT_GOLD));
                }
            }
        }
    }
    rects
}

pub fn render_game_over(
    frame: &mut Frame,
    state: &GameState,
    ctx: RenderContext,
    selected: usize,
    title: &str,
) {
    let items = ["Retry", "Menu", "Quit"];
    render_game_over_custom(frame, state, ctx, selected, title, &items);
}

pub fn render_game_over_custom(
    frame: &mut Frame,
    state: &GameState,
    ctx: RenderContext,
    selected: usize,
    title: &str,
    items: &[&str],
) {
    let area = frame.area();
    render_game_at(frame, area, state, ctx);
    dim(frame.buffer_mut(), area, 0.72);

    let lower = title.to_lowercase();
    let color = if lower.contains("win") || lower.contains("40 lines") || lower.contains("cheese") {
        (89, 177, 1)
    } else if lower.contains("lose") || lower.contains("lost") || lower.contains("game over") {
        (215, 15, 55)
    } else {
        (227, 159, 2)
    };
    let overlay = centered_rect(
        area,
        area.width.saturating_sub(4).min(40),
        area.height.saturating_sub(2).min(13),
    );
    let inner = overlay_panel(frame, overlay, &title.to_uppercase(), color);
    let rows = stat_rows(state, ctx, true);
    let stats_w = inner.width * 60 / 100;
    let stats = Rect {
        y: inner.y + 1,
        width: stats_w,
        height: inner.height.saturating_sub(2),
        ..inner
    };
    frame.render_widget(Paragraph::new(rows), stats);
    let actions = Rect {
        x: inner.x + stats_w,
        y: inner.y + 1,
        width: inner.width - stats_w,
        height: inner.height.saturating_sub(2),
    };
    overlay_options(frame, actions, items, selected, color);
    let hint = format!("↵ select   {} restart", keycode_label(ctx.restart_key));
    hint_line(frame, inner, &hint);
}

/// The run's stats as `label value` lines for an overlay.
fn stat_rows(state: &GameState, ctx: RenderContext, with_pieces: bool) -> Vec<Line<'static>> {
    let label_style = Style::default().fg(Color::Rgb(120, 120, 132));
    let value_style = Style::default()
        .fg(Color::White)
        .add_modifier(Modifier::BOLD);
    let row = |label: &'static str, value: String| {
        Line::from(vec![
            Span::styled(format!("{label:<9}"), label_style),
            Span::styled(value, value_style),
        ])
    };
    let pps = calc_pps(state.pieces_placed, ctx.time_ms);
    let kpp = calc_kpp(ctx.key_presses, state.pieces_placed);
    let mut rows = vec![
        row(ctx.time_label, format_time_jstris(ctx.time_ms)),
        row("Lines", format!("{}", state.lines)),
    ];
    if with_pieces {
        rows.push(row("Pieces", format!("{}", state.pieces_placed)));
    }
    rows.extend([
        row("PPS", format!("{pps:.2}")),
        row("KPP", format!("{kpp:.2}")),
        row("Finesse", format!("{}", state.finesse_faults)),
        row("Attack", format!("{}", state.attack)),
        row("Score", format_score_with_commas(state.score)),
    ]);
    rows
}

/// Key hints on the last row of an overlay.
fn hint_line(frame: &mut Frame, inner: Rect, hint: &str) {
    if inner.height == 0 {
        return;
    }
    let row = Rect {
        y: inner.bottom() - 1,
        height: 1,
        ..inner
    };
    frame.render_widget(
        Paragraph::new(Span::styled(
            hint,
            Style::default().fg(Color::Rgb(120, 120, 132)),
        )),
        row,
    );
}

pub fn render_pause(frame: &mut Frame, state: &GameState, ctx: RenderContext, selected: usize) {
    let area = frame.area();
    render_game_at(frame, area, state, ctx);
    dim(frame.buffer_mut(), area, 0.72);

    let color = (227, 159, 2);
    let overlay = centered_rect(
        area,
        area.width.saturating_sub(4).min(30),
        area.height.saturating_sub(2).min(16),
    );
    let inner = overlay_panel(frame, overlay, "PAUSED", color);
    let rows = stat_rows(state, ctx, false);
    let stats_h = rows.len() as u16;
    let stats = Rect {
        y: inner.y + 1,
        height: stats_h.min(inner.height.saturating_sub(1)),
        ..inner
    };
    frame.render_widget(Paragraph::new(rows), stats);
    let actions = Rect {
        y: stats.bottom() + 1,
        height: inner.bottom().saturating_sub(stats.bottom() + 2),
        ..inner
    };
    overlay_options(frame, actions, &["Resume", "Menu", "Quit"], selected, color);
    let hint = format!("P/Esc resume   {} restart", keycode_label(ctx.restart_key));
    hint_line(frame, inner, &hint);
}

fn render_left(frame: &mut Frame, area: Rect, state: &GameState, ctx: RenderContext) {
    let dim_header = Style::default().fg(Color::Rgb(120, 120, 132));
    let val_style = Style::default()
        .fg(Color::White)
        .add_modifier(Modifier::BOLD);

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(5), // Hold box
            Constraint::Length(1), // Spacer
            Constraint::Length(4), // Clear / Combo / B2B callout
            Constraint::Length(1), // Spacer
            Constraint::Min(9),    // Jstris live stats
        ])
        .split(area);

    // Hold box (dimmed when hold is already used this turn, matching Jstris)
    let hold_block = Block::default()
        .title(chip(" HOLD "))
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(BOX_EDGE));
    let hold_inner = hold_block.inner(chunks[0]);
    frame.render_widget(hold_block, chunks[0]);
    let hold_lines = if state.hold_used {
        piece_preview_lines_compact(state.hold, true)
    } else {
        piece_preview_lines_compact(state.hold, false)
    };
    frame.render_widget(Paragraph::new(hold_lines), hold_inner);

    // Clear / Spin / B2B / Combo callout
    let mut callout_lines = Vec::new();
    if let Some(label) = &state.last_clear_label {
        for part in label.split(" | ").take(4) {
            let color = if part.contains("Perfect") {
                Color::Rgb(227, 159, 2)
            } else if part.contains("T-Spin") {
                Color::Rgb(175, 41, 138)
            } else if part.contains("B2B") {
                Color::Rgb(15, 155, 215)
            } else if part.contains("Combo") {
                Color::Rgb(89, 177, 1)
            } else {
                Color::White
            };
            callout_lines.push(Line::from(Span::styled(
                part.to_string(),
                Style::default().fg(color).add_modifier(Modifier::BOLD),
            )));
        }
    }
    frame.render_widget(Paragraph::new(callout_lines), chunks[2]);

    // Jstris live stats
    let pending_garbage = state.pending_garbage();
    let (lines_label, lines_value) = if state.garbage_remaining > 0 {
        ("Cheese", state.garbage_remaining)
    } else if let Some(target) = ctx.lines_target {
        ("Left", target.saturating_sub(state.lines))
    } else if pending_garbage > 0 {
        ("Incom", pending_garbage)
    } else {
        ("Lines", state.lines)
    };

    let pps = calc_pps(state.pieces_placed, ctx.time_ms);
    let kpp = calc_kpp(ctx.key_presses, state.pieces_placed);

    let stat_row = |label: &'static str, value: String| {
        Line::from(vec![
            Span::styled(format!("{label:<8}"), dim_header),
            Span::styled(value, val_style),
        ])
    };

    let accent = mode_accent(ctx.mode_label);
    let score_lines = vec![
        // The clock is the headline number, in the mode's colour.
        Line::from(vec![
            Span::styled(format!("{:<8}", ctx.time_label), dim_header),
            Span::styled(
                format_time_jstris(ctx.time_ms),
                Style::default().fg(accent).add_modifier(Modifier::BOLD),
            ),
        ]),
        stat_row(lines_label, format!("{lines_value}")),
        stat_row("Attack", format!("{}", state.attack)),
        stat_row("PPS", format!("{pps:.2}")),
        stat_row("KPP", format!("{kpp:.2}")),
        stat_row("Finesse", format!("{}", state.finesse_faults)),
        stat_row("Pieces", format!("{}", state.pieces_placed)),
        stat_row("Score", format_score_with_commas(state.score)),
    ];
    frame.render_widget(Paragraph::new(score_lines), chunks[4]);
}

fn render_board(frame: &mut Frame, area: Rect, state: &GameState, ctx: RenderContext) {
    let border_color = if state.pending_garbage() >= 4 {
        Color::Rgb(215, 15, 55)
    } else {
        Color::Rgb(150, 150, 165)
    };
    // The board is the heaviest thing on screen.
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Thick)
        .border_style(Style::default().fg(border_color));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let mut lines: Vec<Line> = Vec::with_capacity(VISIBLE_HEIGHT);
    let ghost_blocks = if ctx.ghost && !ctx.hide_active {
        Some(ghost_piece(state).blocks())
    } else {
        None
    };
    // Off-board cells: nothing of the piece is drawn while it is hidden.
    let active_blocks = if ctx.hide_active {
        [(-1, -1); 4]
    } else {
        state.active.blocks()
    };

    let lock_urgent = state.grounded
        && ctx.lock_delay_ms > 0
        && state.lock_delay_ms.saturating_mul(10) >= ctx.lock_delay_ms.saturating_mul(7);

    for (row_idx, y) in
        (VISIBLE_START_Y as i32..(VISIBLE_START_Y + VISIBLE_HEIGHT) as i32).enumerate()
    {
        let mut spans: Vec<Span> = Vec::with_capacity(BOARD_WIDTH);
        for x in 0..BOARD_WIDTH as i32 {
            let active_kind = block_at(active_blocks, x, y).map(|_| state.active.kind);
            let ghost_kind = ghost_blocks
                .and_then(|blocks| block_at(blocks, x, y))
                .map(|_| state.active.kind);
            let filled_kind = state.board.get(x, y);

            let span = if let Some(kind) = active_kind {
                let glyph = if lock_urgent { "▓▓" } else { "██" };
                let style = if lock_urgent {
                    Style::default()
                        .fg(piece_color(kind))
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(piece_color(kind))
                };
                Span::styled(glyph, style)
            } else if let Some(kind) = filled_kind {
                let color = if state.board.is_solid_row(y as usize) {
                    solid_color()
                } else if state.board.is_garbage_cell(x, y) {
                    garbage_color()
                } else {
                    piece_color(kind)
                };
                Span::styled("██", Style::default().fg(color))
            } else if let Some(kind) = ghost_kind {
                Span::styled(
                    "░░",
                    Style::default()
                        .fg(piece_color(kind))
                        .add_modifier(Modifier::DIM),
                )
            } else {
                empty_grid_span(ctx.grid_style, row_idx)
            };
            spans.push(span);
        }
        lines.push(Line::from(spans));
    }

    let board = Paragraph::new(lines);
    frame.render_widget(board, inner);
}

fn empty_grid_span(grid_style: u8, row_idx: usize) -> Span<'static> {
    let style = Style::default()
        .fg(Color::DarkGray)
        .add_modifier(Modifier::DIM);
    match grid_style {
        0 => Span::raw("  "),
        1 => Span::styled("· ", style),
        2 => {
            if row_idx.is_multiple_of(2) {
                Span::styled("· ", style)
            } else {
                Span::raw("  ")
            }
        }
        3 => Span::styled("│ ", style),
        _ => Span::styled("┼─", style),
    }
}

fn piece_preview_lines_compact(kind: Option<PieceType>, dimmed: bool) -> Vec<Line<'static>> {
    let mut grid = [[false; 4]; 3];
    let mut color = Color::White;
    if let Some(kind) = kind {
        color = piece_color(kind);
        let piece = Piece {
            kind,
            rotation: crate::domain::piece::Rotation(0),
            x: 0,
            y: 0,
        };
        for (x, y) in piece.blocks() {
            if (0..4).contains(&x) && (0..3).contains(&y) {
                grid[y as usize][x as usize] = true;
            }
        }
    }

    let style = if dimmed {
        Style::default()
            .fg(Color::DarkGray)
            .add_modifier(Modifier::DIM)
    } else {
        Style::default().fg(color)
    };
    let glyph = if dimmed { "░░" } else { "██" };
    let mut lines = Vec::with_capacity(3);
    for row in &grid {
        let mut spans = Vec::with_capacity(5);
        spans.push(Span::raw("  "));
        for &cell in row {
            if cell {
                spans.push(Span::styled(glyph, style));
            } else {
                spans.push(Span::raw("  "));
            }
        }
        lines.push(Line::from(spans));
    }
    lines
}

fn render_next(frame: &mut Frame, area: Rect, state: &GameState) {
    let block = Block::default()
        .title(chip(" NEXT "))
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(BOX_EDGE));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let inner_h = inner.height as usize;
    let inner_w = inner.width as usize;
    let preview_h = 3usize;
    let preview_w = 4usize;
    let next = state.peek_next(5);

    let total_preview_h = preview_h * 5;
    let gap = if inner_h > total_preview_h {
        (inner_h - total_preview_h) / 6
    } else {
        0
    };
    let top_pad = gap;

    let mut grid: Vec<Vec<Option<PieceType>>> = vec![vec![None; preview_w]; inner_h];
    for (i, kind) in next.iter().enumerate() {
        let base_y = top_pad + i * (preview_h + gap);
        if base_y + preview_h > inner_h {
            break;
        }
        let piece = Piece {
            kind: *kind,
            rotation: crate::domain::piece::Rotation(0),
            x: 0,
            y: 0,
        };
        for (x, y) in piece.blocks() {
            if x >= 0 && x < preview_w as i32 && y >= 0 && y < preview_h as i32 {
                let gy = base_y + y as usize;
                let gx = x as usize;
                if gy < inner_h {
                    grid[gy][gx] = Some(*kind);
                }
            }
        }
    }

    let inner_w_chars = inner_w as i32;
    let preview_w_chars = (preview_w * 2) as i32;
    let pad = ((inner_w_chars - preview_w_chars).max(0) / 2) as usize;

    let mut lines: Vec<Line> = Vec::with_capacity(inner_h);
    for row in grid.iter().take(inner_h) {
        let mut spans: Vec<Span> = Vec::new();
        if pad > 0 {
            spans.push(Span::raw(" ".repeat(pad)));
        }
        for cell in row.iter().take(preview_w) {
            if let Some(kind) = cell {
                spans.push(Span::styled("██", Style::default().fg(piece_color(*kind))));
            } else {
                spans.push(Span::raw("  "));
            }
        }
        lines.push(Line::from(spans));
    }

    let widget = Paragraph::new(lines);
    frame.render_widget(widget, inner);
}

fn block_at(blocks: [(i32, i32); 4], x: i32, y: i32) -> Option<()> {
    for (bx, by) in blocks {
        if bx == x && by == y {
            return Some(());
        }
    }
    None
}

fn piece_color(kind: PieceType) -> Color {
    // Exact Jstris default palette from shipped game.js GameCore.colors.
    match kind {
        PieceType::I => Color::Rgb(15, 155, 215), // #0F9BD7
        PieceType::O => Color::Rgb(227, 159, 2),  // #E39F02
        PieceType::T => Color::Rgb(175, 41, 138), // #AF298A
        PieceType::S => Color::Rgb(89, 177, 1),   // #59B101
        PieceType::Z => Color::Rgb(215, 15, 55),  // #D70F37
        PieceType::J => Color::Rgb(33, 65, 198),  // #2141C6
        PieceType::L => Color::Rgb(227, 91, 2),   // #E35B02
    }
}

fn garbage_color() -> Color {
    Color::Rgb(153, 153, 153) // #999999
}

fn solid_color() -> Color {
    Color::Rgb(106, 106, 106) // #6A6A6A
}

fn format_score_with_commas(score: u32) -> String {
    let s = score.to_string();
    let mut result = String::new();
    for (i, c) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            result.insert(0, ',');
        }
        result.insert(0, c);
    }
    result
}

fn centered_rect(area: Rect, width: u16, height: u16) -> Rect {
    let width = width.min(area.width);
    let height = height.min(area.height);
    let x = area
        .x
        .saturating_add((area.width.saturating_sub(width)) / 2);
    let y = area
        .y
        .saturating_add((area.height.saturating_sub(height)) / 2);
    Rect {
        x,
        y,
        width,
        height,
    }
}

// ------------------------------------------------------------- multiplayer

/// Columns between the main playfield and the opponent slots.
const SLOT_MARGIN: u16 = 1;
/// Slots sit side by side: each one's red-bar column separates it from the last.
const SLOT_GAP: u16 = 0;
const SLOT_FIELD_ROWS: usize = 20;
const SLOT_FIELD_COLS: usize = 10;

/// Another player's board in the room view (a Jstris "slot").
#[derive(Debug, Clone, Copy)]
pub struct OpponentSlot<'a> {
    pub name: &'a str,
    pub matrix: Option<&'a Matrix>,
    pub red_bar: u8,
    pub playing: bool,
    /// Place once out of the round; 0 while playing or not in the round.
    pub place: u32,
    /// The local player's attacks currently go to this slot.
    pub targeted: bool,
    /// 0..1 while an attack of the local player is landing here.
    pub hit: f32,
    /// The place was just decided: it is drawn inverted for a moment.
    pub place_fresh: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct VersusView<'a> {
    pub slots: &'a [OpponentSlot<'a>],
    /// The local player's place once out of the round; 0 while playing.
    pub place: u32,
}

/// What the round-results overlay shows.
#[derive(Debug, Clone, Copy)]
pub struct ResultsView<'a> {
    pub results: &'a [ResultRow],
    pub my_cid: u32,
    pub selected: usize,
    pub items: &'a [&'a str],
}

/// How the opponent slots are arranged beside the main board.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlotGrid {
    pub rows: u16,
    pub cols: u16,
    /// Full-size cells (2x1 characters) instead of half-block miniatures.
    pub big: bool,
    /// Slots that fit; the rest are summarised as "+N more".
    pub shown: usize,
}

impl SlotGrid {
    /// Width and height of one slot: red bar + field, and a name row below.
    pub fn slot_size(self) -> (u16, u16) {
        if self.big {
            (1 + 2 * SLOT_FIELD_COLS as u16, SLOT_FIELD_ROWS as u16 + 1)
        } else {
            (1 + SLOT_FIELD_COLS as u16, SLOT_FIELD_ROWS as u16 / 2 + 1)
        }
    }

    pub fn width(self) -> u16 {
        match self.cols {
            0 => 0,
            cols => cols * (self.slot_size().0 + SLOT_GAP) - SLOT_GAP,
        }
    }
}

/// Jstris `GameSlots.numRows`: 1 row up to 3 slots, 2 up to 10, 3 up to 39, then 4.
fn jstris_slot_rows(slots: usize) -> u16 {
    match slots {
        0..=3 => 1,
        4..=10 => 2,
        11..=39 => 3,
        _ => 4,
    }
}

/// Jstris `GameSlots.setup` for a character grid: Jstris's row count, the largest
/// slot size that shows everyone, and more rows when the terminal is too narrow.
pub fn slot_grid(slots: usize, width: u16, height: u16) -> SlotGrid {
    let none = SlotGrid {
        rows: 0,
        cols: 0,
        big: false,
        shown: 0,
    };
    if slots == 0 {
        return none;
    }
    for big in [true, false] {
        let probe = SlotGrid { big, ..none };
        let (slot_w, slot_h) = probe.slot_size();
        let fit_cols = (width + SLOT_GAP) / (slot_w + SLOT_GAP);
        let fit_rows = height / slot_h;
        if fit_cols == 0 || fit_rows == 0 {
            continue;
        }
        let cols_for = |rows: u16| (slots as u16).div_ceil(rows);
        let mut rows = jstris_slot_rows(slots).min(fit_rows);
        while cols_for(rows) > fit_cols && rows < fit_rows {
            rows += 1;
        }
        let cols = cols_for(rows).min(fit_cols);
        let shown = usize::from(rows * cols).min(slots);
        if shown == slots || !big {
            return SlotGrid {
                rows,
                cols,
                big,
                shown,
            };
        }
    }
    none
}

fn slot_cell_color(id: u8, alive: bool) -> Option<Color> {
    // Jstris paints a finished board with colour 9.
    let color = match id {
        0 => return None,
        _ if !alive => solid_color(),
        1 => piece_color(PieceType::Z),
        2 => piece_color(PieceType::L),
        3 => piece_color(PieceType::O),
        4 => piece_color(PieceType::S),
        5 => piece_color(PieceType::I),
        6 => piece_color(PieceType::J),
        7 => piece_color(PieceType::T),
        8 => garbage_color(),
        _ => solid_color(),
    };
    Some(color)
}

/// Jstris `Game.getPlaceColor`.
pub fn place_label(place: u32) -> (String, Color) {
    let suffix = match (place % 10, place % 100) {
        (_, 11..=13) => "th",
        (1, _) => "st",
        (2, _) => "nd",
        (3, _) => "rd",
        _ => "th",
    };
    let color = match place {
        1 => Color::Yellow,
        2 => Color::Rgb(255, 165, 0),
        3 => Color::Rgb(252, 109, 61),
        _ => Color::Rgb(0, 191, 255),
    };
    (format!("{place}{suffix}"), color)
}

fn render_slot(frame: &mut Frame, area: Rect, slot: &OpponentSlot, big: bool) {
    const EMPTY: Color = Color::Rgb(26, 26, 30);
    const RED: Color = Color::Rgb(215, 15, 55);
    let alive = slot.playing || slot.place == 0;
    let cell = |row: usize, col: usize| {
        slot.matrix
            .and_then(|m| slot_cell_color(m[row][col], alive))
            .unwrap_or(EMPTY)
    };
    let red = |row: usize| SLOT_FIELD_ROWS - row <= usize::from(slot.red_bar);
    let mut lines: Vec<Line> = Vec::new();
    if big {
        for row in 0..SLOT_FIELD_ROWS {
            let mut spans = vec![Span::styled(
                if red(row) { "█" } else { " " },
                Style::default().fg(RED),
            )];
            spans.extend(
                (0..SLOT_FIELD_COLS)
                    .map(|col| Span::styled("  ", Style::default().bg(cell(row, col)))),
            );
            lines.push(Line::from(spans));
        }
    } else {
        for row in (0..SLOT_FIELD_ROWS).step_by(2) {
            let bar = match (red(row), red(row + 1)) {
                (true, _) => "█",
                (false, true) => "▄",
                _ => " ",
            };
            let mut spans = vec![Span::styled(bar, Style::default().fg(RED))];
            spans.extend((0..SLOT_FIELD_COLS).map(|col| {
                Span::styled(
                    "▀",
                    Style::default().fg(cell(row, col)).bg(cell(row + 1, col)),
                )
            }));
            lines.push(Line::from(spans));
        }
    }
    let name_width = usize::from(area.width.saturating_sub(1));
    let name: String = slot.name.chars().take(name_width).collect();
    let name = if slot.targeted {
        Span::styled(
            format!("▸{name}"),
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        )
    } else {
        let color = if alive { Color::Gray } else { Color::DarkGray };
        Span::styled(format!(" {name}"), Style::default().fg(color))
    };
    lines.push(Line::from(name));
    frame.render_widget(Paragraph::new(lines), area);
    if slot.hit > 0.0 {
        // The local player's attack lands: the whole slot flashes.
        let buf = frame.buffer_mut();
        for y in area.top()..area.bottom() {
            for x in area.left()..area.right() {
                crate::adapters::fx::tint(
                    buf,
                    i32::from(x),
                    i32::from(y),
                    (255, 90, 110),
                    f64::from(slot.hit) * 0.7,
                );
            }
        }
    }

    if slot.place > 0 {
        let (text, color) = place_label(slot.place);
        let field_w = area.width.saturating_sub(1);
        let field_h = area.height.saturating_sub(1);
        let slam = if slot.place_fresh { 4 } else { 2 };
        let width = (text.chars().count() as u16 + slam).min(field_w);
        let (label_fg, label_bg) = if slot.place_fresh {
            (Color::Black, color)
        } else {
            (color, Color::Black)
        };
        // Jstris `printSlotPlace` writes the place at 77% of the field height.
        let label = Rect {
            x: area.x + 1 + field_w.saturating_sub(width) / 2,
            y: area.y + field_h * 77 / 100,
            width,
            height: 1,
        };
        frame.render_widget(
            Paragraph::new(Span::styled(
                text,
                Style::default()
                    .fg(label_fg)
                    .bg(label_bg)
                    .add_modifier(Modifier::BOLD),
            ))
            .alignment(Alignment::Center)
            .style(Style::default().bg(label_bg)),
            label,
        );
    }
}

/// The local game with the other players' boards beside it.
pub fn render_versus(
    frame: &mut Frame,
    state: &GameState,
    ctx: RenderContext,
    view: VersusView,
) -> GameRects {
    let area = frame.area();
    let board_height = VISIBLE_HEIGHT as u16 + 2;
    let grid = slot_grid(
        view.slots.len(),
        area.width.saturating_sub(TOTAL_PLAY_WIDTH + SLOT_MARGIN),
        board_height.min(area.height),
    );
    let slots_w = grid.width();
    let total = TOTAL_PLAY_WIDTH
        + if slots_w > 0 {
            SLOT_MARGIN + slots_w
        } else {
            0
        };
    let main = Rect {
        x: area.x + area.width.saturating_sub(total) / 2,
        y: area.y,
        width: TOTAL_PLAY_WIDTH.min(area.width),
        height: area.height,
    };
    render_game_at(frame, main, state, ctx);
    let (_, _, board_area, _, _) = playfield_layout(main);

    if view.place > 0 {
        let (text, color) = place_label(view.place);
        let banner = centered_rect(board_area, 12, 3);
        frame.render_widget(Clear, banner);
        frame.render_widget(
            Paragraph::new(Span::styled(
                text,
                Style::default().fg(color).add_modifier(Modifier::BOLD),
            ))
            .alignment(Alignment::Center)
            .block(
                Block::default()
                    .borders(Borders::ALL)
                    .border_type(BorderType::Rounded)
                    .border_style(Style::default().fg(color)),
            ),
            banner,
        );
    }

    let (slot_w, slot_h) = grid.slot_size();
    let origin_x = main.x + TOTAL_PLAY_WIDTH + SLOT_MARGIN;
    for (index, slot) in view.slots.iter().take(grid.shown).enumerate() {
        let (row, col) = (index as u16 / grid.cols, index as u16 % grid.cols);
        let rect = Rect {
            x: origin_x + col * (slot_w + SLOT_GAP),
            y: board_area.y + row * slot_h,
            width: slot_w,
            height: slot_h,
        };
        if rect.right() <= area.right() && rect.bottom() <= area.bottom() {
            render_slot(frame, rect, slot, grid.big);
        }
    }
    let hidden = view.slots.len() - grid.shown;
    if hidden > 0 && board_area.bottom() < area.bottom() {
        let text = format!("+{hidden} more");
        let rect = Rect {
            x: origin_x.min(area.right().saturating_sub(text.len() as u16)),
            y: board_area.bottom(),
            width: (text.len() as u16).min(area.width),
            height: 1,
        };
        frame.render_widget(
            Paragraph::new(Span::styled(text, Style::default().fg(Color::DarkGray))),
            rect,
        );
    }
    game_rects(main)
}

/// The room as someone who is not playing sees it: every contestant's board
/// and no board of their own. Returns the bottom row, where chat goes.
pub fn render_watch(frame: &mut Frame, slots: &[OpponentSlot], spectating: bool) -> Rect {
    let area = frame.area();
    frame.render_widget(Clear, area);
    if area.height < 4 || area.width < 24 {
        return Rect::default();
    }
    let row = |y: u16| Rect {
        y,
        height: 1,
        ..area
    };
    let playing = slots.iter().filter(|slot| slot.playing).count();
    let dim = Style::default().fg(Color::DarkGray);
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(
                " WATCHING ",
                Style::default()
                    .fg(Color::Rgb(12, 12, 16))
                    .bg(rgb(ACCENT_HOST))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(format!("  {playing} of {} still playing", slots.len()), dim),
        ])),
        row(area.y),
    );

    let field_h = area.height - 2;
    let grid = slot_grid(slots.len(), area.width, field_h);
    let (slot_w, slot_h) = grid.slot_size();
    let x0 = area.x + area.width.saturating_sub(grid.width()) / 2;
    for (index, slot) in slots.iter().take(grid.shown).enumerate() {
        let (r, c) = (index as u16 / grid.cols, index as u16 % grid.cols);
        let rect = Rect {
            x: x0 + c * (slot_w + SLOT_GAP),
            y: area.y + 1 + r * slot_h,
            width: slot_w,
            height: slot_h,
        };
        if rect.right() <= area.right() && rect.bottom() < area.bottom() {
            render_slot(frame, rect, slot, grid.big);
        }
    }

    let hidden = slots.len() - grid.shown.min(slots.len());
    let why = if spectating {
        "You are watching: press S in the lobby to play again"
    } else {
        "You joined during this round and play the next one"
    };
    let more = if hidden > 0 {
        format!("+{hidden} more   ")
    } else {
        String::new()
    };
    let footer = row(area.bottom() - 1);
    frame.render_widget(
        Paragraph::new(Span::styled(
            format!(" {more}{why}   T chat  Esc leave"),
            dim,
        )),
        footer,
    );
    footer
}

/// What the chat row of a round shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatRow<'a> {
    /// The message being typed.
    Typing(&'a str),
    /// The newest line: someone's, or the room's own when `who` is `None`.
    Said { who: Option<&'a str>, text: &'a str },
}

/// One row of chat over the status row `at` (or the last row of the screen
/// when there is none): the newest line for a few seconds, or the field.
pub fn render_chat_row(frame: &mut Frame, at: Rect, chat: ChatRow) {
    let area = frame.area();
    if area.height == 0 || area.width < 12 {
        return;
    }
    let y = if at.height > 0 {
        at.y
    } else {
        area.bottom() - 1
    };
    let row = Rect {
        y,
        height: 1,
        ..area
    };
    frame.render_widget(Clear, row);
    let tag = |label: &'static str| {
        Span::styled(
            label,
            Style::default()
                .fg(Color::Rgb(12, 12, 16))
                .bg(rgb(ACCENT_HOST))
                .add_modifier(Modifier::BOLD),
        )
    };
    let white = Style::default().fg(Color::White);
    let dim = Style::default().fg(Color::DarkGray);
    let line = match chat {
        ChatRow::Typing(text) => {
            let hint = "  ⏎ send  Esc cancel";
            // Keep the end of a long message in view: that is where the cursor is.
            let room = usize::from(row.width).saturating_sub(8 + hint.chars().count());
            let skip = text.chars().count().saturating_sub(room);
            let shown: String = text.chars().skip(skip).collect();
            Line::from(vec![
                tag(" SAY "),
                Span::styled(format!(" {shown}▌"), white.add_modifier(Modifier::BOLD)),
                Span::styled(hint, dim),
            ])
        }
        ChatRow::Said {
            who: Some(who),
            text,
        } => Line::from(vec![
            tag(" CHAT "),
            Span::styled(format!(" {who}: "), white.add_modifier(Modifier::BOLD)),
            Span::styled(text.to_string(), white),
        ]),
        ChatRow::Said { who: None, text } => {
            Line::from(vec![tag(" CHAT "), Span::styled(format!(" {text}"), dim)])
        }
    };
    frame.render_widget(Paragraph::new(line), row);
}

fn result_time(secs: f64) -> String {
    if secs < 0.0 {
        "left".to_string()
    } else {
        format_time_jstris((secs * 1000.0).round() as u64)
    }
}

/// Round results (Jstris `Live.displayResults`): the table and its menu,
/// drawn over whatever is on screen.
pub fn render_results_overlay(frame: &mut Frame, results: ResultsView) {
    let ResultsView {
        results,
        my_cid,
        selected,
        items,
    } = results;
    let area = frame.area();
    let my_place = results
        .iter()
        .find(|r| r.cid == my_cid)
        .map_or(0, |r| r.place);
    let (title, color) = match my_place {
        0 => ("ROUND OVER".to_string(), (227, 159, 2)),
        1 => ("1ST - YOU WIN".to_string(), (89, 177, 1)),
        place => (
            format!("{} PLACE", place_label(place).0.to_uppercase()),
            (0, 150, 215),
        ),
    };
    let height = (results.len() as u16 + items.len() as u16 + 5).min(area.height);
    let overlay = centered_rect(area, area.width.saturating_sub(2).min(58), height);
    let inner = overlay_panel(frame, overlay, &title, color);

    let dim = Style::default().fg(Color::Rgb(120, 120, 132));
    let mut lines = vec![Line::from(Span::styled(
        format!(
            "{:<3}{:<16}{:>4} {:>9} {:>5} {:>5} {:>6}",
            "#", "Name", "Wins", "Time", "Sent", "Recv", "PPS"
        ),
        dim,
    ))];
    for row in results {
        let pps = if row.time_secs > 0.0 {
            format!("{:.2}", f64::from(row.pieces) / row.time_secs)
        } else {
            "-".to_string()
        };
        let name: String = row.name.chars().take(15).collect();
        let style = if row.cid == my_cid {
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(match row.place {
                1 => Color::Rgb(240, 185, 45),
                _ => Color::Rgb(190, 190, 202),
            })
        };
        lines.push(Line::from(Span::styled(
            format!(
                "{:<3}{:<16}{:>4} {:>9} {:>5} {:>5} {:>6}",
                format!("{}.", row.place),
                name,
                row.wins,
                result_time(row.time_secs),
                row.sent,
                row.received,
                pps
            ),
            style,
        )));
    }
    let table = Rect {
        height: (lines.len() as u16).min(inner.height),
        ..inner
    };
    frame.render_widget(Paragraph::new(lines), table);
    let actions = Rect {
        x: inner.x,
        y: table.bottom() + 1,
        width: 18.min(inner.width),
        height: inner.bottom().saturating_sub(table.bottom() + 2),
    };
    overlay_options(frame, actions, items, selected, color);
    hint_line(frame, inner, "↵ select   host starts the next round");
}
