use super::practice::Pack;

pub const MENU_ITEMS: [&str; 10] = [
    "New Game",
    "Blitz",
    "40 Lines",
    "Cheese Race",
    "Practice",
    "Host Multiplayer",
    "Join Multiplayer",
    "High Scores",
    "Settings",
    "Quit",
];
pub const MENU_NEW_GAME: usize = 0;
pub const MENU_BLITZ: usize = 1;
pub const MENU_FORTY_LINES: usize = 2;
pub const MENU_CHEESE: usize = 3;
pub const MENU_PRACTICE: usize = 4;
pub const MENU_HOST: usize = 5;
pub const MENU_JOIN: usize = 6;
pub const MENU_SCORES: usize = 7;
pub const MENU_SETTINGS: usize = 8;
pub const GAME_OVER_ITEMS: [&str; 3] = ["Retry", "Menu", "Quit"];
pub const NET_OVER_ITEMS: [&str; 2] = ["Lobby", "Leave room"];
pub const PAUSE_ITEMS: [&str; 3] = ["Resume", "Menu", "Quit"];
pub const BLITZ_DEFAULT_SECS: u64 = 120;
pub const BLITZ_MIN_SECS: u64 = 30;
pub const BLITZ_MAX_SECS: u64 = 600;
pub const BLITZ_STEP_SECS: u64 = 30;
pub const FORTY_LINES_DEFAULT_TARGET: u32 = 40;
pub const FORTY_LINES_MIN_TARGET: u32 = 10;
pub const FORTY_LINES_MAX_TARGET: u32 = 1000;
pub const FORTY_LINES_STEP_TARGET: u32 = 10;
pub const CHEESE_DEFAULT_TARGET: u32 = 10;
pub const CHEESE_MIN_TARGET: u32 = 10;
pub const CHEESE_MAX_TARGET: u32 = 1000;
pub const CHEESE_STEP_TARGET: u32 = 1;

const BLITZ_LABEL_WIDTH: usize = 26;
const FORTY_LINES_LABEL_WIDTH: usize = 26;
const CHEESE_LABEL_WIDTH: usize = 26;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Menu {
        selected: usize,
    },
    Settings {
        selected: usize,
        capture: Option<SettingItem>,
    },
    Playing,
    Paused {
        selected: usize,
    },
    GameOver {
        selected: usize,
    },
    NameEntry,
    HighScores,
    NetJoinInput,
    /// The popup over the menu that asks for a name before hosting or joining.
    NetName {
        host: bool,
        /// Enter was pressed with no name; the popup says a name is needed.
        refused: bool,
    },
    /// In a room, between rounds (or still connecting).
    NetLobby {
        renaming: bool,
    },
    NetPlaying,
    /// Round results over the final boards.
    NetOver {
        selected: usize,
    },
    /// Searchable catalog of Practice techniques, grouped by category.
    PracticeMenu {
        selected: usize,
    },
}

