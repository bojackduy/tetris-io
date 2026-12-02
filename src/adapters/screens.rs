//! Pages around the game: settings, high scores, join, lobby, save score, and
//! the panel used by in-game overlays. They share the menu's look: a coloured
//! header slab with a block-letter code, rows as slabs, and a footer bar.

use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::widgets::Clear;

use crate::adapters::fx::{
    ACCENT_HOST, ACCENT_JOIN, ACCENT_PRACTICE, ACCENT_SCORES, ACCENT_SETTINGS, BIG_TEXT_ROWS,
    FxLevel, Rgb, WHITE, big_text, big_text_width, ease_out, mix, piece_rgb, put, rgb,
};
use crate::adapters::menu::{drifting_pieces, fill, text};
use crate::domain::piece::PieceType;

const MAX_WIDTH: u16 = 84;
const MAX_HEIGHT: u16 = 30;
const MIN_CONTENT_WIDTH: u16 = 36;
const PANEL: Rgb = (22, 22, 28);
const FIELD: Rgb = (34, 34, 44);
const DIM: Rgb = (120, 120, 132);
const SOFT: Rgb = (190, 190, 202);
const WARN: Rgb = (255, 120, 90);
const GOLD: Rgb = (240, 185, 45);
const SILVER: Rgb = (190, 196, 210);
const BRONZE: Rgb = (205, 130, 80);
/// Room for a 15-character name and the cursor.
const NAME_FIELD: u16 = 20;

/// Clocks a page animates from, in seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScreenAnim {
    pub level: FxLevel,
    /// Since the page appeared.
    pub opened: f64,
    /// Since the selection last moved.
    pub moved: f64,
}

impl ScreenAnim {
    /// A page at rest: everything in place, nothing moving.
    pub fn still() -> Self {
        Self {
            level: FxLevel::Off,
            opened: 60.0,
            moved: 60.0,
        }
    }

    fn moving(self) -> bool {
        self.level == FxLevel::Full
    }

    /// On for half of every `period` seconds; always on when nothing moves.
    fn blink(self, period: f64) -> bool {
        !self.moving() || ((self.opened / period * 2.0) as u64).is_multiple_of(2)
    }

    /// Columns row `index` still has to travel as the page slides in.
    fn slide(self, index: usize, width: u16) -> u16 {
        if !self.moving() {
            return 0;
        }
        let k = ease_out((self.opened - index as f64 * 0.018) / 0.24);
        ((1.0 - k) * f64::from(width)).round() as u16
    }
}

struct Page<'a> {
    code: &'a str,
    title: &'a str,
    blurb: &'a str,
    color: Rgb,
    /// Left side of the footer bar.
    status: &'a str,
    /// Right side of the footer bar.
    hints: &'a str,
}

/// Draws the header slab and the footer bar; returns the space between them.
fn page(frame: &mut Frame, page: &Page, anim: ScreenAnim) -> Rect {
    let area = frame.area();
    frame.render_widget(Clear, area);
    let buf = frame.buffer_mut();
    let width = area.width.saturating_sub(4).min(MAX_WIDTH);
    let height = area.height.min(MAX_HEIGHT);
    if width < 8 || height < 4 {
        return Rect::default();
    }
    let x0 = area.x + (area.width - width) / 2;
    let y0 = area.y + (area.height - height) / 2;
    let tall = height >= 14;
    let head_rows = if tall { BIG_TEXT_ROWS } else { 1 };

    // Header: wipes in from the left.
    let shown = if anim.moving() {
        (ease_out(anim.opened / 0.22) * f64::from(width)).round() as u16
    } else {
        width
    };
    let head = Rect::new(x0, y0, shown, head_rows);
    fill(buf, head, mix((0, 0, 0), page.color, 0.3));
    let ink = mix(page.color, WHITE, 0.25);
    for row in 0..head_rows {
        text(
            buf,
            head,
            i32::from(x0),
            i32::from(y0 + row),
            "▌",
            page.color,
            false,
        );
    }
    let title_x = if tall {
        let code_w = f64::from(big_text_width(page.code, 1));
        let glint = (anim.opened * 1.1).rem_euclid(2.6) / 0.5 * (code_w + 8.0) - 4.0;
        let moving = anim.moving();
        let mut code = Buffer::empty(Rect::new(0, 0, big_text_width(page.code, 1), BIG_TEXT_ROWS));
        big_text(&mut code, 0, 0, page.code, 1, |_, col| {
            if !moving {
                return ink;
            }
            let near = 1.0 - ((f64::from(col) - glint).abs() / 3.0).min(1.0);
            mix(ink, WHITE, near * 0.9)
        });
        for cy in 0..code.area.height {
            for cx in 0..code.area.width {
                let cell = &code[(cx, cy)];
                let (tx, ty) = (x0 + 2 + cx, y0 + cy);
                if cell.symbol() != " " && tx < head.right() {
                    let target = &mut buf[(tx, ty)];
                    target.set_symbol(cell.symbol());
                    target.fg = cell.fg;
                }
            }
        }
        i32::from(x0 + 2 + code.area.width + 3)
    } else {
        text(
            buf,
            head,
            i32::from(x0) + 2,
            i32::from(y0),
            page.code,
            ink,
            true,
        );
        i32::from(x0) + 4 + page.code.chars().count() as i32
    };
    text(buf, head, title_x, i32::from(y0), page.title, WHITE, true);
    if tall {
        text(
            buf,
            head,
            title_x,
            i32::from(y0) + 1,
            page.blurb,
            ink,
            false,
        );
    }

    // Footer bar.
    let foot_y = y0 + height - 1;
    let foot = Rect::new(x0, foot_y, width, 1);
    fill(buf, foot, PANEL);
    text(
        buf,
        foot,
        i32::from(x0) + 1,
        i32::from(foot_y),
        page.status,
        page.color,
        true,
    );
    let hints_x = i32::from(foot.right()) - page.hints.chars().count() as i32 - 1;
    if hints_x > i32::from(x0) + page.status.chars().count() as i32 + 2 {
        text(
            buf,
            foot,
            hints_x,
            i32::from(foot_y),
            page.hints,
            DIM,
            false,
        );
    }

    let top = y0 + head_rows + 1;
    let content = Rect::new(x0, top, width, foot_y.saturating_sub(top + 1));
    // Too small to lay anything out: the header and footer are all there is.
    if content.width < MIN_CONTENT_WIDTH || content.height == 0 {
        return Rect::default();
    }
    content
}

