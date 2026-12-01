//! Visual effects drawn over a finished frame.
//!
//! Every effect is a function of the time since its trigger and only touches
//! the frame buffer, so nothing here can change the game or its timing.

use std::time::Instant;

use ratatui::buffer::{Buffer, Cell};
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier};

use crate::application::session::ReadyGo;
use crate::domain::board::{BOARD_WIDTH, VISIBLE_HEIGHT, VISIBLE_START_Y};
use crate::domain::piece::PieceType;
use crate::domain::state::{GameState, LockRecord};

pub type Rgb = (u8, u8, u8);

pub const WHITE: Rgb = (255, 255, 255);
const RED: Rgb = (215, 15, 55);
const HOT_RED: Rgb = (255, 110, 120);
const GREY: Rgb = (106, 106, 106);
const GOLD: Rgb = (227, 159, 2);
const GREEN: Rgb = (89, 177, 1);
const ORANGE: Rgb = (255, 140, 0);
const BORDER: Rgb = (110, 110, 110);
const PIECE_RGB: [Rgb; 7] = [
    (15, 155, 215),
    (227, 159, 2),
    (175, 41, 138),
    (89, 177, 1),
    (215, 15, 55),
    (33, 65, 198),
    (227, 91, 2),
];

/// How much moves on screen. `Calm` keeps colour changes but nothing shakes,
/// flies or flickers; `Off` draws no effect at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FxLevel {
    Off,
    Calm,
    Full,
}

impl FxLevel {
    pub fn from_setting(value: u8) -> Self {
        match value {
            0 => Self::Off,
            1 => Self::Calm,
            _ => Self::Full,
        }
    }
}

/// Where the parts of the playfield were drawn in the last frame.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GameRects {
    /// Hold column, garbage bar, board and next column together.
    pub playfield: Rect,
    /// The board with its border.
    pub board_box: Rect,
    /// The 10x20 cells, two columns per cell.
    pub board: Rect,
    /// Incoming-garbage bar, one column.
    pub bar: Rect,
    /// Clear / combo text beside the board.
    pub callout: Rect,
    /// The one-line status bar under the playfield (empty when it does not fit).
    pub status: Rect,
}

// ------------------------------------------------------------------ helpers

pub fn rgb((r, g, b): Rgb) -> Color {
    Color::Rgb(r, g, b)
}

/// `a` moved towards `b` by `k` (0 = a, 1 = b).
pub fn mix(a: Rgb, b: Rgb, k: f64) -> Rgb {
    let k = k.clamp(0.0, 1.0);
    let ch = |a: u8, b: u8| (f64::from(a) + (f64::from(b) - f64::from(a)) * k).round() as u8;
    (ch(a.0, b.0), ch(a.1, b.1), ch(a.2, b.2))
}

/// A fixed pseudo-random value in `0..1` for three keys.
pub fn noise(a: u64, b: u64, c: u64) -> f64 {
    let mut z = a
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
        .wrapping_add(b.wrapping_mul(0xBF58_476D_1CE4_E5B9))
        .wrapping_add(c.wrapping_mul(0x94D0_49BB_1331_11EB));
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
}

pub fn ease_out(k: f64) -> f64 {
    1.0 - (1.0 - k.clamp(0.0, 1.0)).powi(3)
}

pub fn piece_rgb(kind: PieceType) -> Rgb {
    PIECE_RGB[kind.index()]
}

fn to_rgb(color: Color) -> Rgb {
    match color {
        Color::Rgb(r, g, b) => (r, g, b),
        Color::Black => (0, 0, 0),
        Color::DarkGray => (110, 110, 110),
        Color::Gray => (170, 170, 170),
        Color::White => WHITE,
        Color::Yellow | Color::LightYellow => GOLD,
        Color::Cyan | Color::LightCyan => (15, 155, 215),
        Color::Red | Color::LightRed => RED,
        Color::Green | Color::LightGreen => GREEN,
        Color::Magenta | Color::LightMagenta => (175, 41, 138),
        Color::Blue | Color::LightBlue => (33, 65, 198),
        _ => (204, 204, 204),
    }
}

fn cell_mut(buf: &mut Buffer, x: i32, y: i32) -> Option<&mut Cell> {
    let (x, y) = (u16::try_from(x).ok()?, u16::try_from(y).ok()?);
    buf.cell_mut((x, y))
}

