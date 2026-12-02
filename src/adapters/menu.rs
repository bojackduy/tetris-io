//! Main menu: a stack of coloured slabs anchored to the right, one per entry.
//! The selected slab opens up and slides out; everything that moves is a
//! function of the time since the menu opened or the selection changed.

use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier};
use ratatui::widgets::Clear;

use crate::adapters::fx::{
    ACCENT_BLITZ, ACCENT_CHEESE, ACCENT_ENDLESS, ACCENT_HOST, ACCENT_JOIN, ACCENT_PRACTICE,
    ACCENT_QUIT, ACCENT_SCORES, ACCENT_SETTINGS, ACCENT_SPRINT, BIG_TEXT_ROWS, FxLevel, Rgb, WHITE,
    big_text, big_text_width, ease_out, mix, noise, piece_rgb, put, put_behind, rgb,
};
use crate::domain::piece::{Piece, PieceType};

struct Slab {
    code: &'static str,
    title: &'static str,
    blurb: &'static str,
    color: Rgb,
    group: usize,
}

const SLABS: [Slab; 10] = [
    Slab {
        code: "END",
        title: "ENDLESS",
        blurb: "stack until you top out",
        color: ACCENT_ENDLESS,
        group: 0,
    },
    Slab {
        code: "BLZ",
        title: "BLITZ",
        blurb: "score as much as you can before time runs out",
        color: ACCENT_BLITZ,
        group: 0,
    },
    Slab {
        code: "40L",
        title: "40 LINES",
        blurb: "clear the lines as fast as you can",
        color: ACCENT_SPRINT,
        group: 0,
    },
    Slab {
        code: "CHZ",
        title: "CHEESE RACE",
        blurb: "dig through the garbage",
        color: ACCENT_CHEESE,
        group: 0,
    },
    Slab {
        code: "PRAC",
        title: "PRACTICE",
        blurb: "drills that only the right technique solves",
        color: ACCENT_PRACTICE,
        group: 0,
    },
    Slab {
        code: "HOST",
        title: "HOST ROOM",
        blurb: "open a room for up to 12 players",
        color: ACCENT_HOST,
        group: 1,
    },
    Slab {
        code: "JOIN",
        title: "JOIN ROOM",
        blurb: "enter a room by address or tunnel URL",
        color: ACCENT_JOIN,
        group: 1,
    },
    Slab {
        code: "TOP",
        title: "HIGH SCORES",
        blurb: "your best runs",
        color: ACCENT_SCORES,
        group: 2,
    },
    Slab {
        code: "CFG",
        title: "SETTINGS",
        blurb: "handling, keys, sound and effects",
        color: ACCENT_SETTINGS,
        group: 2,
    },
    Slab {
        code: "BYE",
        title: "QUIT",
        blurb: "leave the game",
        color: ACCENT_QUIT,
        group: 2,
    },
];
const GROUPS: [&str; 3] = ["SOLO", "MULTI", "MORE"];
const LOGO: &str = "TETRIS";
const LOGO_RGB: [Rgb; 6] = [
    (215, 15, 55),
    (227, 91, 2),
    (227, 159, 2),
    (89, 177, 1),
    (15, 155, 215),
    (175, 41, 138),
];
const HINTS: &str = "↑↓ move  ←→ adjust  ⏎ select  q quit";
const HINTS_SHORT: &str = "↑↓ ←→ ⏎ q";

const MAX_WIDTH: u16 = 84;
/// Columns left of the slabs, for the group names and the drifting pieces.
const STRIP: u16 = 10;
/// How far the selected slab slides out to the left.
const POP: u16 = 4;
const CODE_COLUMNS: u16 = 17;
const OPEN_ROWS: u16 = 3;
const ENTER_SECS: f64 = 0.3;
const ENTER_STAGGER: f64 = 0.035;
const POP_SECS: f64 = 0.13;
const TYPE_SECS: f64 = 0.28;
const SHINE_EVERY: f64 = 3.2;
const SHINE_SECS: f64 = 0.8;

/// Clocks the menu animates from, in seconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MenuAnim {
    pub level: FxLevel,
    /// Since the menu appeared.
    pub opened: f64,
    /// Since the selection last moved.
    pub selected_for: f64,
    /// The entry that was selected before.
    pub previous: usize,
}

impl MenuAnim {
    /// A menu at rest: everything in place, nothing moving.
    pub fn still(selected: usize) -> Self {
        Self {
            level: FxLevel::Off,
            opened: 60.0,
            selected_for: 60.0,
            previous: selected,
        }
    }
}