/// Pieces drift down the margins beside the page, never through its content.
fn backdrop(frame: &mut Frame, anim: ScreenAnim) {
    let area = frame.area();
    let width = area.width.saturating_sub(4).min(MAX_WIDTH);
    let margin = (area.width - width) / 2;
    if !anim.moving() || margin < 6 {
        return;
    }
    let buf = frame.buffer_mut();
    for x in [area.x, area.right() - margin + 2] {
        let strip = Rect::new(x, area.y, margin - 2, area.height);
        drifting_pieces(buf, strip, anim.opened);
    }
}

/// One row as a slab; returns it so text can be clipped to it.
fn slab(buf: &mut Buffer, rect: Rect, color: Rgb, lit: f64) -> Rect {
    let rect = rect.intersection(buf.area);
    fill(buf, rect, mix((0, 0, 0), color, lit));
    rect
}

/// A text field with a cursor.
fn field(buf: &mut Buffer, rect: Rect, value: &str, cursor: bool) {
    let rect = rect.intersection(buf.area);
    if rect.width < 4 || rect.height == 0 {
        return;
    }
    fill(buf, rect, FIELD);
    let room = usize::from(rect.width) - 4;
    let count = value.chars().count();
    let tail: String = value.chars().skip(count.saturating_sub(room)).collect();
    let (x, y) = (i32::from(rect.x) + 2, i32::from(rect.y));
    text(buf, rect, x, y, &tail, WHITE, true);
    if cursor {
        text(
            buf,
            rect,
            x + tail.chars().count() as i32,
            y,
            "▌",
            WHITE,
            false,
        );
    }
}

fn label(buf: &mut Buffer, clip: Rect, x: u16, y: u16, s: &str) {
    text(buf, clip, i32::from(x), i32::from(y), s, DIM, false);
}

// ------------------------------------------------------------------ settings