/// Writes one glyph, clipped to the buffer.
pub fn put(buf: &mut Buffer, x: i32, y: i32, symbol: &str, fg: Rgb) {
    if let Some(cell) = cell_mut(buf, x, y) {
        cell.set_symbol(symbol);
        cell.fg = rgb(fg);
    }
}

/// Writes a glyph only where nothing is drawn yet.
pub fn put_behind(buf: &mut Buffer, x: i32, y: i32, symbol: &str, fg: Rgb) {
    if let Some(cell) = cell_mut(buf, x, y)
        && matches!(cell.symbol(), " " | "·")
    {
        cell.set_symbol(symbol);
        cell.fg = rgb(fg);
        cell.modifier = Modifier::empty();
    }
}

pub fn put_str(buf: &mut Buffer, x: i32, y: i32, text: &str, fg: Rgb, bold: bool) {
    for (i, ch) in text.chars().enumerate() {
        if let Some(cell) = cell_mut(buf, x + i as i32, y) {
            cell.set_symbol(ch.encode_utf8(&mut [0; 4]));
            cell.fg = rgb(fg);
            cell.modifier = if bold {
                Modifier::BOLD
            } else {
                Modifier::empty()
            };
        }
    }
}

/// Moves a cell's colours towards `toward` by `k`.
pub fn tint(buf: &mut Buffer, x: i32, y: i32, toward: Rgb, k: f64) {
    if let Some(cell) = cell_mut(buf, x, y) {
        cell.fg = rgb(mix(to_rgb(cell.fg), toward, k));
        if cell.bg != Color::Reset {
            cell.bg = rgb(mix(to_rgb(cell.bg), toward, k));
        }
    }
}

fn is_block(symbol: &str) -> bool {
    matches!(symbol, "█" | "▓")
}

fn is_box_drawing(symbol: &str) -> bool {
    symbol
        .chars()
        .next()
        .is_some_and(|c| ('\u{2500}'..='\u{257F}').contains(&c))
}

/// Recolours the frame of `rect`; `color` gets the position along the frame
/// (0..1, clockwise from the top-left corner).
pub fn paint_border(buf: &mut Buffer, rect: Rect, color: impl Fn(f64) -> Rgb) {
    if rect.width < 2 || rect.height < 2 {
        return;
    }
    let (w, h) = (i32::from(rect.width), i32::from(rect.height));
    let total = f64::from(2 * (w + h) - 4);
    let (x0, y0) = (i32::from(rect.x), i32::from(rect.y));
    let mut paint = |x: i32, y: i32, at: i32| {
        if let Some(cell) = cell_mut(buf, x, y)
            && is_box_drawing(cell.symbol())
        {
            cell.fg = rgb(color(f64::from(at) / total));
        }
    };
    for i in 0..w {
        paint(x0 + i, y0, i);
        paint(x0 + w - 1 - i, y0 + h - 1, w + h - 2 + i);
    }
    for i in 1..h - 1 {
        paint(x0 + w - 1, y0 + i, w - 1 + i);
        paint(x0, y0 + h - 1 - i, 2 * w + h - 3 + i);
    }
}

/// Moves everything inside `rect` by whole cells, leaving blanks behind.
pub fn shift(buf: &mut Buffer, rect: Rect, dx: i32, dy: i32) {
    let rect = rect.intersection(buf.area);
    if (dx, dy) == (0, 0) || rect.is_empty() {
        return;
    }
    let mut saved = Vec::with_capacity(usize::from(rect.width) * usize::from(rect.height));
    for y in rect.top()..rect.bottom() {
        for x in rect.left()..rect.right() {
            saved.push(buf[(x, y)].clone());
            buf[(x, y)].reset();
        }
    }
    let mut cells = saved.into_iter();
    for y in rect.top()..rect.bottom() {
        for x in rect.left()..rect.right() {
            let cell = cells.next().unwrap_or_default();
            if let Some(target) = cell_mut(buf, i32::from(x) + dx, i32::from(y) + dy) {
                *target = cell;
            }
        }
    }
}

// --------------------------------------------------------------- block font

