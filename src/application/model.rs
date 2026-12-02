use super::flow::{BLITZ_DEFAULT_SECS, CHEESE_DEFAULT_TARGET, FORTY_LINES_DEFAULT_TARGET, Screen};
use super::practice::Pack;

#[derive(Debug, Clone)]
pub struct PendingScore {
    pub score: u32,
    pub lines: u32,
    pub time_secs: u64,
    pub mode: String,
}

/// A room turned out to run another tetris-io version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionGap {
    /// The room is newer than this build, so this player should update.
    pub host_newer: bool,
    /// The room's tetris-io version, when it says.
    pub host_app: Option<String>,
}

#[derive(Debug, Clone)]
pub struct AppState {
    pub screen: Screen,
    pub join_input: String,
    pub join_error: Option<String>,
    /// Shown over the join page after a room of another version.
    pub version_gap: Option<VersionGap>,
    pub name_input: String,
    pub pending_score: Option<PendingScore>,
    pub blitz_duration_secs: u64,
    pub forty_lines_target: u32,
    pub cheese_target: u32,
    /// Search filter typed in the Practice browser.
    pub practice_search: String,
    /// Last launched Practice pack.
    pub practice_pack: Pack,
    /// Digits being typed onto the selected menu entry.
    pub menu_number: Option<String>,
    pub exit: bool,
}

impl Default for AppState {
    fn default() -> Self {
        Self {
            screen: Screen::Menu { selected: 0 },
            join_input: String::new(),
            join_error: None,
            version_gap: None,
            name_input: String::new(),
            pending_score: None,
            blitz_duration_secs: BLITZ_DEFAULT_SECS,
            forty_lines_target: FORTY_LINES_DEFAULT_TARGET,
            cheese_target: CHEESE_DEFAULT_TARGET,
            practice_search: String::new(),
            practice_pack: Pack::Tki,
            menu_number: None,
            exit: false,
        }
    }
}