#[derive(Debug, Clone)]
pub struct SettingRow {
    /// Section heading this row sits under; rows of one group are adjacent.
    pub group: &'static str,
    pub label: &'static str,
    pub value: String,
    /// 0..1 for values shown with a bar.
    pub gauge: Option<f32>,
    /// Left / right change the value.
    pub adjustable: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Entry {
    Group(&'static str),
    Blank,
    Item(usize),
}

/// Fits a column into `height` rows: first without blank lines, then as a
/// window that keeps the selected row in view.
fn fit(mut entries: Vec<Entry>, height: usize, selected: usize) -> Vec<Entry> {
    if entries.len() > height {
        entries.retain(|e| *e != Entry::Blank);
    }
    if entries.len() > height {
        let at = entries
            .iter()
            .position(|e| *e == Entry::Item(selected))
            .unwrap_or(0);
        let start = at.saturating_sub(height / 2).min(entries.len() - height);
        entries = entries[start..start + height].to_vec();
    }
    entries
}

pub fn render_settings(
    frame: &mut Frame,
    rows: &[SettingRow],
    selected: usize,
    capturing: bool,
    status: &str,
    anim: ScreenAnim,
) {
    let color = ACCENT_SETTINGS;
    let hints = if capturing {
        "press a key   Esc cancel"
    } else {
        "↑↓ move  ←→ change  ⏎ rebind  Esc back"
    };
    let content = page(
        frame,
        &Page {
            code: "CFG",
            title: "SETTINGS",
            blurb: "handling, keys, sound and effects",
            color,
            status,
            hints,
        },
        anim,
    );
    if content.is_empty() {
        return;
    }
    let buf = frame.buffer_mut();
    let mut columns: Vec<Vec<Entry>> = vec![Vec::new()];
    let two = content.width >= 70;
    let mut group = "";
    for (index, row) in rows.iter().enumerate() {
        if row.group != group {
            group = row.group;
            if two && group == "CONTROLS" {
                columns.push(Vec::new());
            }
            let column = columns.last_mut().expect("column");
            if !column.is_empty() {
                column.push(Entry::Blank);
            }
            if !group.is_empty() {
                column.push(Entry::Group(group));
            }
        }
        columns.last_mut().expect("column").push(Entry::Item(index));
    }
    let gap = 3;
    let col_w = (content
        .width
        .saturating_sub(gap * (columns.len() as u16 - 1)))
        / columns.len() as u16;
    let mut nth = 0;
    for (c, entries) in columns.into_iter().enumerate() {
        let x = content.x + c as u16 * (col_w + gap);
        for (line, entry) in fit(entries, usize::from(content.height), selected)
            .into_iter()
            .enumerate()
        {
            let y = content.y + line as u16;
            match entry {
                Entry::Blank => {}
                Entry::Group(name) => text(
                    buf,
                    content,
                    i32::from(x),
                    i32::from(y),
                    name,
                    mix(color, WHITE, 0.2),
                    true,
                ),
                Entry::Item(index) => {
                    let offset = anim.slide(nth, col_w).min(col_w);
                    nth += 1;
                    let rect = Rect::new(x + offset, y, col_w - offset, 1);
                    setting_row(buf, rect, &rows[index], index == selected, capturing, anim);
                }
            }
        }
    }
    backdrop(frame, anim);
}

fn setting_row(
    buf: &mut Buffer,
    rect: Rect,
    row: &SettingRow,
    selected: bool,
    capturing: bool,
    anim: ScreenAnim,
) {
    let color = ACCENT_SETTINGS;
    // The row lights up white for a moment when the selection lands on it.
    let pop = if selected && anim.moving() {
        (1.0 - anim.moved / 0.14).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let rect = slab(
        buf,
        rect,
        mix(color, WHITE, pop * 0.6),
        if selected { 0.4 } else { 0.1 },
    );
    let (x, y) = (i32::from(rect.x), i32::from(rect.y));
    let ink = if selected { WHITE } else { SOFT };
    if selected {
        text(buf, rect, x, y, "▌", color, false);
    }
    let value = if selected && capturing {
        if anim.blink(0.6) { "press a key" } else { "" }.to_string()
    } else if selected && row.adjustable {
        format!("◂ {} ▸", row.value)
    } else {
        row.value.clone()
    };
    let value_x = i32::from(rect.right()) - value.chars().count() as i32 - 2;
    // The label gives way to the value when the column is narrow.
    let label_clip = Rect {
        width: (value_x - 1 - x).clamp(0, i32::from(rect.width)) as u16,
        ..rect
    };
    text(buf, label_clip, x + 2, y, row.label, ink, selected);
    let value_ink = if selected {
        WHITE
    } else {
        mix(color, WHITE, 0.45)
    };
    text(buf, rect, value_x, y, &value, value_ink, selected);
    if let Some(level) = row.gauge {
        const CELLS: i32 = 8;
        let from = value_x - CELLS - 2;
        if from > x + 2 + row.label.chars().count() as i32 {
            let filled = (level.clamp(0.0, 1.0) * CELLS as f32).round() as i32;
            for i in 0..CELLS {
                let (symbol, ink) = if i < filled {
                    ("━", mix(color, WHITE, 0.3))
                } else {
                    ("─", (70, 70, 84))
                };
                text(buf, rect, from + i, y, symbol, ink, false);
            }
        }
    }
}

// --------------------------------------------------------------- high scores

#[derive(Debug, Clone, Copy)]
pub struct ScoreRow<'a> {
    pub name: &'a str,
    pub score: u32,
    pub lines: u32,
    pub time_secs: u64,
    pub mode: &'a str,
}

fn with_commas(n: u32) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

pub fn render_high_scores(frame: &mut Frame, rows: &[ScoreRow], anim: ScreenAnim) {
    let color = ACCENT_SCORES;
    let status = match rows.len() {
        0 => "NO RUNS YET".to_string(),
        n => format!("TOP {n}"),
    };
    let content = page(
        frame,
        &Page {
            code: "TOP",
            title: "HIGH SCORES",
            blurb: "your best runs",
            color,
            status: &status,
            hints: "Esc back",
        },
        anim,
    );
    if content.is_empty() {
        return;
    }
    let buf = frame.buffer_mut();
    let (x, w) = (content.x, content.width);
    if rows.is_empty() {
        if content.height > 1 {
            let rect = slab(buf, Rect::new(x, content.y + 1, w, 1), color, 0.1);
            text(
                buf,
                rect,
                i32::from(x) + 2,
                i32::from(rect.y),
                "Nothing here yet. Finish a game and it shows up.",
                SOFT,
                false,
            );
        }
        backdrop(frame, anim);
        return;
    }
    // Column right edges, measured from the row's left.
    let score_end = 34.min(w.saturating_sub(2));
    let lines_end = score_end + 9;
    let time_end = lines_end + 9;
    let wide = w >= time_end + 12;
    let head = |buf: &mut Buffer| {
        label(buf, content, x + 2, content.y, "#");
        label(buf, content, x + 6, content.y, "NAME");
        label(buf, content, x + score_end - 5, content.y, "SCORE");
        if wide {
            label(buf, content, x + lines_end - 5, content.y, "LINES");
            label(buf, content, x + time_end - 4, content.y, "TIME");
            label(buf, content, x + time_end + 3, content.y, "MODE");
        }
    };
    head(buf);
    let counting = if anim.moving() {
        ease_out(anim.opened / 0.7)
    } else {
        1.0
    };
    for (index, row) in rows.iter().enumerate() {
        let y = content.y + 1 + index as u16;
        if y >= content.bottom() {
            break;
        }
        let medal = match index {
            0 => GOLD,
            1 => SILVER,
            2 => BRONZE,
            _ => color,
        };
        let offset = anim.slide(index, w).min(w);
        let rect = slab(
            buf,
            Rect::new(x + offset, y, w - offset, 1),
            medal,
            if index < 3 { 0.22 } else { 0.1 },
        );
        let (rx, ry) = (i32::from(rect.x), i32::from(y));
        let top = index < 3;
        let ink = if top { WHITE } else { SOFT };
        text(buf, rect, rx, ry, "▌", medal, false);
        let rank = if index == 0 {
            "★".to_string()
        } else {
            format!("{}", index + 1)
        };
        text(buf, rect, rx + 2, ry, &rank, medal, true);
        let name: String = row.name.chars().take(15).collect();
        text(buf, rect, rx + 6, ry, &name, ink, top);
        let score = with_commas((f64::from(row.score) * counting).round() as u32);
        let sx = rx + i32::from(score_end) - score.chars().count() as i32;
        text(buf, rect, sx, ry, &score, mix(medal, WHITE, 0.5), true);
        if wide {
            let lines = row.lines.to_string();
            let lx = rx + i32::from(lines_end) - lines.len() as i32;
            text(buf, rect, lx, ry, &lines, SOFT, false);
            let time = format!("{}:{:02}", row.time_secs / 60, row.time_secs % 60);
            let tx = rx + i32::from(time_end) - time.len() as i32;
            text(buf, rect, tx, ry, &time, SOFT, false);
            text(
                buf,
                rect,
                rx + i32::from(time_end) + 3,
                ry,
                row.mode,
                DIM,
                false,
            );
        }
    }
    backdrop(frame, anim);
}

// ---------------------------------------------------------------------- join

pub fn render_join(frame: &mut Frame, input: &str, error: Option<&str>, anim: ScreenAnim) {
    let color = ACCENT_JOIN;
    let content = page(
        frame,
        &Page {
            code: "JOIN",
            title: "JOIN ROOM",
            blurb: "enter a room by address or tunnel URL",
            color,
            status: "TYPE THE ROOM ADDRESS",
            hints: "⏎ connect  Esc back",
        },
        anim,
    );
    if content.is_empty() {
        return;
    }
    let buf = frame.buffer_mut();
    let (x, y, w) = (content.x, content.y, content.width);
    if content.height >= 2 {
        label(buf, content, x, y, "ROOM ADDRESS");
        field(buf, Rect::new(x, y + 1, w, 1), input, anim.blink(1.0));
    }
    let mut line = y + 3;
    if let Some(error) = error
        && line < content.bottom()
    {
        let rect = slab(buf, Rect::new(x, line, w, 1), WARN, 0.25);
        text(buf, rect, i32::from(x), i32::from(line), "▌", WARN, false);
        let message = format!("⚠ {error}");
        text(
            buf,
            rect,
            i32::from(x) + 2,
            i32::from(line),
            &message,
            WHITE,
            true,
        );
        line += 2;
    }
    let examples = [
        (
            "192.168.1.6:7878",
            "same network: the address on the host's screen",
        ),
        (
            "https://abc.ngrok-free.app",
            "internet: the URL of the host's tunnel",
        ),
    ];
    if line + 1 + examples.len() as u16 <= content.bottom() {
        label(buf, content, x, line, "EXAMPLES");
        for (i, (example, meaning)) in examples.iter().enumerate() {
            let ry = line + 1 + i as u16;
            let rect = slab(buf, Rect::new(x, ry, w, 1), color, 0.1);
            text(
                buf,
                rect,
                i32::from(x) + 2,
                i32::from(ry),
                example,
                SOFT,
                true,
            );
            text(
                buf,
                rect,
                i32::from(x) + 31,
                i32::from(ry),
                meaning,
                DIM,
                false,
            );
        }
    }
    backdrop(frame, anim);
}

// --------------------------------------------------------------------- lobby

#[derive(Debug, Clone, Copy)]
pub struct LobbyPlayer<'a> {
    pub name: &'a str,
    pub wins: u32,
    pub host: bool,
    pub you: bool,
    /// Watches rounds instead of playing them.
    pub spectator: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct LobbyView<'a> {
    pub connected: bool,
    /// What to share when hosting; what was typed when joining.
    pub address: &'a str,
    /// The local port, when this player hosts the room.
    pub hosted_port: Option<u16>,
    /// The level the next bot the host adds will play at, and how many it added.
    pub bot_level: &'a str,
    pub bots: usize,
    pub players: &'a [LobbyPlayer<'a>],
    pub max_players: usize,
    pub is_host: bool,
    pub round_running: bool,
    pub last_winner: Option<&'a str>,
    pub notice: Option<&'a str>,
    /// The name being typed, while renaming.
    pub renaming: Option<&'a str>,
    /// The room's chat, oldest first: who said it (`None` for the room itself) and what.
    pub chat: &'a [(Option<&'a str>, &'a str)],
    /// The message being typed, while the chat field is open.
    pub chat_input: Option<&'a str>,
}

