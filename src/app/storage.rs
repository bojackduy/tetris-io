use std::io;
use std::path::PathBuf;

use crate::adapters::input::{KeyBindings, keycode_from_storage, keycode_to_storage};
use crate::adapters::storage::{HighScoreEntry, SqliteStorage, StoredConfig};
use crate::application::ports::{ConfigPort, HighScorePort};

use crate::app::config::AppConfig;

#[derive(Debug, Clone)]
pub struct HighScore {
    pub name: String,
    pub score: u32,
    pub lines: u32,
    pub time_secs: u64,
    pub mode: String,
}

pub struct Storage {
    inner: SqliteStorage,
}

impl Storage {
    pub fn open_default() -> io::Result<Self> {
        Ok(Self {
            inner: SqliteStorage::open_default()?,
        })
    }

    pub fn open(path: PathBuf) -> io::Result<Self> {
        Ok(Self {
            inner: SqliteStorage::open(path)?,
        })
    }

    /// Name shown to other players in multiplayer rooms.
    pub fn load_player_name(&self) -> io::Result<Option<String>> {
        self.inner.load_player_name()
    }

    pub fn save_player_name(&self, name: &str) -> io::Result<()> {
        self.inner.save_player_name(name)
    }

    pub fn load_config(&self) -> io::Result<Option<AppConfig>> {
        let row = self.inner.load_config()?;
        let Some(stored) = row else {
            return Ok(None);
        };

        let defaults = AppConfig::default();
        let key_bindings = KeyBindings {
            move_left: keycode_from_storage(&stored.key_move_left)
                .unwrap_or(defaults.key_bindings.move_left),
            move_right: keycode_from_storage(&stored.key_move_right)
                .unwrap_or(defaults.key_bindings.move_right),
            soft_drop: keycode_from_storage(&stored.key_soft_drop)
                .unwrap_or(defaults.key_bindings.soft_drop),
            rotate_left: keycode_from_storage(&stored.key_rotate_left)
                .unwrap_or(defaults.key_bindings.rotate_left),
            rotate_right: keycode_from_storage(&stored.key_rotate_right)
                .unwrap_or(defaults.key_bindings.rotate_right),
            rotate_180: keycode_from_storage(&stored.key_rotate_180)
                .unwrap_or(defaults.key_bindings.rotate_180),
            hold: keycode_from_storage(&stored.key_hold).unwrap_or(defaults.key_bindings.hold),
            hard_drop: keycode_from_storage(&stored.key_hard_drop)
                .unwrap_or(defaults.key_bindings.hard_drop),
            quit: keycode_from_storage(&stored.key_quit).unwrap_or(defaults.key_bindings.quit),
            restart: keycode_from_storage(&stored.key_restart)
                .unwrap_or(defaults.key_bindings.restart),
        };

        let config = AppConfig {
            gravity_ms: stored.gravity_ms.clamp(1, 60_000),
            frame_ms: stored.frame_ms.clamp(4, 1000),
            das_ms: stored.das_ms.min(1000),
            arr_ms: stored.arr_ms.min(200),
            dcd_ms: stored.dcd_ms.min(500),
            soft_drop_factor: stored.soft_drop_factor.min(1000),
            lock_delay_ms: stored.lock_delay_ms.clamp(1, 5000),
            lock_reset_limit: stored.lock_reset_limit.min(100),
            sound_volume: stored.sound_volume.min(100),
            rotation_sound: stored.rotation_sound,
            ghost: stored.ghost,
            grid_style: stored.grid_style.min(4),
            ref_hz: stored.ref_hz.min(1000),
            effects: stored.effects.min(2),
            shake_pct: stored.shake_pct.min(200),
            music_volume: stored.music_volume.min(100),
            game_music_volume: stored.game_music_volume.min(100),
            countdown: stored.countdown,
            key_bindings,
        };

        Ok(Some(config))
    }

    pub fn save_config(&self, config: &AppConfig) -> io::Result<()> {
        let KeyBindings {
            move_left,
            move_right,
            soft_drop,
            rotate_left,
            rotate_right,
            rotate_180,
            hold,
            hard_drop,
            quit,
            restart,
        } = config.key_bindings;

        let stored = StoredConfig {
            gravity_ms: config.gravity_ms,
            frame_ms: config.frame_ms,
            das_ms: config.das_ms,
            arr_ms: config.arr_ms,
            dcd_ms: config.dcd_ms,
            soft_drop_factor: config.soft_drop_factor,
            lock_delay_ms: config.lock_delay_ms,
            lock_reset_limit: config.lock_reset_limit,
            sound_volume: config.sound_volume,
            rotation_sound: config.rotation_sound,
            ghost: config.ghost,
            grid_style: config.grid_style,
            ref_hz: config.ref_hz,
            effects: config.effects,
            shake_pct: config.shake_pct,
            music_volume: config.music_volume,
            game_music_volume: config.game_music_volume,
            countdown: config.countdown,
            key_move_left: keycode_to_storage(move_left),
            key_move_right: keycode_to_storage(move_right),
            key_soft_drop: keycode_to_storage(soft_drop),
            key_rotate_left: keycode_to_storage(rotate_left),
            key_rotate_right: keycode_to_storage(rotate_right),
            key_rotate_180: keycode_to_storage(rotate_180),
            key_hold: keycode_to_storage(hold),
            key_hard_drop: keycode_to_storage(hard_drop),
            key_quit: keycode_to_storage(quit),
            key_restart: keycode_to_storage(restart),
        };

        self.inner.save_config(&stored)
    }

    pub fn insert_high_score(&self, entry: &HighScore) -> io::Result<()> {
        let record = HighScoreEntry {
            name: entry.name.clone(),
            score: entry.score,
            lines: entry.lines,
            time_secs: entry.time_secs,
            mode: entry.mode.clone(),
        };
        self.inner.insert_high_score(&record)
    }

    pub fn fetch_high_scores(&self, limit: usize) -> io::Result<Vec<HighScore>> {
        let rows = self.inner.fetch_high_scores(limit)?;
        Ok(rows
            .into_iter()
            .map(|row| HighScore {
                name: row.name,
                score: row.score,
                lines: row.lines,
                time_secs: row.time_secs,
                mode: row.mode,
            })
            .collect())
    }
}

impl ConfigPort<AppConfig> for Storage {
    type Error = io::Error;

    fn load_config(&self) -> Result<Option<AppConfig>, Self::Error> {
        Storage::load_config(self)
    }

    fn save_config(&self, config: &AppConfig) -> Result<(), Self::Error> {
        Storage::save_config(self, config)
    }
}

impl HighScorePort<HighScore> for Storage {
    type Error = io::Error;

    fn insert_high_score(&self, score: &HighScore) -> Result<(), Self::Error> {
        Storage::insert_high_score(self, score)
    }

    fn fetch_high_scores(&self, limit: usize) -> Result<Vec<HighScore>, Self::Error> {
        Storage::fetch_high_scores(self, limit)
    }
}
