//! Computer players in a hosted room. Each one joins over the room's own
//! socket like any other player, so the rules, garbage and results are the
//! same for it; it just takes its moves from [`plan`] instead of a keyboard.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use crate::adapters::net::Endpoint;
use crate::app::config::AppConfig;
use crate::app::versus::{NetRoom, RoomEvent};
use crate::application::bot::plan;
use crate::domain::rules::RulesConfig;

/// How fast a bot plays. Its choice of placement is the same at every level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BotLevel {
    Easy,
    Normal,
    Hard,
    Expert,
}

impl BotLevel {
    pub const ALL: [Self; 4] = [Self::Easy, Self::Normal, Self::Hard, Self::Expert];

    pub fn label(self) -> &'static str {
        match self {
            Self::Easy => "Easy",
            Self::Normal => "Normal",
            Self::Hard => "Hard",
            Self::Expert => "Expert",
        }
    }

    /// Pieces placed per second.
    pub fn pieces_per_second(self) -> f64 {
        match self {
            Self::Easy => 0.5,
            Self::Normal => 1.0,
            Self::Hard => 1.8,
            Self::Expert => 3.0,
        }
    }

    /// The next level up or down, stopping at the ends.
    pub fn stepped(self, up: bool) -> Self {
        let at = Self::ALL
            .iter()
            .position(|level| *level == self)
            .unwrap_or(0);
        let to = if up {
            (at + 1).min(Self::ALL.len() - 1)
        } else {
            at.saturating_sub(1)
        };
        Self::ALL[to]
    }
}

/// A running bot. Dropping it takes the bot out of the room.
#[derive(Debug)]
pub struct Bot {
    stop: Arc<AtomicBool>,
}

impl Bot {
    /// Starts a bot that joins the room on `port` of this machine.
    pub fn spawn(port: u16, name: String, level: BotLevel, config: AppConfig) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&stop);
        thread::spawn(move || run(port, &name, level, config, &flag));
        Self { stop }
    }
}

impl Drop for Bot {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn run(port: u16, name: &str, level: BotLevel, config: AppConfig, stop: &AtomicBool) {
    let endpoint = Endpoint {
        tls: false,
        host: "127.0.0.1".to_string(),
        port,
        path: "/".to_string(),
    };
    let mut room = NetRoom::join(endpoint, String::new(), name);
    let rules = RulesConfig {
        gravity_ms: config.gravity_ms,
        soft_drop_factor: config.soft_drop_factor,
        lock_delay_ms: config.lock_delay_ms,
        lock_reset_limit: config.lock_reset_limit,
    };
    let pace = Duration::from_secs_f64(1.0 / level.pieces_per_second());
    let mut next_move = Instant::now();
    while !stop.load(Ordering::Relaxed) {
        let now = Instant::now();
        for event in room.poll(&config, now) {
            if matches!(event, RoomEvent::Closed(_) | RoomEvent::VersionMismatch(_)) {
                return;
            }
        }
        let mut commands = Vec::new();
        if let Some(game) = room.game.as_ref()
            && !game.finished()
        {
            if game.session.ready_go(now).is_some() {
                // The first piece lands one beat after GO.
                next_move = now + pace;
            } else if now >= next_move {
                commands = plan(&game.session.state, rules);
                next_move = now + pace;
            }
        }
        room.step_game(&config, &commands, now);
        thread::sleep(Duration::from_millis(4));
    }
}