fn dots(anim: ScreenAnim) -> &'static str {
    if !anim.moving() {
        return "...";
    }
    ["   ", ".  ", ".. ", "..."][(anim.opened / 0.35) as usize % 4]
}

pub fn render_lobby(frame: &mut Frame, view: &LobbyView, anim: ScreenAnim) {
    let hosting = view.hosted_port.is_some();
    let color = if hosting { ACCENT_HOST } else { ACCENT_JOIN };
    // The footer drops hints that do not fit, so a narrow terminal gets short ones.
    let room = usize::from(frame.area().width.saturating_sub(4).min(MAX_WIDTH)).saturating_sub(20);
    let remove = if view.bots > 0 { "  X del" } else { "" };
    let mut host_hints = format!(
        "⏎ start  B {} bot ←→{remove}  T chat  S watch  N name  Esc",
        view.bot_level
    );
    if host_hints.chars().count() > room {
        host_hints = format!("⏎ start  B {} bot  T chat  Esc", view.bot_level);
    }
    let (status, hints) = if !view.connected {
        ("CONNECTING", "Esc cancel")
    } else if view.chat_input.is_some() {
        ("CHAT", "⏎ send  Esc cancel")
    } else if view.renaming.is_some() {
        ("RENAMING", "⏎ save  Esc cancel")
    } else if view.is_host && view.hosted_port.is_some() {
        ("YOU ARE THE HOST", host_hints.as_str())
    } else if view.is_host {
        (
            "YOU ARE THE HOST",
            "⏎ start  T chat  S watch  N name  Esc leave",
        )
    } else {
        ("WAITING FOR THE HOST", "T chat  S watch  N name  Esc leave")
    };
    let content = page(
        frame,
        &Page {
            code: if hosting { "HOST" } else { "JOIN" },
            title: if hosting { "YOUR ROOM" } else { "ROOM" },
            blurb: if hosting {
                "share the address, then start the round"
            } else {
                "the host starts the round"
            },
            color,
            status,
            hints,
        },
        anim,
    );
    if content.is_empty() {
        return;
    }
    let buf = frame.buffer_mut();
    let (x, y, w) = (content.x, content.y, content.width);
    if content.height == 0 {
        return;
    }
    if !view.connected {
        let rect = slab(buf, Rect::new(x, y, w, 1), color, 0.12);
        let message = format!("Connecting to {} {}", view.address, dots(anim));
        text(
            buf,
            rect,
            i32::from(x) + 2,
            i32::from(y),
            &message,
            WHITE,
            true,
        );
        backdrop(frame, anim);
        return;
    }

    // Bottom up: the status line, then the two panels in what is left.
    let status_y = content.bottom().saturating_sub(1);
    let panels_h = status_y.saturating_sub(y + 1);
    let split = w >= 70;
    let left_w = if split { w * 46 / 100 } else { w };
    let right_x = x + left_w + 3;

    // Players.
    let watchers = view.players.iter().filter(|p| p.spectator).count();
    let count = if watchers > 0 {
        format!(
            "PLAYERS {}/{}  +{watchers} watching",
            view.players.len() - watchers,
            view.max_players
        )
    } else {
        format!("PLAYERS {}/{}", view.players.len(), view.max_players)
    };
    label(buf, content, x, y, &count);
    let invite_rows: u16 = if hosting { 6 } else { 5 };
    let list_h = if split {
        panels_h
    } else {
        panels_h.saturating_sub(invite_rows + 1)
    };
    for row in 0..list_h {
        let ry = y + 1 + row;
        let index = usize::from(row);
        let Some(player) = view.players.get(index) else {
            if index < view.max_players && index < view.players.len() + 2 {
                let rect = slab(buf, Rect::new(x, ry, left_w, 1), (90, 90, 104), 0.12);
                text(
                    buf,
                    rect,
                    i32::from(x) + 2,
                    i32::from(ry),
                    "· open",
                    DIM,
                    false,
                );
            }
            continue;
        };
        let tone = piece_rgb(PieceType::ALL[index % PieceType::ALL.len()]);
        let offset = anim.slide(index, left_w).min(left_w);
        let rect = slab(
            buf,
            Rect::new(x + offset, ry, left_w - offset, 1),
            tone,
            if player.you { 0.36 } else { 0.18 },
        );
        let (rx, ry) = (i32::from(rect.x), i32::from(ry));
        text(buf, rect, rx, ry, "▌", tone, false);
        if player.host {
            text(buf, rect, rx + 2, ry, "★", GOLD, true);
        }
        text(buf, rect, rx + 4, ry, player.name, WHITE, player.you);
        let wins = if player.spectator {
            "watching".to_string()
        } else {
            format!("{} wins", player.wins)
        };
        let tag = if player.you { "  YOU" } else { "" };
        let tail = format!("{wins}{tag}");
        let tx = i32::from(rect.right()) - tail.chars().count() as i32 - 2;
        text(buf, rect, tx, ry, &tail, mix(tone, WHITE, 0.6), player.you);
    }

    // Invite panel: beside the players, or under them when the page is narrow.
    let (ix, iy, iw) = if split {
        (right_x, y, w.saturating_sub(left_w + 3))
    } else {
        (x, y + 1 + list_h + 1, w)
    };
    if iy + invite_rows <= status_y + u16::from(!split) && iw >= 20 {
        let panel = Rect::new(ix, iy, iw, invite_rows);
        match view.hosted_port {
            Some(port) => {
                label(buf, panel, ix, iy, "SAME NETWORK");
                field(buf, Rect::new(ix, iy + 1, iw, 1), view.address, false);
                label(buf, panel, ix, iy + 3, "INTERNET");
                let rect = slab(buf, Rect::new(ix, iy + 4, iw, 1), color, 0.12);
                let command = format!("ngrok http {port}");
                text(
                    buf,
                    rect,
                    i32::from(ix) + 2,
                    i32::from(iy) + 4,
                    &command,
                    WHITE,
                    true,
                );
                text(
                    buf,
                    panel,
                    i32::from(ix) + 2,
                    i32::from(iy) + 5,
                    "then share the https URL it prints",
                    DIM,
                    false,
                );
            }
            None => {
                label(buf, panel, ix, iy, "CONNECTED TO");
                field(buf, Rect::new(ix, iy + 1, iw, 1), view.address, false);
                label(buf, panel, ix, iy + 3, "HOST");
                let host = view.players.iter().find(|p| p.host).map_or("-", |p| p.name);
                let rect = slab(buf, Rect::new(ix, iy + 4, iw, 1), color, 0.12);
                text(
                    buf,
                    rect,
                    i32::from(ix) + 2,
                    i32::from(iy) + 4,
                    host,
                    WHITE,
                    true,
                );
            }
        }
    }

    // Chat: the newest lines under the invite panel, when the page is wide enough.
    let chat_y = iy + invite_rows + 1;
    if split && chat_y + 2 <= status_y && iw >= 20 {
        let panel = Rect::new(ix, chat_y, iw, status_y - chat_y);
        label(buf, panel, ix, chat_y, "CHAT");
        let rows = usize::from(panel.height - 1);
        if view.chat.is_empty() {
            text(
                buf,
                panel,
                i32::from(ix) + 2,
                i32::from(chat_y) + 1,
                "T to say something",
                DIM,
                false,
            );
        }
        let from = view.chat.len().saturating_sub(rows);
        for (n, (who, said)) in view.chat[from..].iter().enumerate() {
            let ly = i32::from(chat_y) + 1 + n as i32;
            match who {
                Some(who) => {
                    let name = format!("{who}: ");
                    text(buf, panel, i32::from(ix) + 2, ly, &name, WHITE, true);
                    let tx = i32::from(ix) + 2 + name.chars().count() as i32;
                    text(buf, panel, tx, ly, said, SOFT, false);
                }
                None => text(
                    buf,
                    panel,
                    i32::from(ix) + 2,
                    ly,
                    &format!("· {said}"),
                    DIM,
                    false,
                ),
            }
        }
    }

    // Status line, or a field while typing a message or a new name.
    let rect = Rect::new(x, status_y, w, 1);
    if let Some(message) = view.chat_input {
        fill(buf, rect, FIELD);
        text(
            buf,
            rect,
            i32::from(x) + 2,
            i32::from(status_y),
            "SAY",
            DIM,
            false,
        );
        // Keep the end of a long message in view: that is where the cursor is.
        let room = usize::from(w).saturating_sub(12);
        let skip = message.chars().count().saturating_sub(room);
        let shown: String = message.chars().skip(skip).collect();
        field(
            buf,
            Rect::new(x + 7, status_y, w.saturating_sub(8), 1),
            &shown,
            anim.blink(1.0),
        );
    } else if let Some(name) = view.renaming {
        fill(buf, rect, FIELD);
        text(
            buf,
            rect,
            i32::from(x) + 2,
            i32::from(status_y),
            "NEW NAME",
            DIM,
            false,
        );
        field(
            buf,
            Rect::new(x + 12, status_y, w.saturating_sub(12), 1),
            name,
            anim.blink(1.0),
        );
    } else {
        let waiting = dots(anim);
        let (message, tone) = if let Some(notice) = view.notice {
            (format!("⚠ {notice}"), WARN)
        } else if view.round_running {
            (
                "Round in progress - you join the next one".to_string(),
                GOLD,
            )
        } else if view.is_host && view.players.len() < 2 {
            (
                format!("Waiting for players {waiting}  or press B to play a bot"),
                color,
            )
        } else if view.is_host {
            ("Everyone is here? Press ⏎ to start".to_string(), color)
        } else {
            (format!("Waiting for the host to start {waiting}"), color)
        };
        // The call to action breathes while the host can start.
        let ready = view.is_host && view.players.len() >= 2 && view.notice.is_none();
        let lit = if ready && anim.moving() {
            0.26 + 0.14 * (anim.opened * std::f64::consts::TAU / 1.4).sin()
        } else {
            0.22
        };
        let rect = slab(buf, rect, tone, lit);
        text(
            buf,
            rect,
            i32::from(x),
            i32::from(status_y),
            "▌",
            tone,
            false,
        );
        text(
            buf,
            rect,
            i32::from(x) + 2,
            i32::from(status_y),
            &message,
            WHITE,
            true,
        );
        if let Some(winner) = view.last_winner {
            let last = format!("last round: ★ {winner}");
            let lx = i32::from(rect.right()) - last.chars().count() as i32 - 2;
            if lx > i32::from(x) + message.chars().count() as i32 + 4 {
                text(buf, rect, lx, i32::from(status_y), &last, GOLD, false);
            }
        }
    }
    backdrop(frame, anim);
}