/// 3x5 pixel glyphs, one row per item, most significant bit on the left.
fn glyph(ch: char) -> Option<[u8; 5]> {
    Some(match ch.to_ascii_uppercase() {
        'A' => [0b010, 0b101, 0b111, 0b101, 0b101],
        'B' => [0b110, 0b101, 0b110, 0b101, 0b110],
        'C' => [0b011, 0b100, 0b100, 0b100, 0b011],
        'D' => [0b110, 0b101, 0b101, 0b101, 0b110],
        'E' => [0b111, 0b100, 0b110, 0b100, 0b111],
        'F' => [0b111, 0b100, 0b110, 0b100, 0b100],
        'G' => [0b011, 0b100, 0b101, 0b101, 0b011],
        'H' => [0b101, 0b101, 0b111, 0b101, 0b101],
        'I' => [0b111, 0b010, 0b010, 0b010, 0b111],
        'J' => [0b001, 0b001, 0b001, 0b101, 0b010],
        'K' => [0b101, 0b110, 0b100, 0b110, 0b101],
        'L' => [0b100, 0b100, 0b100, 0b100, 0b111],
        'N' => [0b101, 0b111, 0b111, 0b101, 0b101],
        'O' => [0b111, 0b101, 0b101, 0b101, 0b111],
        'P' => [0b110, 0b101, 0b110, 0b100, 0b100],
        'Q' => [0b111, 0b101, 0b101, 0b111, 0b001],
        'R' => [0b110, 0b101, 0b110, 0b101, 0b101],
        'S' => [0b011, 0b100, 0b010, 0b001, 0b110],
        'T' => [0b111, 0b010, 0b010, 0b010, 0b010],
        'U' => [0b101, 0b101, 0b101, 0b101, 0b111],
        'V' => [0b101, 0b101, 0b101, 0b101, 0b010],
        'X' => [0b101, 0b101, 0b010, 0b101, 0b101],
        'Y' => [0b101, 0b101, 0b010, 0b010, 0b010],
        'Z' => [0b111, 0b001, 0b010, 0b100, 0b111],
        '0' => [0b010, 0b101, 0b101, 0b101, 0b010],
        '1' => [0b010, 0b110, 0b010, 0b010, 0b111],
        '2' => [0b110, 0b001, 0b010, 0b100, 0b111],
        '3' => [0b110, 0b001, 0b010, 0b001, 0b110],
        '4' => [0b101, 0b101, 0b111, 0b001, 0b001],
        '!' => [0b010, 0b010, 0b010, 0b000, 0b010],
        ' ' => [0; 5],
        _ => return None,
    })
}

/// Height in rows of text drawn by [`big_text`].
pub const BIG_TEXT_ROWS: u16 = 3;

/// Width in columns of `text` drawn by [`big_text`] with `scale` columns per pixel.
pub fn big_text_width(text: &str, scale: u16) -> u16 {
    let letters = text.chars().count() as u16;
    (letters * 4).saturating_sub(1) * scale
}

/// Draws `text` in half-block pixels, three rows tall. `color` gets the letter
/// index and the column inside the whole text.
pub fn big_text(
    buf: &mut Buffer,
    x: i32,
    y: i32,
    text: &str,
    scale: u16,
    color: impl Fn(usize, u16) -> Rgb,
) {
    let scale = i32::from(scale.max(1));
    for (index, ch) in text.chars().enumerate() {
        let Some(rows) = glyph(ch) else { continue };
        let left = index as i32 * 4 * scale;
        for row in 0..3usize {
            let top = rows[row * 2];
            let bottom = rows.get(row * 2 + 1).copied().unwrap_or(0);
            for px in 0..3i32 {
                let bit = 0b100 >> px;
                let symbol = match (top & bit != 0, bottom & bit != 0) {
                    (true, true) => "█",
                    (true, false) => "▀",
                    (false, true) => "▄",
                    (false, false) => continue,
                };
                for sub in 0..scale {
                    let col = left + px * scale + sub;
                    put(
                        buf,
                        x + col,
                        y + row as i32,
                        symbol,
                        color(index, col as u16),
                    );
                }
            }
        }
    }
}

// --------------------------------------------------------------- transition

/// Seconds a screen change takes to settle.
pub const DISSOLVE_SECS: f64 = 0.32;