/// Splits "Blitz     2:00" into the label and its adjustable value.
fn item_value(item: &str) -> Option<&str> {
    // Practice names its pack, in words.
    if let Some(pack) = item.strip_prefix("Practice") {
        return Some(pack.trim()).filter(|pack| !pack.is_empty());
    }
    let last = item.split_whitespace().last()?;
    // A trailing `_` marks a value that is being typed.
    let digits = last.strip_suffix('_').unwrap_or(last);
    (item.split_whitespace().count() >= 2
        && digits.chars().all(|c| c.is_ascii_digit() || c == ':')
        && (!digits.is_empty() || last.ends_with('_')))
    .then_some(last)
}

pub(crate) fn fill(buf: &mut Buffer, rect: Rect, bg: Rgb) {
    let rect = rect.intersection(buf.area);
    for y in rect.top()..rect.bottom() {
        for x in rect.left()..rect.right() {
            let cell = &mut buf[(x, y)];
            cell.reset();
            cell.bg = rgb(bg);
        }
    }
}

/// Text clipped to `clip`'s columns, keeping whatever background is there.
pub(crate) fn text(buf: &mut Buffer, clip: Rect, x: i32, y: i32, s: &str, fg: Rgb, bold: bool) {
    for (i, ch) in s.chars().enumerate() {
        let col = x + i as i32;
        if col < i32::from(clip.left()) || col >= i32::from(clip.right()) || y < 0 {
            continue;
        }
        if let Some(cell) = buf.cell_mut((col as u16, y as u16)) {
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

/// Dim tetrominoes falling through whatever space the menu leaves empty.
pub(crate) fn drifting_pieces(buf: &mut Buffer, area: Rect, secs: f64) {
    const COUNT: u64 = 12;
    let drawn = buf.clone();
    // Free means blank with room to breathe, so pieces never touch text.
    let free = |x: i32, y: i32| {
        (x - 2..=x + 2).all(|nx| {
            u16::try_from(nx)
                .ok()
                .zip(u16::try_from(y).ok())
                .and_then(|at| drawn.cell(at))
                .is_none_or(|c| c.symbol() == " " && c.bg == Color::Reset)
        })
    };
    let span = f64::from(area.height) + 8.0;
    for i in 0..COUNT {
        let r = |salt: u64| noise(i, salt, 4242);
        let kind = PieceType::ALL[(i % 7) as usize];
        let speed = 1.6 + r(1) * 3.2;
        let top = (secs * speed + r(2) * span).rem_euclid(span) - 4.0;
        let left = (r(3) * f64::from(area.width / 2)).floor() as i32 * 2;
        let colour = mix((0, 0, 0), piece_rgb(kind), 0.2 + r(4) * 0.12);
        for (dx, dy) in Piece::new(kind, 0, 0).blocks() {
            let x = i32::from(area.x) + left + dx * 2;
            let y = i32::from(area.y) + top.floor() as i32 + dy;
            if y < i32::from(area.top()) || y >= i32::from(area.bottom()) {
                continue;
            }
            for x in [x, x + 1] {
                if x >= i32::from(area.left()) && x < i32::from(area.right()) && free(x, y) {
                    put(buf, x, y, "█", colour);
                }
            }
        }
    }
}

fn logo(buf: &mut Buffer, x: i32, y: i32, secs: f64, moving: bool) {
    let width = f64::from(big_text_width(LOGO, 2));
    let phase = secs.rem_euclid(SHINE_EVERY);
    let band = (phase / SHINE_SECS) * (width + 16.0) - 8.0;
    big_text(buf, x, y, LOGO, 2, |letter, col| {
        let base = LOGO_RGB[letter % LOGO_RGB.len()];
        if !moving || phase > SHINE_SECS {
            return base;
        }
        let near = 1.0 - ((f64::from(col) - band).abs() / 5.0).min(1.0);
        mix(base, WHITE, near * 0.85)
    });
}

/// Draws the menu and returns the selected slab's rectangle.
pub fn render_menu(frame: &mut Frame, items: &[String], selected: usize, anim: MenuAnim) -> Rect {
    let area = frame.area();
    frame.render_widget(Clear, area);
    let buf = frame.buffer_mut();
    let moving = anim.level == FxLevel::Full;
    let selected = selected.min(SLABS.len() - 1);

    let width = area.width.saturating_sub(4).min(MAX_WIDTH);
    let x0 = area.x + (area.width - width) / 2;
    let strip = if width >= 64 { STRIP } else { 2 };
    let list_rows = SLABS.len() as u16 - 1 + OPEN_ROWS + 2;
    let with_logo = area.height >= BIG_TEXT_ROWS + 1 + list_rows + 2;
    let used = list_rows + 2 + if with_logo { BIG_TEXT_ROWS + 1 } else { 0 };
    let mut y = area.y + area.height.saturating_sub(used) / 2;
    let content = Rect {
        x: x0,
        y: area.y,
        width,
        height: area.height,
    };

    if with_logo {
        logo(buf, i32::from(x0), i32::from(y), anim.opened, moving);
        let tag = concat!("terminal stacker  v", env!("CARGO_PKG_VERSION"));
        let tag_x = i32::from(x0 + width) - tag.chars().count() as i32;
        if tag_x > i32::from(x0 + big_text_width(LOGO, 2)) + 2 {
            text(
                buf,
                content,
                tag_x,
                i32::from(y) + 2,
                tag,
                (110, 110, 122),
                false,
            );
        }
        y += BIG_TEXT_ROWS + 1;
    }

    let pop = if moving {
        ease_out(anim.selected_for / POP_SECS)
    } else {
        1.0
    };
    let mut selected_rect = Rect::default();
    let mut group = usize::MAX;
    for (index, slab) in SLABS.iter().enumerate() {
        if slab.group != group {
            if group != usize::MAX {
                y += 1;
            }
            group = slab.group;
            let active = SLABS[selected].group == group;
            let colour = if active {
                (200, 200, 210)
            } else {
                (95, 95, 108)
            };
            text(
                buf,
                content,
                i32::from(x0),
                i32::from(y),
                GROUPS[group],
                colour,
                active,
            );
        }
        let open = index == selected;
        let rows = if open { OPEN_ROWS } else { 1 };
        // Slide in from the right, one after another.
        let entering = if moving {
            let k = ease_out((anim.opened - index as f64 * ENTER_STAGGER) / ENTER_SECS);
            ((1.0 - k) * f64::from(width)).round() as u16
        } else {
            0
        };
        let tucked = if open {
            (f64::from(POP) * (1.0 - pop)).round() as u16
        } else if index == anim.previous && anim.previous != selected {
            (f64::from(POP) * pop).round() as u16
        } else {
            POP
        };
        let left = x0 + strip + tucked + entering;
        let right = x0 + width;
        if left < right && y < area.bottom() {
            let rect = Rect {
                x: left,
                y,
                width: right - left,
                height: rows.min(area.bottom() - y),
            };
            let value = items.get(index).and_then(|item| item_value(item));
            draw_slab(buf, rect, slab, value, open, anim);
            if open {
                selected_rect = rect;
                let pointer = !moving || ((anim.opened * 2.5) as u64).is_multiple_of(2);
                if pointer && strip >= 2 {
                    put(buf, i32::from(left) - 2, i32::from(y) + 1, "▸", slab.color);
                }
            }
        }
        y += rows;
    }

    // Footer bar: what the selection does, typed out, and the keys.
    y += 1;
    if y < area.bottom() {
        let slab = &SLABS[selected];
        fill(
            buf,
            Rect {
                x: x0,
                y,
                width,
                height: 1,
            },
            (22, 22, 28),
        );
        let blurb = slab.blurb.to_uppercase();
        let total = blurb.chars().count();
        let shown = if moving {
            ((anim.selected_for / TYPE_SECS).min(1.0) * total as f64) as usize
        } else {
            total
        };
        let typed: String = blurb.chars().take(shown).collect();
        text(
            buf,
            content,
            i32::from(x0) + 1,
            i32::from(y),
            &typed,
            slab.color,
            true,
        );
        if shown < total {
            text(
                buf,
                content,
                i32::from(x0) + 1 + shown as i32,
                i32::from(y),
                "▌",
                WHITE,
                false,
            );
        }
        // The keys always show; in a tight row only their symbols.
        for hints in [HINTS, HINTS_SHORT] {
            let hints_x = i32::from(x0 + width) - hints.chars().count() as i32 - 1;
            if hints_x > i32::from(x0) + total as i32 + 3 {
                text(
                    buf,
                    content,
                    hints_x,
                    i32::from(y),
                    hints,
                    (120, 120, 132),
                    false,
                );
                break;
            }
        }
    }
    if moving {
        drifting_pieces(buf, area, anim.opened);
    }
    selected_rect
}

fn draw_slab(
    buf: &mut Buffer,
    rect: Rect,
    slab: &Slab,
    value: Option<&str>,
    open: bool,
    anim: MenuAnim,
) {
    let moving = anim.level == FxLevel::Full;
    let bg = mix((0, 0, 0), slab.color, if open { 0.3 } else { 0.14 });
    fill(buf, rect, bg);
    let (x, y) = (i32::from(rect.x), i32::from(rect.y));
    let ink = mix(slab.color, WHITE, 0.25);
    if !open {
        let quiet = mix(slab.color, (0, 0, 0), 0.12);
        text(buf, rect, x + 2, y, slab.code, quiet, true);
        text(buf, rect, x + 8, y, slab.title, quiet, false);
        if let Some(value) = value {
            let vx = i32::from(rect.right()) - value.chars().count() as i32 - 3;
            text(buf, rect, vx, y, value, quiet, false);
        }
        return;
    }
    for row in 0..i32::from(rect.height) {
        text(buf, rect, x, y + row, "▌", slab.color, false);
    }
    // Block-letter code with a glint running across it.
    let code_w = f64::from(big_text_width(slab.code, 1));
    let glint = (anim.selected_for * 1.1).rem_euclid(2.4) / 0.5 * (code_w + 8.0) - 4.0;
    let clip = rect;
    let mut code = Buffer::empty(Rect::new(0, 0, CODE_COLUMNS, BIG_TEXT_ROWS));
    big_text(&mut code, 0, 0, slab.code, 1, |_, col| {
        if !moving {
            return ink;
        }
        let near = 1.0 - ((f64::from(col) - glint).abs() / 3.0).min(1.0);
        mix(ink, WHITE, near * 0.9)
    });
    for cy in 0..BIG_TEXT_ROWS {
        for cx in 0..CODE_COLUMNS {
            let cell = &code[(cx, cy)];
            let (tx, ty) = (rect.x + 2 + cx, rect.y + cy);
            if cell.symbol() != " " && tx < clip.right() && ty < clip.bottom() {
                let target = &mut buf[(tx, ty)];
                target.set_symbol(cell.symbol());
                target.fg = cell.fg;
            }
        }
    }
    let tx = x + 2 + i32::from(CODE_COLUMNS);
    text(buf, rect, tx, y, slab.title, WHITE, true);
    let total = slab.blurb.chars().count();
    let shown = if moving {
        ((anim.selected_for / TYPE_SECS).min(1.0) * total as f64) as usize
    } else {
        total
    };
    let blurb: String = slab.blurb.chars().take(shown).collect();
    text(buf, rect, tx, y + 1, &blurb, ink, false);
    let hint = match value {
        Some(value) => match value.strip_suffix('_') {
            Some(typed) => format!("▸ {typed}▌   ⏎ set  Esc cancel"),
            None if value.chars().any(char::is_alphabetic) => format!("◂ {value} ▸   ⏎ play"),
            None => format!("◂ {value} ▸   ⏎ play   or type a number"),
        },
        None => "⏎ select".to_string(),
    };
    text(
        buf,
        rect,
        tx,
        y + 2,
        &hint,
        mix(slab.color, WHITE, 0.55),
        true,
    );
    if moving {
        // A few sparkles on the open slab.
        let tick = (anim.opened / 0.11) as u64;
        let longest = slab.title.len().max(total).max(hint.chars().count()) as i32;
        let from = tx + longest + 3;
        let room = (i32::from(rect.right()) - from - 1).max(0);
        for n in 0..3u64 {
            let r = |salt: u64| noise(tick, n, salt);
            let sx = from + (r(1) * f64::from(room)) as i32;
            let sy = y + (r(2) * f64::from(rect.height)) as i32;
            if sx < i32::from(rect.right()) && sy < i32::from(rect.bottom()) {
                let symbol = ["·", "+", "*"][(r(3) * 3.0) as usize % 3];
                put_behind(buf, sx, sy, symbol, mix(slab.color, WHITE, 0.7));
            }
        }
    }
}

/// Lights the pressed slab in a captured frame, so a screen change starts
/// from a flash.
pub fn flash_slab(buf: &mut Buffer, rect: Rect) {
    let rect = rect.intersection(buf.area);
    for y in rect.top()..rect.bottom() {
        for x in rect.left()..rect.right() {
            let cell = &mut buf[(x, y)];
            cell.bg = Color::Rgb(235, 235, 245);
            cell.fg = Color::Rgb(20, 20, 26);
        }
    }
}