// ---------------------------------------------------------------- save score

#[derive(Debug, Clone, Copy)]
pub struct SaveView<'a> {
    pub name: &'a str,
    pub score: u32,
    pub lines: u32,
    pub time_secs: u64,
    pub mode: &'a str,
}

pub fn render_save_score(frame: &mut Frame, view: &SaveView, anim: ScreenAnim) {
    let color = ACCENT_SCORES;
    let content = page(
        frame,
        &Page {
            code: "GG",
            title: "SAVE SCORE",
            blurb: view.mode,
            color,
            status: "TYPE YOUR NAME",
            hints: "⏎ save  Esc skip the name",
        },
        anim,
    );
    if content.is_empty() {
        return;
    }
    let buf = frame.buffer_mut();
    let (x, w) = (content.x, content.width);
    let mut y = content.y;
    // The score in block digits, counting up.
    let counting = if anim.moving() {
        ease_out(anim.opened / 0.8)
    } else {
        1.0
    };
    let score = ((f64::from(view.score) * counting).round() as u32).to_string();
    if content.height >= BIG_TEXT_ROWS + 6 && big_text_width(&score, 2) <= w {
        label(buf, content, x, y, "SCORE");
        let ink = mix(GOLD, WHITE, 0.2);
        big_text(buf, i32::from(x), i32::from(y) + 1, &score, 2, |_, _| ink);
        y += BIG_TEXT_ROWS + 2;
    } else if content.height >= 1 {
        let line = format!("SCORE  {}", with_commas(view.score));
        text(buf, content, i32::from(x), i32::from(y), &line, GOLD, true);
        y += 2;
    }
    if y < content.bottom() {
        let rect = slab(buf, Rect::new(x, y, w, 1), color, 0.12);
        let time = format!("{}:{:02}", view.time_secs / 60, view.time_secs % 60);
        let stats = format!("LINES {}     TIME {}     {}", view.lines, time, view.mode);
        text(
            buf,
            rect,
            i32::from(x) + 2,
            i32::from(y),
            &stats,
            SOFT,
            false,
        );
        y += 2;
    }
    if y + 1 < content.bottom() {
        label(buf, content, x, y, "YOUR NAME");
        field(
            buf,
            Rect::new(x, y + 1, w.min(40), 1),
            view.name,
            anim.blink(1.0),
        );
    }
    backdrop(frame, anim);
}

