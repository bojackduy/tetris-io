use super::flow::{
    CHEESE_MAX_TARGET, CHEESE_MIN_TARGET, FORTY_LINES_MAX_TARGET, FORTY_LINES_MIN_TARGET, GameMode,
    MENU_BLITZ, MENU_CHEESE, MENU_FORTY_LINES, MENU_HOST, MENU_ITEMS, MENU_JOIN, MENU_NEW_GAME,
    MENU_PRACTICE, MENU_SCORES, MENU_SETTINGS, adjust_blitz_duration, adjust_cheese_target,
    adjust_forty_lines_target, move_selection, parse_blitz_entry, parse_lines_entry,
};

use super::practice::{Pack, filter_catalog};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiKey {
    Up,
    Down,
    Left,
    Right,
    Enter,
    Esc,
    Backspace,
    Char(char),
    Other,
}

impl UiKey {
    /// Vim's `h` `j` `k` `l` as the arrow keys. For screens that are a list of
    /// choices only: where text is typed, the letters must stay letters.
    pub fn vim_nav(self) -> Self {
        match self {
            UiKey::Char('h' | 'H') => UiKey::Left,
            UiKey::Char('j' | 'J') => UiKey::Down,
            UiKey::Char('k' | 'K') => UiKey::Up,
            UiKey::Char('l' | 'L') => UiKey::Right,
            other => other,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuIntent {
    None,
    StartMode(GameMode),
    Practice,
    Host,
    Join,
    Scores,
    Settings,
    Quit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PracticeMenuIntent {
    None,
    Start(Pack),
    BackToMenu,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PauseIntent {
    None,
    Resume,
    Menu,
    Quit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameOverIntent {
    None,
    Retry,
    Menu,
    Quit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetOverIntent {
    None,
    Lobby,
    Leave,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SettingsIntent {
    None,
    AdjustTiming {
        item: super::flow::SettingItem,
        direction: i32,
    },
    ApplyBinding {
        item: super::flow::SettingItem,
    },
    BackToMenu,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameEntryIntent {
    None,
    Save,
    SaveDefault,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JoinInputIntent {
    None,
    BackToMenu,
    Connect,
}

/// Longest number that can be typed onto a menu entry (`10:00`).
const MENU_NUMBER_CHARS: usize = 5;

/// Typing a number onto a menu entry that has one (Blitz, 40 Lines, Cheese
/// Race): digits start it, Enter sets it, Esc drops it. Returns true when the
/// key was used here and must not reach the menu itself.
pub fn reduce_menu_number(
    selected: usize,
    key: UiKey,
    typed: &mut Option<String>,
    blitz_duration_secs: &mut u64,
    forty_lines_target: &mut u32,
    cheese_target: &mut u32,
) -> bool {
    if !matches!(selected, MENU_BLITZ | MENU_FORTY_LINES | MENU_CHEESE) {
        *typed = None;
        return false;
    }
    match key {
        UiKey::Char(c) if c.is_ascii_digit() || (c == ':' && selected == MENU_BLITZ) => {
            let text = typed.get_or_insert_with(String::new);
            let fits = text.chars().count() < MENU_NUMBER_CHARS;
            let second_colon = c == ':' && (text.contains(':') || text.is_empty());
            if fits && !second_colon {
                text.push(c);
            }
            true
        }
        UiKey::Backspace if typed.is_some() => {
            if let Some(text) = typed.as_mut() {
                text.pop();
                if text.is_empty() {
                    *typed = None;
                }
            }
            true
        }
        UiKey::Enter if typed.is_some() => {
            let text = typed.take().unwrap_or_default();
            match selected {
                MENU_BLITZ => {
                    if let Some(secs) = parse_blitz_entry(&text) {
                        *blitz_duration_secs = secs;
                    }
                }
                MENU_FORTY_LINES => {
                    if let Some(lines) =
                        parse_lines_entry(&text, FORTY_LINES_MIN_TARGET, FORTY_LINES_MAX_TARGET)
                    {
                        *forty_lines_target = lines;
                    }
                }
                _ => {
                    if let Some(lines) =
                        parse_lines_entry(&text, CHEESE_MIN_TARGET, CHEESE_MAX_TARGET)
                    {
                        *cheese_target = lines;
                    }
                }
            }
            true
        }
        UiKey::Esc if typed.is_some() => {
            *typed = None;
            true
        }
        // A stray letter must not quit the game or lose the number.
        UiKey::Char(_) if typed.is_some() => true,
        _ => {
            // Arrows and the like end the typing and do what they always do.
            *typed = None;
            false
        }
    }
}

pub fn reduce_menu_input(
    selected: &mut usize,
    key: UiKey,
    blitz_duration_secs: &mut u64,
    forty_lines_target: &mut u32,
    cheese_target: &mut u32,
) -> MenuIntent {
    match key {
        UiKey::Up => {
            move_selection(selected, MENU_ITEMS.len(), -1);
            MenuIntent::None
        }
        UiKey::Down => {
            move_selection(selected, MENU_ITEMS.len(), 1);
            MenuIntent::None
        }
        UiKey::Left => {
            if *selected == MENU_BLITZ {
                *blitz_duration_secs = adjust_blitz_duration(*blitz_duration_secs, -1);
            } else if *selected == MENU_FORTY_LINES {
                *forty_lines_target = adjust_forty_lines_target(*forty_lines_target, -1);
            } else if *selected == MENU_CHEESE {
                *cheese_target = adjust_cheese_target(*cheese_target, -1);
            }
            MenuIntent::None
        }
        UiKey::Right => {
            if *selected == MENU_BLITZ {
                *blitz_duration_secs = adjust_blitz_duration(*blitz_duration_secs, 1);
            } else if *selected == MENU_FORTY_LINES {
                *forty_lines_target = adjust_forty_lines_target(*forty_lines_target, 1);
            } else if *selected == MENU_CHEESE {
                *cheese_target = adjust_cheese_target(*cheese_target, 1);
            }
            MenuIntent::None
        }
        UiKey::Enter => match *selected {
            MENU_NEW_GAME => MenuIntent::StartMode(GameMode::Endless),
            MENU_BLITZ => MenuIntent::StartMode(GameMode::Blitz {
                duration_secs: *blitz_duration_secs,
            }),
            MENU_FORTY_LINES => MenuIntent::StartMode(GameMode::FortyLines {
                target: *forty_lines_target,
            }),
            MENU_CHEESE => MenuIntent::StartMode(GameMode::Cheese {
                target: *cheese_target,
            }),
            MENU_PRACTICE => MenuIntent::Practice,
            MENU_HOST => MenuIntent::Host,
            MENU_JOIN => MenuIntent::Join,
            MENU_SCORES => MenuIntent::Scores,
            MENU_SETTINGS => MenuIntent::Settings,
            _ => MenuIntent::Quit,
        },
        UiKey::Esc => MenuIntent::Quit,
        UiKey::Char('q') | UiKey::Char('Q') => MenuIntent::Quit,
        _ => MenuIntent::None,
    }
}

/// Longest search query in the Practice browser.
const PRACTICE_SEARCH_CHARS: usize = 24;

/// Navigation and live search for the Practice browser screen.
pub fn reduce_practice_menu_input(
    selected: &mut usize,
    query: &mut String,
    key: UiKey,
) -> PracticeMenuIntent {
    let matches = filter_catalog(query);
    if !matches.is_empty() && *selected >= matches.len() {
        *selected = matches.len() - 1;
    }
    match key {
        UiKey::Up => {
            move_selection(selected, matches.len(), -1);
            PracticeMenuIntent::None
        }
        UiKey::Down => {
            move_selection(selected, matches.len(), 1);
            PracticeMenuIntent::None
        }
        UiKey::Left | UiKey::Right => {
            // Jump to the first item of the previous or next category present.
            if matches.is_empty() {
                return PracticeMenuIntent::None;
            }
            let mut starts: Vec<usize> = Vec::new();
            let mut prev = None;
            for (idx, info) in matches.iter().enumerate() {
                if prev != Some(info.category) {
                    starts.push(idx);
                    prev = Some(info.category);
                }
            }
            let cur_cat = starts.iter().rposition(|&s| s <= *selected).unwrap_or(0);
            let next_cat = if key == UiKey::Right {
                (cur_cat + 1) % starts.len()
            } else {
                (cur_cat + starts.len() - 1) % starts.len()
            };
            *selected = starts[next_cat];
            PracticeMenuIntent::None
        }
        UiKey::Enter => matches
            .get(*selected)
            .map_or(PracticeMenuIntent::None, |info| {
                PracticeMenuIntent::Start(info.pack)
            }),
        UiKey::Esc => {
            if !query.is_empty() {
                query.clear();
                *selected = 0;
                PracticeMenuIntent::None
            } else {
                PracticeMenuIntent::BackToMenu
            }
        }
        UiKey::Backspace => {
            if query.pop().is_some() {
                *selected = 0;
            }
            PracticeMenuIntent::None
        }
        UiKey::Char(c) if !c.is_control() && query.chars().count() < PRACTICE_SEARCH_CHARS => {
            query.push(c);
            *selected = 0;
            PracticeMenuIntent::None
        }
        _ => PracticeMenuIntent::None,
    }
}

pub fn reduce_game_over_input(
    selected: &mut usize,
    key: UiKey,
    options_len: usize,
) -> GameOverIntent {
    match key {
        UiKey::Up => {
            move_selection(selected, options_len, -1);
            GameOverIntent::None
        }
        UiKey::Down => {
            move_selection(selected, options_len, 1);
            GameOverIntent::None
        }
        UiKey::Enter => match *selected {
            0 => GameOverIntent::Retry,
            1 => GameOverIntent::Menu,
            _ => GameOverIntent::Quit,
        },
        UiKey::Esc => GameOverIntent::Menu,
        _ => GameOverIntent::None,
    }
}

pub fn reduce_paused_input(selected: &mut usize, key: UiKey, options_len: usize) -> PauseIntent {
    match key {
        UiKey::Esc | UiKey::Char('p') | UiKey::Char('P') => PauseIntent::Resume,
        UiKey::Up => {
            move_selection(selected, options_len, -1);
            PauseIntent::None
        }
        UiKey::Down => {
            move_selection(selected, options_len, 1);
            PauseIntent::None
        }
        UiKey::Enter => match *selected {
            0 => PauseIntent::Resume,
            1 => PauseIntent::Menu,
            _ => PauseIntent::Quit,
        },
        _ => PauseIntent::None,
    }
}

pub fn reduce_net_over_input(
    selected: &mut usize,
    key: UiKey,
    options_len: usize,
) -> NetOverIntent {
    match key {
        UiKey::Up => {
            move_selection(selected, options_len, -1);
            NetOverIntent::None
        }
        UiKey::Down => {
            move_selection(selected, options_len, 1);
            NetOverIntent::None
        }
        UiKey::Enter => match *selected {
            0 => NetOverIntent::Lobby,
            _ => NetOverIntent::Leave,
        },
        UiKey::Esc => NetOverIntent::Lobby,
        _ => NetOverIntent::None,
    }
}

pub fn reduce_simple_back_input(key: UiKey) -> bool {
    matches!(key, UiKey::Esc | UiKey::Enter)
}

pub fn reduce_settings_input(
    selected: &mut usize,
    capture: &mut Option<super::flow::SettingItem>,
    key: UiKey,
) -> SettingsIntent {
    if let Some(item) = *capture {
        match key {
            UiKey::Esc => {
                *capture = None;
                SettingsIntent::None
            }
            _ => {
                *capture = None;
                SettingsIntent::ApplyBinding { item }
            }
        }
    } else {
        let item = super::flow::SETTINGS_ITEMS[*selected];
        match key {
            UiKey::Up => {
                move_selection(selected, super::flow::SETTINGS_ITEMS.len(), -1);
                SettingsIntent::None
            }
            UiKey::Down => {
                move_selection(selected, super::flow::SETTINGS_ITEMS.len(), 1);
                SettingsIntent::None
            }
            UiKey::Left => SettingsIntent::AdjustTiming {
                item,
                direction: -1,
            },
            UiKey::Right => SettingsIntent::AdjustTiming { item, direction: 1 },
            UiKey::Enter => {
                if item == super::flow::SettingItem::Back {
                    SettingsIntent::BackToMenu
                } else if item.is_binding() {
                    *capture = Some(item);
                    SettingsIntent::None
                } else {
                    SettingsIntent::AdjustTiming { item, direction: 1 }
                }
            }
            UiKey::Esc => SettingsIntent::BackToMenu,
            _ => SettingsIntent::None,
        }
    }
}

pub fn reduce_name_entry_input(
    name_input: &mut String,
    key: UiKey,
    max_len: usize,
) -> NameEntryIntent {
    match key {
        UiKey::Esc => NameEntryIntent::SaveDefault,
        UiKey::Enter => NameEntryIntent::Save,
        UiKey::Backspace => {
            name_input.pop();
            NameEntryIntent::None
        }
        UiKey::Char(c) => {
            if (c.is_ascii_graphic() || c == ' ') && name_input.len() < max_len {
                name_input.push(c);
            }
            NameEntryIntent::None
        }
        _ => NameEntryIntent::None,
    }
}

pub fn reduce_join_input(
    join_input: &mut String,
    join_error: &mut Option<String>,
    key: UiKey,
) -> JoinInputIntent {
    match key {
        UiKey::Esc => {
            *join_error = None;
            JoinInputIntent::BackToMenu
        }
        UiKey::Enter => JoinInputIntent::Connect,
        UiKey::Backspace => {
            join_input.pop();
            *join_error = None;
            JoinInputIntent::None
        }
        UiKey::Char(c) => {
            if c.is_ascii_graphic() || c == ' ' {
                join_input.push(c);
                *join_error = None;
            }
            JoinInputIntent::None
        }
        _ => JoinInputIntent::None,
    }
}

#[cfg(test)]
mod tests {
    use super::super::flow::{
        BLITZ_DEFAULT_SECS, CHEESE_DEFAULT_TARGET, FORTY_LINES_DEFAULT_TARGET, SettingItem,
    };
    use super::*;

    fn type_onto(selected: usize, keys: &str) -> (Option<String>, u64, u32, u32, Vec<bool>) {
        let (mut typed, mut blitz, mut forty, mut cheese) = (None, 120, 40, 10);
        let used = keys
            .chars()
            .map(|c| {
                let key = match c {
                    '\n' => UiKey::Enter,
                    '<' => UiKey::Backspace,
                    '!' => UiKey::Esc,
                    '^' => UiKey::Up,
                    other => UiKey::Char(other),
                };
                reduce_menu_number(
                    selected,
                    key,
                    &mut typed,
                    &mut blitz,
                    &mut forty,
                    &mut cheese,
                )
            })
            .collect();
        (typed, blitz, forty, cheese, used)
    }

    #[test]
    fn a_number_typed_on_a_mode_sets_it_on_enter_and_stays_in_range() {
        assert_eq!(type_onto(MENU_CHEESE, "100\n").3, 100);
        assert_eq!(type_onto(MENU_CHEESE, "5\n").3, 10, "below the minimum");
        assert_eq!(
            type_onto(MENU_CHEESE, "99999\n").3,
            1000,
            "above the maximum"
        );
        assert_eq!(type_onto(MENU_FORTY_LINES, "150\n").2, 150);
        assert_eq!(type_onto(MENU_BLITZ, "90\n").1, 90, "seconds");
        assert_eq!(
            type_onto(MENU_BLITZ, "5\n").1,
            300,
            "up to 10 means minutes"
        );
        assert_eq!(type_onto(MENU_BLITZ, "1:30\n").1, 90);
        assert_eq!(
            type_onto(MENU_BLITZ, "45:00\n").1,
            600,
            "capped at ten minutes"
        );
    }

    #[test]
    fn typing_can_be_corrected_or_dropped_and_other_keys_pass_through() {
        let (typed, _, _, cheese, used) = type_onto(MENU_CHEESE, "12<5");
        assert_eq!(
            (typed.as_deref(), cheese),
            (Some("15"), 10),
            "nothing is set before Enter"
        );
        assert!(used.iter().all(|u| *u));
        let (typed, _, _, cheese, used) = type_onto(MENU_CHEESE, "77!");
        assert_eq!(
            (typed, cheese, used[2]),
            (None, 10, true),
            "Esc drops it and is not a quit"
        );
        let (typed, _, _, cheese, used) = type_onto(MENU_CHEESE, "77^");
        assert_eq!(
            (typed, cheese, used[2]),
            (None, 10, false),
            "an arrow ends typing and still moves"
        );
        // Entries without a number ignore digits; Enter with nothing typed still plays.
        assert_eq!(type_onto(MENU_HOST, "5").4, [false]);
        assert_eq!(type_onto(MENU_CHEESE, "\n").4, [false]);
        // A stray letter while typing is ignored: `q` does not quit, the number stays.
        let (typed, _, _, _, used) = type_onto(MENU_CHEESE, "12q");
        assert_eq!((typed.as_deref(), used[2]), (Some("12"), true));
        // Only Blitz takes a colon, and only one.
        assert_eq!(type_onto(MENU_CHEESE, "1:2").0.as_deref(), Some("12"));
        assert_eq!(type_onto(MENU_BLITZ, "1:2:3").0.as_deref(), Some("1:23"));
    }

    #[test]
    fn vim_nav_maps_hjkl_to_arrows_and_leaves_everything_else() {
        for (key, want) in [
            ('h', UiKey::Left),
            ('J', UiKey::Down),
            ('k', UiKey::Up),
            ('L', UiKey::Right),
        ] {
            assert_eq!(UiKey::Char(key).vim_nav(), want);
        }
        for key in [
            UiKey::Char('q'),
            UiKey::Char('x'),
            UiKey::Enter,
            UiKey::Up,
            UiKey::Other,
        ] {
            assert_eq!(key.vim_nav(), key);
        }
    }

    #[test]
    fn menu_enter_new_game_starts_endless() {
        let mut selected = 0;
        let mut blitz = BLITZ_DEFAULT_SECS;
        let mut forty = FORTY_LINES_DEFAULT_TARGET;
        let mut cheese = CHEESE_DEFAULT_TARGET;
        let intent = reduce_menu_input(
            &mut selected,
            UiKey::Enter,
            &mut blitz,
            &mut forty,
            &mut cheese,
        );
        assert_eq!(intent, MenuIntent::StartMode(GameMode::Endless));
    }

    #[test]
    fn menu_adjusts_blitz_with_arrows() {
        let mut selected = MENU_BLITZ;
        let mut blitz = BLITZ_DEFAULT_SECS;
        let mut forty = FORTY_LINES_DEFAULT_TARGET;
        let mut cheese = CHEESE_DEFAULT_TARGET;
        let _ = reduce_menu_input(
            &mut selected,
            UiKey::Right,
            &mut blitz,
            &mut forty,
            &mut cheese,
        );
        assert!(blitz > BLITZ_DEFAULT_SECS);
    }

    #[test]
    fn practice_menu_opens_filters_jumps_categories_and_starts() {
        let mut selected = MENU_PRACTICE;
        let (mut blitz, mut forty, mut cheese) = (120, 40, 10);
        assert_eq!(
            reduce_menu_input(
                &mut selected,
                UiKey::Enter,
                &mut blitz,
                &mut forty,
                &mut cheese,
            ),
            MenuIntent::Practice
        );
        let mut sel = 0;
        let mut query = String::new();
        // Right jumps to the second category (Methods).
        reduce_practice_menu_input(&mut sel, &mut query, UiKey::Right);
        assert_eq!(
            filter_catalog(&query)[sel].category,
            super::super::practice::Category::Methods
        );
        // Typing filters live and resets selection to 0.
        for c in "stsd".chars() {
            reduce_practice_menu_input(&mut sel, &mut query, UiKey::Char(c));
        }
        assert_eq!(sel, 0);
        assert_eq!(
            reduce_practice_menu_input(&mut sel, &mut query, UiKey::Enter),
            PracticeMenuIntent::Start(Pack::Stsd)
        );
        // Esc clears search first; a second Esc goes back to menu.
        assert_eq!(
            reduce_practice_menu_input(&mut sel, &mut query, UiKey::Esc),
            PracticeMenuIntent::None
        );
        assert!(query.is_empty());
        assert_eq!(
            reduce_practice_menu_input(&mut sel, &mut query, UiKey::Esc),
            PracticeMenuIntent::BackToMenu
        );
    }

    #[test]
    fn menu_quit_keys_trigger_quit_intent() {
        let mut selected = 0;
        let mut blitz = BLITZ_DEFAULT_SECS;
        let mut forty = FORTY_LINES_DEFAULT_TARGET;
        let mut cheese = CHEESE_DEFAULT_TARGET;
        let intent_esc = reduce_menu_input(
            &mut selected,
            UiKey::Esc,
            &mut blitz,
            &mut forty,
            &mut cheese,
        );
        let intent_q = reduce_menu_input(
            &mut selected,
            UiKey::Char('q'),
            &mut blitz,
            &mut forty,
            &mut cheese,
        );
        assert_eq!(intent_esc, MenuIntent::Quit);
        assert_eq!(intent_q, MenuIntent::Quit);
    }

    #[test]
    fn pause_enter_resume_intent() {
        let mut selected = 0;
        let intent = reduce_paused_input(&mut selected, UiKey::Enter, 3);
        assert_eq!(intent, PauseIntent::Resume);
    }

    #[test]
    fn game_over_enter_menu_when_selected_second() {
        let mut selected = 1;
        let intent = reduce_game_over_input(&mut selected, UiKey::Enter, 3);
        assert_eq!(intent, GameOverIntent::Menu);
    }

    #[test]
    fn settings_enter_back_returns_back_intent() {
        let mut selected = super::super::flow::SETTINGS_ITEMS
            .iter()
            .position(|item| *item == SettingItem::Back)
            .unwrap_or(0);
        let mut capture = None;
        let intent = reduce_settings_input(&mut selected, &mut capture, UiKey::Enter);
        assert_eq!(intent, SettingsIntent::BackToMenu);
    }

    #[test]
    fn name_entry_backspace_edits_text() {
        let mut name = "Alex".to_string();
        let intent = reduce_name_entry_input(&mut name, UiKey::Backspace, 12);
        assert_eq!(intent, NameEntryIntent::None);
        assert_eq!(name, "Ale");
    }

    #[test]
    fn join_input_escape_returns_back() {
        let mut input = "127.0.0.1:4000".to_string();
        let mut err = Some("x".to_string());
        let intent = reduce_join_input(&mut input, &mut err, UiKey::Esc);
        assert_eq!(intent, JoinInputIntent::BackToMenu);
        assert_eq!(err, None);
    }
}