/// Lets the previous screen `old` crumble off the new one; `k` runs 0..1.
/// Each cell goes at its own moment, through shade blocks, then dust.
pub fn dissolve(buf: &mut Buffer, old: &Buffer, k: f64) {
    if old.area != buf.area || k >= 1.0 {
        return;
    }
    let area = buf.area;
    for y in area.top()..area.bottom() {
        for x in area.left()..area.right() {
            let start = noise(u64::from(x), u64::from(y), 77) * 0.6;
            let local = ((k - start) / 0.4).clamp(0.0, 1.0);
            if local >= 1.0 {
                continue;
            }
            let was = &old[(x, y)];
            if local <= 0.0 {
                buf[(x, y)] = was.clone();
                continue;
            }
            if was.symbol() == " " && was.bg == Color::Reset {
                continue;
            }
            let symbol = match local {
                l if l < 0.3 => "▓",
                l if l < 0.55 => "▒",
                l if l < 0.8 => "░",
                _ => "·",
            };
            let colour = if was.symbol() == " " { was.bg } else { was.fg };
            let cell = &mut buf[(x, y)];
            cell.reset();
            cell.set_symbol(symbol);
            cell.fg = rgb(mix(to_rgb(colour), (0, 0, 0), local * 0.7));
        }
    }
}

// ---------------------------------------------------------------- READY / GO

/// The caption over the board before play starts. `age` is seconds since the
/// caption changed.
pub fn draw_ready_go(buf: &mut Buffer, board: Rect, phase: ReadyGo, age: f64, level: FxLevel) {
    let (text, scale, base) = match phase {
        ReadyGo::Ready => ("READY", 1, GOLD),
        ReadyGo::Go => ("GO", 2, GREEN),
    };
    let width = big_text_width(text, scale);
    if board.width < width || board.height < BIG_TEXT_ROWS + 2 {
        return;
    }
    let drop = if level == FxLevel::Full && age < 0.07 {
        -1
    } else {
        0
    };
    let x = i32::from(board.x) + i32::from(board.width - width) / 2;
    let y = i32::from(board.y) + i32::from(board.height) / 2 - 3 + drop;
    for row in y - 1..=y + i32::from(BIG_TEXT_ROWS) {
        for col in i32::from(board.left())..i32::from(board.right()) {
            if let Some(cell) = cell_mut(buf, col, row) {
                cell.reset();
            }
        }
    }
    let flash = if level == FxLevel::Off {
        0.0
    } else {
        (1.0 - age / 0.18).clamp(0.0, 1.0)
    };
    let colour = mix(base, WHITE, flash);
    big_text(buf, x, y, text, scale, |_, _| colour);
}

// ---------------------------------------------------------------- game effects

const LOCK_FLASH: f64 = 0.16;
const TRAIL: f64 = 0.2;
const CLEAR_BAR: f64 = 0.07;
const CLEAR_GLOW: f64 = 0.34;
const CALLOUT_POP: f64 = 0.1;
const CALLOUT_FLASH: f64 = 0.4;
const CALLOUT_HOLD: f64 = 2.2;
const CALLOUT_FADE: f64 = 0.8;
const BAR_FLASH: f64 = 0.16;
const TOAST: f64 = 1.6;
const SWEEP: f64 = 0.55;
const CONFETTI: f64 = 2.4;
const GRAVITY: f64 = 46.0;
/// Rows from the top of the field at which the stack counts as dangerous.
const DANGER_ROWS: usize = 5;

#[derive(Debug, Clone)]
struct Spark {
    born: Instant,
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    life: f64,
    color: Rgb,
}

#[derive(Debug, Clone, Copy)]
struct Kick {
    at: Instant,
    /// Sideways swing in columns; it alternates and dies away.
    dx: i32,
    /// Rows the board dips before springing back.
    dy: i32,
    secs: f64,
}

/// Effects for one running game. Feed it the state after each step with
/// [`GameFx::observe`], then draw it over the rendered playfield.
#[derive(Debug, Clone)]
pub struct GameFx {
    level: FxLevel,
    shake_pct: u32,
    seen_lock: Option<u32>,
    lock: Option<(Instant, LockRecord)>,
    kick: Option<Kick>,
    sparks: Vec<Spark>,
    callout_at: Option<Instant>,
    pending: u32,
    bar_flash: Option<Instant>,
    toast: Option<(Instant, String, Rgb)>,
    end: Option<(Instant, bool)>,
    born: Instant,
}

impl GameFx {
    pub fn new(level: FxLevel, shake_pct: u8, now: Instant) -> Self {
        Self {
            level,
            shake_pct: u32::from(shake_pct),
            seen_lock: None,
            lock: None,
            kick: None,
            sparks: Vec::new(),
            callout_at: None,
            pending: 0,
            bar_flash: None,
            toast: None,
            end: None,
            born: now,
        }
    }

    pub fn level(&self) -> FxLevel {
        self.level
    }