// ------------------------------------------------------------------ overlays

/// Over the menu, before a room: the name other players will see. There is no
/// default; Enter does nothing until a name is typed.
pub fn render_name_popup(
    frame: &mut Frame,
    name: &str,
    host: bool,
    refused: bool,
    anim: ScreenAnim,
) {
    let color = if host { ACCENT_HOST } else { ACCENT_JOIN };
    let area = frame.area();
    let width = 46.min(area.width.saturating_sub(2));
    let height = 9.min(area.height);
    let rect = Rect::new(
        area.x + (area.width - width) / 2,
        area.y + area.height.saturating_sub(height) / 2,
        width,
        height,
    );
    let title = if host {
        "HOST ROOM · YOUR NAME"
    } else {
        "JOIN ROOM · YOUR NAME"
    };
    let inner = overlay_panel(frame, rect, title, color);
    if inner.height < 6 {
        return;
    }
    let buf = frame.buffer_mut();
    let (x, y) = (i32::from(inner.x), i32::from(inner.y));
    text(
        buf,
        inner,
        x,
        y + 1,
        "Other players see this name in the room",
        SOFT,
        false,
    );
    text(
        buf,
        inner,
        x,
        y + 2,
        "and on the results table.",
        SOFT,
        false,
    );
    let w = inner.width.saturating_sub(1).min(NAME_FIELD);
    field(
        buf,
        Rect::new(inner.x, inner.y + 4, w, 1),
        name,
        anim.blink(1.0),
    );
    let (hint, tone) = if refused {
        ("⚠ Type a name first", WARN)
    } else {
        ("⏎ continue  Esc back", DIM)
    };
    text(buf, inner, x, y + 6, hint, tone, refused);
}