impl Screen {
    /// Menu pages, as opposed to a game or an overlay on one.
    pub fn is_page(self) -> bool {
        matches!(
            self,
            Screen::Menu { .. }
                | Screen::PracticeMenu { .. }
                | Screen::Settings { .. }
                | Screen::HighScores
                | Screen::NetName { .. }
                | Screen::NetJoinInput
                | Screen::NetLobby { .. }
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameMode {
    Endless,
    Blitz {
        duration_secs: u64,
    },
    FortyLines {
        target: u32,
    },
    Cheese {
        target: u32,
    },
    /// Drills from one pack, one after another, until the player leaves.
    Practice {
        pack: Pack,
    },
}

impl GameMode {
    pub fn time_limit_secs(self) -> Option<u64> {
        match self {
            GameMode::Endless => None,
            GameMode::Blitz { duration_secs } => Some(duration_secs),
            GameMode::FortyLines { .. } => None,
            GameMode::Cheese { .. } => None,
            GameMode::Practice { .. } => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingItem {
    Das,
    Arr,
    RefHz,
    Dcd,
    SoftDropSpeed,
    SoundVolume,
    MusicVolume,
    GameMusicVolume,
    RotationSound,
    Ghost,
    Grid,
    Effects,
    Shake,
    Countdown,
    JstrisProfile,
    MoveLeft,
    MoveRight,
    SoftDrop,
    RotateLeft,
    RotateRight,
    Rotate180,
    Hold,
    HardDrop,
    Restart,
    Back,
}

impl SettingItem {
    pub fn label(self) -> &'static str {
        match self {
            SettingItem::Das => "DAS (ms)",
            SettingItem::Arr => "ARR (ms)",
            SettingItem::RefHz => "Jstris screen",
            SettingItem::Dcd => "DCD (ms)",
            SettingItem::SoftDropSpeed => "Soft-drop speed",
            SettingItem::SoundVolume => "Sound volume (%)",
            SettingItem::MusicVolume => "Menu music (%)",
            SettingItem::GameMusicVolume => "Game music (%)",
            SettingItem::RotationSound => "Rotation sound",
            SettingItem::Ghost => "Ghost piece",
            SettingItem::Grid => "Grid",
            SettingItem::Effects => "Effects",
            SettingItem::Shake => "Shake (%)",
            SettingItem::Countdown => "READY / GO",
            SettingItem::JstrisProfile => "Apply Jstris profile",
            SettingItem::MoveLeft => "Move Left",
            SettingItem::MoveRight => "Move Right",
            SettingItem::SoftDrop => "Soft Drop",
            SettingItem::RotateLeft => "Rotate Left",
            SettingItem::RotateRight => "Rotate Right",
            SettingItem::Rotate180 => "Rotate 180",
            SettingItem::Hold => "Hold",
            SettingItem::HardDrop => "Hard Drop",
            SettingItem::Restart => "Restart",
            SettingItem::Back => "Back",
        }
    }

    /// Section of the settings page this item belongs to.
    pub fn group(self) -> &'static str {
        match self {
            SettingItem::Das
            | SettingItem::Arr
            | SettingItem::RefHz
            | SettingItem::Dcd
            | SettingItem::SoftDropSpeed
            | SettingItem::JstrisProfile => "HANDLING",
            SettingItem::SoundVolume
            | SettingItem::MusicVolume
            | SettingItem::GameMusicVolume
            | SettingItem::RotationSound => "SOUND",
            SettingItem::Ghost
            | SettingItem::Grid
            | SettingItem::Effects
            | SettingItem::Shake
            | SettingItem::Countdown => "LOOK",
            SettingItem::Back => "",
            _ => "CONTROLS",
        }
    }

    pub fn is_binding(self) -> bool {
        matches!(
            self,
            SettingItem::MoveLeft
                | SettingItem::MoveRight
                | SettingItem::SoftDrop
                | SettingItem::RotateLeft
                | SettingItem::RotateRight
                | SettingItem::Rotate180
                | SettingItem::Hold
                | SettingItem::HardDrop
                | SettingItem::Restart
        )
    }
}

pub const SETTINGS_ITEMS: [SettingItem; 25] = [
    SettingItem::Das,
    SettingItem::Arr,
    SettingItem::RefHz,
    SettingItem::Dcd,
    SettingItem::SoftDropSpeed,
    SettingItem::JstrisProfile,
    SettingItem::SoundVolume,
    SettingItem::MusicVolume,
    SettingItem::GameMusicVolume,
    SettingItem::RotationSound,
    SettingItem::Ghost,
    SettingItem::Grid,
    SettingItem::Effects,
    SettingItem::Shake,
    SettingItem::Countdown,
    SettingItem::MoveLeft,
    SettingItem::MoveRight,
    SettingItem::SoftDrop,
    SettingItem::RotateLeft,
    SettingItem::RotateRight,
    SettingItem::Rotate180,
    SettingItem::Hold,
    SettingItem::HardDrop,
    SettingItem::Restart,
    SettingItem::Back,
];

pub fn format_time_mmss(duration_secs: u64) -> String {
    format!("{}:{:02}", duration_secs / 60, duration_secs % 60)
}

pub fn mode_label(mode: GameMode) -> String {
    match mode {
        GameMode::Endless => "Endless".to_string(),
        GameMode::Blitz { duration_secs } => format!("Blitz {}", format_time_mmss(duration_secs)),
        GameMode::FortyLines { target } => format!("40 Lines {}", target),
        GameMode::Cheese { target } => format!("Cheese {}", target),
        GameMode::Practice { pack } => format!("Practice {}", pack.label()),
    }
}

pub fn menu_items(
    blitz_duration_secs: u64,
    forty_lines_target: u32,
    cheese_target: u32,
) -> Vec<String> {
    MENU_ITEMS
        .iter()
        .enumerate()
        .map(|(idx, label)| match idx {
            MENU_BLITZ => format_blitz_menu_item(blitz_duration_secs),
            MENU_FORTY_LINES => format_forty_lines_menu_item(forty_lines_target),
            MENU_CHEESE => format_cheese_menu_item(cheese_target),
            _ => (*label).to_string(),
        })
        .collect()
}

pub fn format_blitz_menu_item(duration_secs: u64) -> String {
    let time_label = format_time_mmss(duration_secs);
    format!(
        "{:<width$} {}",
        "Blitz",
        time_label,
        width = BLITZ_LABEL_WIDTH
    )
}

pub fn format_forty_lines_menu_item(target: u32) -> String {
    format!(
        "{:<width$} {}",
        "40 Lines",
        target,
        width = FORTY_LINES_LABEL_WIDTH
    )
}

pub fn format_cheese_menu_item(target: u32) -> String {
    format!(
        "{:<width$} {}",
        "Cheese Race",
        target,
        width = CHEESE_LABEL_WIDTH
    )
}

/// A Blitz length as typed: `m:ss`, a number of minutes up to 10, or seconds.
/// The result is kept inside the allowed range.
pub fn parse_blitz_entry(text: &str) -> Option<u64> {
    let secs = match text.split_once(':') {
        Some((minutes, seconds)) => {
            let seconds = if seconds.is_empty() {
                0
            } else {
                seconds.parse::<u64>().ok()?
            };
            minutes
                .parse::<u64>()
                .ok()?
                .checked_mul(60)?
                .checked_add(seconds)?
        }
        None => {
            let number = text.parse::<u64>().ok()?;
            if number <= BLITZ_MAX_SECS / 60 {
                number * 60
            } else {
                number
            }
        }
    };
    Some(secs.clamp(BLITZ_MIN_SECS, BLITZ_MAX_SECS))
}

/// A line count as typed, kept inside `min..=max`.
pub fn parse_lines_entry(text: &str, min: u32, max: u32) -> Option<u32> {
    Some(text.parse::<u32>().ok()?.clamp(min, max))
}

/// The menu entries, with what is being typed in place of the selected value.
/// A trailing `_` tells the menu to draw it as a field.
pub fn menu_items_typing(
    blitz_duration_secs: u64,
    forty_lines_target: u32,
    cheese_target: u32,
    selected: usize,
    typed: Option<&str>,
) -> Vec<String> {
    let mut items = menu_items(blitz_duration_secs, forty_lines_target, cheese_target);
    if let (Some(typed), Some(item)) = (typed, items.get_mut(selected))
        && matches!(selected, MENU_BLITZ | MENU_FORTY_LINES | MENU_CHEESE)
    {
        let label = MENU_ITEMS[selected];
        *item = format!("{label:<26} {typed}_");
    }
    items
}

pub fn adjust_blitz_duration(duration_secs: u64, direction: i32) -> u64 {
    let delta = direction as i64 * BLITZ_STEP_SECS as i64;
    clamp_u64(duration_secs, delta, BLITZ_MIN_SECS, BLITZ_MAX_SECS)
}

pub fn adjust_forty_lines_target(target: u32, direction: i32) -> u32 {
    let delta = direction as i64 * FORTY_LINES_STEP_TARGET as i64;
    clamp_u64(
        target as u64,
        delta,
        FORTY_LINES_MIN_TARGET as u64,
        FORTY_LINES_MAX_TARGET as u64,
    ) as u32
}

pub fn adjust_cheese_target(target: u32, direction: i32) -> u32 {
    let delta = direction as i64 * CHEESE_STEP_TARGET as i64;
    clamp_u64(
        target as u64,
        delta,
        CHEESE_MIN_TARGET as u64,
        CHEESE_MAX_TARGET as u64,
    ) as u32
}

pub fn clamp_u64(value: u64, delta: i64, min: u64, max: u64) -> u64 {
    let mut v = value as i64 + delta;
    if v < min as i64 {
        v = min as i64;
    }
    if v > max as i64 {
        v = max as i64;
    }
    v as u64
}

pub fn move_selection(selected: &mut usize, len: usize, direction: i32) {
    if len == 0 {
        return;
    }
    let len_i = len as i32;
    let mut idx = *selected as i32 + direction;
    if idx < 0 {
        idx = len_i - 1;
    } else if idx >= len_i {
        idx = 0;
    }
    *selected = idx as usize;
}

#[cfg(test)]
mod screen_tests {
    use super::*;

    #[test]
    fn pages_are_the_menu_screens_not_games_or_their_overlays() {
        for page in [
            Screen::Menu { selected: 0 },
            Screen::PracticeMenu { selected: 0 },
            Screen::Settings {
                selected: 0,
                capture: None,
            },
            Screen::HighScores,
            Screen::NetName {
                host: true,
                refused: false,
            },
            Screen::NetJoinInput,
            Screen::NetLobby { renaming: false },
        ] {
            assert!(page.is_page(), "{page:?}");
        }
        for other in [
            Screen::Playing,
            Screen::Paused { selected: 0 },
            Screen::GameOver { selected: 0 },
            Screen::NameEntry,
            Screen::NetPlaying,
            Screen::NetOver { selected: 0 },
        ] {
            assert!(!other.is_page(), "{other:?}");
        }
    }
}