    /// Follows a settings change without restarting the game.
    pub fn configure(&mut self, level: FxLevel, shake_pct: u8) {
        self.level = level;
        self.shake_pct = u32::from(shake_pct);
    }

    /// Looks at the game after a step and starts whatever just became due.
    pub fn observe(&mut self, state: &GameState, now: Instant) {
        self.sparks
            .retain(|s| now.duration_since(s.born).as_secs_f64() < s.life);
        if let Some(record) = &state.last_lock
            && self.seen_lock != Some(record.seq)
        {
            self.seen_lock = Some(record.seq);
            self.on_lock(record, state, now);
        }
        let pending = state.pending_garbage();
        if pending > self.pending {
            self.bar_flash = Some(now);
        }
        self.pending = pending;
    }

    /// A short line under the clear text, e.g. after knocking someone out.
    pub fn toast(&mut self, text: &str, color: Rgb, now: Instant) {
        self.toast = Some((now, text.to_string(), color));
    }

    /// The game is over: the stack greys out, or confetti falls on a win.
    pub fn finish(&mut self, won: bool, now: Instant) {
        if self.end.is_none() {
            self.end = Some((now, won));
        }
    }

    /// Seconds the end-of-game animation runs; 0 when effects are off.
    pub fn finish_secs(&self) -> f64 {
        match (self.level, self.end) {
            (FxLevel::Off, _) | (_, None) => 0.0,
            (_, Some((_, true))) => 1.2,
            (_, Some((_, false))) => SWEEP + 0.35,
        }
    }

    fn scaled(&self, cells: f64) -> i32 {
        (cells * f64::from(self.shake_pct) / 100.0).round() as i32
    }

    fn on_lock(&mut self, record: &LockRecord, state: &GameState, now: Instant) {
        self.lock = Some((now, record.clone()));
        let cleared = record.cleared_rows.len();
        if cleared > 0 && state.last_clear_label.is_some() {
            self.callout_at = Some(now);
        }
        if self.level != FxLevel::Full {
            return;
        }
        let kick = if cleared > 0 {
            let big = cleared >= 3 || state.last_clear_was_pc;
            Kick {
                at: now,
                dx: if big { self.scaled(1.0) } else { 0 },
                dy: self.scaled(if big { 1.0 } else { 0.6 }),
                secs: if big { 0.3 } else { 0.11 },
            }
        } else if record.garbage_rows > 0 {
            Kick {
                at: now,
                dx: self.scaled(if record.garbage_rows >= 4 { 2.0 } else { 1.0 }),
                dy: 0,
                secs: 0.3,
            }
        } else if record.drop_rows >= 3 {
            Kick {
                at: now,
                dx: 0,
                dy: self.scaled(0.6),
                secs: 0.09,
            }
        } else {
            Kick {
                at: now,
                dx: 0,
                dy: 0,
                secs: 0.0,
            }
        };
        if kick.dx != 0 || kick.dy != 0 {
            self.kick = Some(kick);
        }
        let per_row = if cleared >= 4 { 9 } else { 6 };
        for (n, row) in record.cleared_rows.iter().enumerate() {
            for i in 0..per_row {
                let key = u64::from(record.seq) * 64 + n as u64 * 16 + i;
                let r = |salt: u64| noise(key, salt, 5);
                let side = if i % 2 == 0 { -1.0 } else { 1.0 };
                let color = match i % 3 {
                    0 => WHITE,
                    1 => mix(piece_rgb(record.kind), WHITE, 0.35),
                    _ => GOLD,
                };
                self.sparks.push(Spark {
                    born: now,
                    x: r(1) * (BOARD_WIDTH as f64 * 2.0),
                    y: *row as f64 - VISIBLE_START_Y as f64,
                    vx: side * (8.0 + r(2) * 26.0),
                    vy: -(3.0 + r(3) * 9.0),
                    life: 0.3 + r(4) * 0.3,
                    color,
                });
            }
        }
    }

    /// Board displacement at `now`, in columns and rows.
    pub fn offset(&self, now: Instant) -> (i32, i32) {
        let Some(kick) = self.kick else { return (0, 0) };
        if self.level != FxLevel::Full {
            return (0, 0);
        }
        let age = now.duration_since(kick.at).as_secs_f64();
        if age >= kick.secs {
            return (0, 0);
        }
        let left = 1.0 - age / kick.secs;
        let swing = if ((age / 0.045) as u64).is_multiple_of(2) {
            1.0
        } else {
            -1.0
        };
        let dx = (f64::from(kick.dx) * left * swing).round() as i32;
        let dy = if age < kick.secs * 0.5 { kick.dy } else { 0 };
        (dx, dy)
    }