/// Over the join page: the room runs another tetris-io version, and how to fix it.
pub fn render_version_gap(frame: &mut Frame, host_newer: bool, host_app: Option<&str>) {
    let ours = env!("CARGO_PKG_VERSION");
    let room = host_app.map_or_else(
        || "This room runs an older tetris-io.".to_string(),
        |v| format!("This room runs tetris-io {v}."),
    );
    let (title, lines): (&str, Vec<(String, Rgb, bool)>) = if host_newer {
        (
            "UPDATE NEEDED",
            vec![
                (room.clone(), WHITE, true),
                (
                    format!("You have {ours}. Update, then join again:"),
                    SOFT,
                    false,
                ),
                (String::new(), SOFT, false),
                (
                    "npm install -g @bojackduy/tetris-io@latest".into(),
                    WARN,
                    true,
                ),
                ("cargo install tetris-io".into(), WARN, true),
                (
                    "or github.com/bojackduy/tetris-io/releases".into(),
                    DIM,
                    false,
                ),
            ],
        )
    } else {
        (
            "VERSION MISMATCH",
            vec![
                (room.clone(), WHITE, true),
                (
                    format!("You have {ours}. Ask the host to update:"),
                    SOFT,
                    false,
                ),
                (String::new(), SOFT, false),
                (
                    "npm install -g @bojackduy/tetris-io@latest".into(),
                    WARN,
                    true,
                ),
                ("cargo install tetris-io".into(), WARN, true),
                (
                    "Players need the same version to share pieces.".into(),
                    DIM,
                    false,
                ),
            ],
        )
    };
    let area = frame.area();
    let width = 52.min(area.width.saturating_sub(2));
    let height = (lines.len() as u16 + 4).min(area.height);
    let rect = Rect::new(
        area.x + (area.width - width) / 2,
        area.y + area.height.saturating_sub(height) / 2,
        width,
        height,
    );
    let inner = overlay_panel(frame, rect, title, WARN);
    if inner.is_empty() {
        return;
    }
    let buf = frame.buffer_mut();
    for (i, (line, color, bold)) in lines.iter().enumerate() {
        let y = inner.y + 1 + i as u16;
        if y >= inner.bottom() {
            return;
        }
        text(
            buf,
            inner,
            i32::from(inner.x),
            i32::from(y),
            line,
            *color,
            *bold,
        );
    }
    let y = inner.bottom() - 1;
    if y > inner.y + lines.len() as u16 {
        text(
            buf,
            inner,
            i32::from(inner.x),
            i32::from(y),
            "any key: OK",
            DIM,
            false,
        );
    }
}

// ------------------------------------------------------------- practice menu

#[derive(Debug, Clone)]
pub struct PracticeRow<'a> {
    pub category: &'static str,
    pub label: &'a str,
    pub goal_tag: &'a str,
    pub forms_tag: String,
    pub blurb: &'a str,
}

#[derive(Debug, Clone, Copy)]
pub struct PracticeMenuView<'a> {
    pub query: &'a str,
    pub rows: &'a [PracticeRow<'a>],
    pub total: usize,
    pub selected: usize,
}