    /// Draws every running effect over a playfield rendered at `rects`.
    pub fn draw(&self, buf: &mut Buffer, rects: &GameRects, state: &GameState, now: Instant) {
        if self.level == FxLevel::Off {
            return;
        }
        let full = self.level == FxLevel::Full;
        let clock = now.duration_since(self.born).as_secs_f64();
        self.draw_border(buf, rects, state, clock, full);
        self.draw_bar(buf, rects, state, now, clock, full);
        self.draw_lock(buf, rects, now, full);
        self.draw_callout(buf, rects, now, full);
        if full {
            self.draw_sparks(buf, rects, now);
        }
        self.draw_end(buf, rects, now, full);
        let (dx, dy) = self.offset(now);
        // The board dips with its status line when there is a spare row below;
        // otherwise it jolts into the spare row above, or stays level.
        let field = rects.playfield;
        let below =
            i32::from(buf.area.bottom()) - i32::from(field.bottom().max(rects.status.bottom()));
        let above = i32::from(field.top()) - i32::from(buf.area.top());
        if dy > 0 && below >= dy {
            shift(buf, rects.status, dx, dy);
            shift(buf, field, dx, dy);
        } else if dy > 0 && above >= dy {
            shift(buf, field, dx, -dy);
        } else {
            shift(buf, field, dx, 0);
        }
        if full && let Some((at, true)) = self.end {
            draw_confetti(buf, rects.playfield, now.duration_since(at).as_secs_f64());
        }
    }

    fn draw_border(
        &self,
        buf: &mut Buffer,
        rects: &GameRects,
        state: &GameState,
        clock: f64,
        full: bool,
    ) {
        if state.game_over {
            return;
        }
        let top = (VISIBLE_START_Y..VISIBLE_START_Y + VISIBLE_HEIGHT)
            .find(|y| (0..BOARD_WIDTH as i32).any(|x| state.board.get(x, *y as i32).is_some()));
        let danger = top.is_some_and(|y| y < VISIBLE_START_Y + DANGER_ROWS);
        if danger {
            let pulse = if full {
                0.5 + 0.5 * (clock * std::f64::consts::TAU * 2.0).sin()
            } else {
                1.0
            };
            let colour = mix((120, 20, 35), (255, 70, 90), pulse);
            paint_border(buf, rects.board_box, |_| colour);
            return;
        }
        let heat = match state.b2b {
            0 => return,
            1 => mix(BORDER, GOLD, 0.6),
            2 | 3 => ORANGE,
            _ => (255, 70, 40),
        };
        let glint = state.b2b >= 2 && full;
        paint_border(buf, rects.board_box, |at| {
            if !glint {
                return heat;
            }
            let lead = (clock * 0.6).fract();
            let behind = (lead - at).rem_euclid(1.0);
            mix(heat, WHITE, (1.0 - behind / 0.12).clamp(0.0, 1.0) * 0.8)
        });
    }

    fn draw_bar(
        &self,
        buf: &mut Buffer,
        rects: &GameRects,
        state: &GameState,
        now: Instant,
        clock: f64,
        full: bool,
    ) {
        let bar = rects.bar;
        let ready = state.ready_garbage() as usize;
        let flash = self
            .bar_flash
            .map(|at| 1.0 - now.duration_since(at).as_secs_f64() / BAR_FLASH)
            .filter(|k| *k > 0.0);
        let blink = !full || ((clock * 5.0) as u64).is_multiple_of(2);
        let mut seen = 0;
        for y in (i32::from(bar.top())..i32::from(bar.bottom())).rev() {
            let Some(cell) = cell_mut(buf, i32::from(bar.x), y) else {
                continue;
            };
            if cell.symbol() != "█" {
                continue;
            }
            seen += 1;
            // Lines past their delay enter on the next placement.
            let mut colour = if seen <= ready && blink { HOT_RED } else { RED };
            if let Some(k) = flash {
                colour = mix(colour, WHITE, k);
            }
            cell.fg = rgb(colour);
        }
    }