pub fn render_practice_menu(frame: &mut Frame, view: &PracticeMenuView, anim: ScreenAnim) {
    let status = if view.rows.is_empty() {
        "NO MATCHES".to_string()
    } else if !view.query.is_empty() {
        format!("{} OF {} DRILLS", view.rows.len(), view.total)
    } else {
        format!("{} DRILLS  ·  7 CATEGORIES", view.total)
    };
    let hints = if !view.query.is_empty() {
        "↑↓ move  ←→ category  ⏎ start  Esc clear"
    } else {
        "type to search  ↑↓ move  ←→ category  ⏎ start  Esc back"
    };
    let content = page(
        frame,
        &Page {
            code: "PRAC",
            title: "PRACTICE",
            blurb: "modern tetris techniques — type to search, enter to drill",
            color: ACCENT_PRACTICE,
            status: &status,
            hints,
        },
        anim,
    );
    if content.is_empty() {
        return;
    }
    let buf = frame.buffer_mut();
    let (x, y, w, h) = (content.x, content.y, content.width, content.height);

    // Search bar on the top row.
    let search_bar = Rect::new(x, y, w, 1);
    fill(buf, search_bar, FIELD);
    text(
        buf,
        search_bar,
        i32::from(x) + 2,
        i32::from(y),
        "SEARCH",
        ACCENT_PRACTICE,
        true,
    );
    let count = format!("{}/{}", view.rows.len(), view.total);
    let count_w = count.chars().count() as u16 + 2;
    let field_x = x + 9;
    let field_w = w.saturating_sub(9 + count_w);
    if view.query.is_empty() {
        let placeholder = "type to filter (tki, stsd, kick, pc, 4w...)";
        text(
            buf,
            Rect::new(field_x, y, field_w, 1),
            i32::from(field_x) + 1,
            i32::from(y),
            placeholder,
            DIM,
            false,
        );
        if anim.blink(1.0) && field_w >= 2 {
            text(
                buf,
                search_bar,
                i32::from(field_x),
                i32::from(y),
                "▌",
                WHITE,
                false,
            );
        }
    } else {
        field(
            buf,
            Rect::new(field_x, y, field_w, 1),
            view.query,
            anim.blink(1.0),
        );
    }
    text(
        buf,
        search_bar,
        i32::from(x + w) - count.chars().count() as i32 - 1,
        i32::from(y),
        &count,
        DIM,
        false,
    );

    if h < 3 {
        backdrop(frame, anim);
        return;
    }
    let body_y = y + 2;
    let body_h = h - 2;
    let split = w >= 68;
    let left_w = if split { (w * 58 / 100).max(34) } else { w };
    let selected = view.selected.min(view.rows.len().saturating_sub(1));

    // Scrollable categorized drill list on the left.
    if view.rows.is_empty() {
        let empty_rect = Rect::new(x, body_y, left_w, 1);
        text(
            buf,
            empty_rect,
            i32::from(x) + 2,
            i32::from(body_y),
            "No drills match that search. Press Esc to clear.",
            DIM,
            false,
        );
    } else {
        let mut entries = Vec::with_capacity(view.rows.len() + 14);
        let mut prev_cat = "";
        for (idx, row) in view.rows.iter().enumerate() {
            if row.category != prev_cat {
                if !prev_cat.is_empty() {
                    entries.push(Entry::Blank);
                }
                entries.push(Entry::Group(row.category));
                prev_cat = row.category;
            }
            entries.push(Entry::Item(idx));
        }
        let visible = fit(entries, usize::from(body_h), selected);
        for (line_idx, entry) in visible.into_iter().enumerate() {
            let ry = body_y + line_idx as u16;
            match entry {
                Entry::Blank => {}
                Entry::Group(cat) => {
                    text(
                        buf,
                        Rect::new(x, ry, left_w, 1),
                        i32::from(x) + 1,
                        i32::from(ry),
                        cat,
                        ACCENT_PRACTICE,
                        true,
                    );
                }
                Entry::Item(idx) => {
                    let row = &view.rows[idx];
                    let active = idx == selected;
                    let rect = slab(
                        buf,
                        Rect::new(x, ry, left_w, 1),
                        ACCENT_PRACTICE,
                        if active { 0.36 } else { 0.09 },
                    );
                    let (rx, ry_i) = (i32::from(rect.x), i32::from(ry));
                    if active {
                        text(buf, rect, rx, ry_i, "▌", ACCENT_PRACTICE, false);
                    }
                    let tag_w = row.goal_tag.chars().count() as i32;
                    let name_clip =
                        Rect::new(rect.x, ry, rect.width.saturating_sub(tag_w as u16 + 3), 1);
                    text(
                        buf,
                        name_clip,
                        rx + 2,
                        ry_i,
                        row.label,
                        if active { WHITE } else { SOFT },
                        active,
                    );
                    let tag_x = i32::from(rect.right()) - tag_w - 1;
                    if tag_x > rx + 4 {
                        text(
                            buf,
                            rect,
                            tag_x,
                            ry_i,
                            row.goal_tag,
                            if active { ACCENT_PRACTICE } else { DIM },
                            active,
                        );
                    }
                }
            }
        }
    }

    // Detail card on the right when wide enough.
    if split && let Some(row) = view.rows.get(selected) {
        let rx = x + left_w + 2;
        let rw = w.saturating_sub(left_w + 2);
        let card = Rect::new(rx, body_y, rw, body_h);
        fill(buf, card, PANEL);
        let mut cy = body_y;
        let put_line = |buf: &mut Buffer, cy: &mut u16, s: &str, color: Rgb, bold: bool| {
            if *cy < card.bottom() {
                text(buf, card, i32::from(rx) + 2, i32::from(*cy), s, color, bold);
                *cy += 1;
            }
        };
        if body_h >= 2 {
            cy += 1;
        }
        put_line(buf, &mut cy, row.category, ACCENT_PRACTICE, true);
        put_line(buf, &mut cy, row.label, WHITE, true);
        cy = cy.saturating_add(1);
        put_line(buf, &mut cy, "GOAL", DIM, false);
        let goal_line = format!("{}  ·  {}", row.goal_tag, row.forms_tag);
        put_line(buf, &mut cy, &goal_line, GOLD, true);
        cy = cy.saturating_add(1);
        let wrap_w = usize::from(rw.saturating_sub(4)).max(10);
        for line in wrap_words(row.blurb, wrap_w) {
            put_line(buf, &mut cy, &line, SOFT, false);
        }
        let footer_y = card.bottom().saturating_sub(3);
        if footer_y > cy {
            text(
                buf,
                card,
                i32::from(rx) + 2,
                i32::from(footer_y),
                "IN DRILL",
                DIM,
                false,
            );
            text(
                buf,
                card,
                i32::from(rx) + 2,
                i32::from(footer_y + 1),
                "H hint · R retry · Tab skip",
                SOFT,
                false,
            );
        }
    }
    backdrop(frame, anim);
}

fn wrap_words(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        let need = if current.is_empty() {
            word.chars().count()
        } else {
            current.chars().count() + 1 + word.chars().count()
        };
        if !current.is_empty() && need > width {
            lines.push(std::mem::take(&mut current));
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(word);
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines
}

/// A panel over the game: a coloured title bar on a dark slab. Returns the
/// space under the title.
pub fn overlay_panel(frame: &mut Frame, rect: Rect, title: &str, color: Rgb) -> Rect {
    let rect = rect.intersection(frame.area());
    frame.render_widget(Clear, rect);
    if rect.width < 4 || rect.height < 2 {
        return Rect::default();
    }
    let buf = frame.buffer_mut();
    fill(buf, rect, (18, 18, 24));
    let bar = Rect::new(rect.x, rect.y, rect.width, 1);
    fill(buf, bar, color);
    let tx = i32::from(rect.x) + (i32::from(rect.width) - title.chars().count() as i32) / 2;
    text(buf, bar, tx, i32::from(rect.y), title, (12, 12, 16), true);
    for row in 1..rect.height {
        put(buf, i32::from(rect.x), i32::from(rect.y + row), "▌", color);
    }
    Rect::new(
        rect.x + 2,
        rect.y + 1,
        rect.width.saturating_sub(3),
        rect.height - 1,
    )
}

/// The choices of an overlay: the selected one as a lit slab.
pub fn overlay_options(frame: &mut Frame, rect: Rect, items: &[&str], selected: usize, color: Rgb) {
    let buf = frame.buffer_mut();
    for (index, item) in items.iter().enumerate() {
        let y = rect.y + index as u16;
        if y >= rect.bottom() {
            break;
        }
        let row = Rect::new(rect.x, y, rect.width, 1).intersection(buf.area);
        if index == selected {
            fill(buf, row, color);
            let line = format!("▸ {item}");
            text(
                buf,
                row,
                i32::from(row.x) + 1,
                i32::from(y),
                &line,
                (12, 12, 16),
                true,
            );
            for x in row.left()..row.right() {
                buf[(x, y)].bg = rgb(color);
            }
        } else {
            text(
                buf,
                row,
                i32::from(row.x) + 3,
                i32::from(y),
                item,
                SOFT,
                false,
            );
        }
    }
}