    fn draw_lock(&self, buf: &mut Buffer, rects: &GameRects, now: Instant, full: bool) {
        let Some((at, record)) = &self.lock else {
            return;
        };
        let age = now.duration_since(*at).as_secs_f64();
        let board = rects.board;
        let screen = |x: i32, y: i32| {
            let row = y - VISIBLE_START_Y as i32;
            ((0..VISIBLE_HEIGHT as i32).contains(&row) && (0..BOARD_WIDTH as i32).contains(&x))
                .then(|| (i32::from(board.x) + 2 * x, i32::from(board.y) + row))
        };
        if !record.cleared_rows.is_empty() {
            if age >= CLEAR_GLOW {
                return;
            }
            for row in &record.cleared_rows {
                for x in 0..BOARD_WIDTH as i32 {
                    let Some((sx, sy)) = screen(x, *row as i32) else {
                        continue;
                    };
                    for sx in [sx, sx + 1] {
                        if full && age < CLEAR_BAR {
                            put(buf, sx, sy, "█", WHITE);
                        } else {
                            tint(buf, sx, sy, WHITE, 0.75 * (1.0 - age / CLEAR_GLOW));
                        }
                    }
                }
            }
            return;
        }
        // Garbage entering below pushed the piece up with the stack.
        let lift = record.garbage_rows as i32;
        if age < LOCK_FLASH {
            for (x, y) in record.cells {
                if let Some((sx, sy)) = screen(x, y - lift) {
                    let k = 0.85 * (1.0 - age / LOCK_FLASH);
                    tint(buf, sx, sy, WHITE, k);
                    tint(buf, sx + 1, sy, WHITE, k);
                }
            }
        }
        if full && age < TRAIL && record.drop_rows >= 2 && lift == 0 {
            let colour = piece_rgb(record.kind);
            let length = record.drop_rows.min(7) as i32;
            for x in 0..BOARD_WIDTH as i32 {
                let Some(top) = record.cells.iter().filter(|c| c.0 == x).map(|c| c.1).min() else {
                    continue;
                };
                for step in 1..=length {
                    let Some((sx, sy)) = screen(x, top - step) else {
                        continue;
                    };
                    let fade =
                        (1.0 - age / TRAIL) * (1.0 - f64::from(step) / f64::from(length + 1));
                    let symbol = if fade > 0.5 { "▒" } else { "░" };
                    let colour = mix((0, 0, 0), colour, 0.25 + 0.75 * fade);
                    put_behind(buf, sx, sy, symbol, colour);
                    put_behind(buf, sx + 1, sy, symbol, colour);
                }
            }
        }
    }

    fn draw_callout(&self, buf: &mut Buffer, rects: &GameRects, now: Instant, full: bool) {
        let area = rects.callout;
        if let Some(at) = self.callout_at {
            let age = now.duration_since(at).as_secs_f64();
            let fade = ((age - CALLOUT_HOLD) / CALLOUT_FADE).clamp(0.0, 1.0) * 0.65;
            let flash = (1.0 - age / CALLOUT_FLASH).clamp(0.0, 1.0);
            for y in i32::from(area.top())..i32::from(area.bottom()) {
                for x in i32::from(area.left())..i32::from(area.right()) {
                    if flash > 0.0 {
                        tint(buf, x, y, WHITE, flash * 0.8);
                    } else if fade > 0.0 {
                        tint(buf, x, y, (40, 40, 40), fade);
                    }
                }
            }
            if full && age < CALLOUT_POP {
                spread_line(buf, area);
            }
        }
        if let Some((at, text, color)) = &self.toast {
            let age = now.duration_since(*at).as_secs_f64();
            if age < TOAST && area.height > 0 {
                let k = (1.0 - age / 0.25).clamp(0.0, 1.0);
                let dim = ((age - TOAST + 0.5) / 0.5).clamp(0.0, 1.0) * 0.7;
                let colour = mix(mix(*color, WHITE, k), (30, 30, 30), dim);
                let y = i32::from(area.bottom()) - 1;
                for x in i32::from(area.left())..i32::from(area.right()) {
                    if let Some(cell) = cell_mut(buf, x, y) {
                        cell.reset();
                    }
                }
                let text: String = text.chars().take(usize::from(area.width)).collect();
                put_str(buf, i32::from(area.x), y, &text, colour, true);
            }
        }
    }

    fn draw_sparks(&self, buf: &mut Buffer, rects: &GameRects, now: Instant) {
        let field = rects.playfield;
        for spark in &self.sparks {
            let t = now.duration_since(spark.born).as_secs_f64();
            if t >= spark.life {
                continue;
            }
            let x = i32::from(rects.board.x) + (spark.x + spark.vx * t).round() as i32;
            let y = i32::from(rects.board.y)
                + (spark.y + spark.vy * t + 0.5 * GRAVITY * t * t).round() as i32;
            if x < i32::from(field.left())
                || x >= i32::from(field.right())
                || y < i32::from(field.top())
                || y >= i32::from(field.bottom())
            {
                continue;
            }
            let left = 1.0 - t / spark.life;
            let symbol = match left {
                l if l > 0.66 => "*",
                l if l > 0.33 => "+",
                _ => "·",
            };
            put_behind(buf, x, y, symbol, mix((60, 60, 60), spark.color, left));
        }
    }

    fn draw_end(&self, buf: &mut Buffer, rects: &GameRects, now: Instant, full: bool) {
        let Some((at, won)) = self.end else { return };
        let age = now.duration_since(at).as_secs_f64();
        let board = rects.board;
        if won {
            let pulse = if full {
                0.5 + 0.5 * (age * std::f64::consts::TAU * 1.5).sin()
            } else {
                1.0
            };
            let colour = mix(GREEN, GOLD, pulse);
            paint_border(buf, rects.board_box, |_| colour);
            return;
        }
        // The stack turns to stone from the floor up.
        let reach = if full {
            (age / SWEEP * f64::from(board.height)).ceil() as i32
        } else {
            i32::from(board.height)
        };
        for up in 0..reach.min(i32::from(board.height)) {
            let y = i32::from(board.bottom()) - 1 - up;
            let edge = full && up + 1 == reach && age < SWEEP;
            for x in i32::from(board.left())..i32::from(board.right()) {
                let Some(cell) = cell_mut(buf, x, y) else {
                    continue;
                };
                if is_block(cell.symbol()) {
                    cell.fg = rgb(if edge { WHITE } else { GREY });
                } else if edge {
                    cell.fg = rgb((150, 150, 150));
                }
            }
        }
        paint_border(buf, rects.board_box, |_| {
            mix(RED, GREY, (age / 0.6).min(1.0))
        });
    }
}

/// Re-spaces the first text line of `area` ("QUAD" becomes "Q U A D") when it fits.
fn spread_line(buf: &mut Buffer, area: Rect) {
    let y = i32::from(area.y);
    let cells: Vec<(String, Color)> = (area.left()..area.right())
        .filter_map(|x| {
            buf.cell((x, area.y))
                .map(|c| (c.symbol().to_string(), c.fg))
        })
        .collect();
    let end = cells
        .iter()
        .rposition(|(s, _)| s != " ")
        .map_or(0, |i| i + 1);
    if end == 0 || end * 2 - 1 > usize::from(area.width) {
        return;
    }
    for (i, (symbol, fg)) in cells[..end].iter().enumerate().rev() {
        let x = i32::from(area.x) + i as i32;
        if let Some(cell) = cell_mut(buf, x, y) {
            cell.set_symbol(" ");
        }
        if let Some(cell) = cell_mut(buf, i32::from(area.x) + 2 * i as i32, y) {
            cell.set_symbol(symbol);
            cell.fg = *fg;
            cell.modifier = Modifier::BOLD;
        }
    }
}

fn draw_confetti(buf: &mut Buffer, field: Rect, age: f64) {
    if age >= CONFETTI || field.is_empty() {
        return;
    }
    const PIECES: u64 = 46;
    for i in 0..PIECES {
        let r = |salt: u64| noise(i, salt, 911);
        let speed = 9.0 + r(1) * 12.0;
        let fallen = (age - r(2) * 0.7) * speed;
        if fallen < 0.0 {
            continue;
        }
        let sway = (age * (2.0 + r(3) * 3.0) + r(4) * 6.0).sin() * 1.6;
        let x = i32::from(field.x) + (r(5) * f64::from(field.width) + sway).round() as i32;
        let y = i32::from(field.y) + fallen.round() as i32;
        if x < i32::from(field.left())
            || x >= i32::from(field.right())
            || y >= i32::from(field.bottom())
        {
            continue;
        }
        let symbol = ["▪", "*", "•", "+"][(i % 4) as usize];
        let colour = PIECE_RGB[(i % 7) as usize];
        put_behind(buf, x, y, symbol, mix(colour, WHITE, 0.25));
    }
}
