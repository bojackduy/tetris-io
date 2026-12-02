//! Room state machine: who is in the room, round lifecycle, garbage routing and
//! placing. Pure logic — the WebSocket server only feeds it and delivers its output.

use std::collections::BTreeMap;

use crate::domain::timing::READY_GO_MS;

use super::wire::{
    APP_VERSION, ClientMsg, PROTOCOL_VERSION, PlayerInfo, ResultRow, RoomConf, ServerMsg,
    clean_chat, clean_name,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum To {
    One(u32),
    All,
    AllExcept(u32),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Out {
    pub to: To,
    pub msg: ServerMsg,
}

fn one(cid: u32, msg: ServerMsg) -> Out {
    Out {
        to: To::One(cid),
        msg,
    }
}

fn all(msg: ServerMsg) -> Out {
    Out { to: To::All, msg }
}

#[derive(Debug)]
struct Member {
    name: String,
    rc: u8,
    wins: u32,
    /// Watches rounds instead of playing them.
    spectator: bool,
}

#[derive(Debug, Default, Clone, Copy)]
struct Tally {
    sent: u32,
    received: u32,
    pieces: u32,
}

#[derive(Debug)]
struct Round {
    started_ms: u64,
    /// Still playing, in slot order.
    alive: Vec<u32>,
    tallies: BTreeMap<u32, Tally>,
    /// Players who are out: (cid, name, place, seconds; negative = forfeit).
    finished: Vec<(u32, String, u32, f64)>,
    solid_sent: bool,
}

#[derive(Debug)]
pub struct Room {
    conf: RoomConf,
    members: BTreeMap<u32, Member>,
    host: u32,
    next_cid: u32,
    gid: u32,
    round: Option<Round>,
    last_results: Vec<ResultRow>,
    seed_state: u64,
    /// Only the owner (the process running the room) may host; nobody else is
    /// promoted, however early they connect.
    reserved_host: bool,
}

impl Room {
    pub fn new(conf: RoomConf, seed: u64) -> Self {
        Self {
            conf,
            members: BTreeMap::new(),
            host: 0,
            next_cid: 1,
            gid: 0,
            round: None,
            last_results: Vec::new(),
            seed_state: seed,
            reserved_host: false,
        }
    }

    /// A room whose host is whoever joins through [`Room::join_as_owner`].
    pub fn with_reserved_host(conf: RoomConf, seed: u64) -> Self {
        Self {
            reserved_host: true,
            ..Self::new(conf, seed)
        }
    }

    pub fn player_count(&self) -> usize {
        self.members.len()
    }

    fn info(&self, cid: u32) -> Option<PlayerInfo> {
        let member = self.members.get(&cid)?;
        let round = self.round.as_ref();
        Some(PlayerInfo {
            cid,
            name: member.name.clone(),
            rc: member.rc,
            wins: member.wins,
            spectator: member.spectator,
            playing: round.is_some_and(|r| r.alive.contains(&cid)),
            place: round
                .and_then(|r| r.finished.iter().find(|f| f.0 == cid))
                .map_or(0, |f| f.2),
        })
    }

    fn room_state(&self) -> ServerMsg {
        let mut players: Vec<PlayerInfo> = self
            .members
            .keys()
            .filter_map(|cid| self.info(*cid))
            .collect();
        players.sort_by_key(|p| p.rc);
        ServerMsg::RoomState {
            players,
            host: self.host,
            playing: self.round.is_some(),
            gid: self.gid,
        }
    }

    /// A connection finished its handshake. `Err` carries the refusal text.
    pub fn join(&mut self) -> Result<(u32, Vec<Out>), String> {
        self.admit(false)
    }

    /// The player running the room joined; they host it from now on.
    pub fn join_as_owner(&mut self) -> Result<(u32, Vec<Out>), String> {
        self.admit(true)
    }

    fn admit(&mut self, owner: bool) -> Result<(u32, Vec<Out>), String> {
        if self.members.len() >= self.conf.max_players {
            return Err("Room is full".to_string());
        }
        let cid = self.next_cid;
        self.next_cid += 1;
        let rc = (0..=u8::MAX)
            .find(|rc| self.members.values().all(|m| m.rc != *rc))
            .unwrap_or(u8::MAX);
        self.members.insert(
            cid,
            Member {
                name: format!("Player{cid}"),
                rc,
                wins: 0,
                spectator: false,
            },
        );
        if owner || (self.host == 0 && !self.reserved_host) {
            self.host = cid;
        }
        let mut out = vec![
            one(
                cid,
                ServerMsg::Welcome {
                    cid,
                    version: PROTOCOL_VERSION,
                    app: Some(APP_VERSION.to_string()),
                },
            ),
            one(
                cid,
                ServerMsg::RoomJoined {
                    rc,
                    host: self.host,
                    conf: self.conf,
                },
            ),
            one(cid, self.room_state()),
        ];
        if let Some(info) = self.info(cid) {
            out.push(Out {
                to: To::AllExcept(cid),
                msg: ServerMsg::PlayerJoined(info),
            });
        }
        if owner {
            // Players who got in first learn who the host is.
            out.push(Out {
                to: To::AllExcept(cid),
                msg: self.room_state(),
            });
        }
        Ok((cid, out))
    }

    pub fn has_member(&self, cid: u32) -> bool {
        self.members.contains_key(&cid)
    }

    pub fn leave(&mut self, cid: u32, now_ms: u64) -> Vec<Out> {
        if !self.members.contains_key(&cid) {
            return Vec::new();
        }
        let mut out = self.knock_out(cid, now_ms, true);
        self.members.remove(&cid);
        out.push(all(ServerMsg::PlayerLeft { cid }));
        if self.host == cid && self.reserved_host {
            // The owner's process is going away and takes the room with it.
            self.host = 0;
        } else if self.host == cid {
            self.host = self
                .members
                .iter()
                .min_by_key(|(_, m)| m.rc)
                .map_or(0, |(cid, _)| *cid);
            if self.host != 0 {
                out.push(all(self.room_state()));
            }
        }
        out
    }

    pub fn handle(&mut self, cid: u32, msg: ClientMsg, now_ms: u64) -> Vec<Out> {
        if !self.members.contains_key(&cid) {
            return Vec::new();
        }
        match msg {
            ClientMsg::Name { version, .. } if version != PROTOCOL_VERSION => {
                // Another version deals other pieces from the same seed, so the
                // player leaves the room and is told why. The text shows in the
                // lobby of the old versions too.
                let mut out = self.leave(cid, now_ms);
                let text = if version < PROTOCOL_VERSION {
                    format!(
                        "This room runs tetris-io {APP_VERSION}. Update: npm i -g @bojackduy/tetris-io"
                    )
                } else {
                    format!(
                        "This room runs an older tetris-io ({APP_VERSION}). Ask the host to update."
                    )
                };
                out.push(one(cid, ServerMsg::Notice { text }));
                out
            }
            ClientMsg::Name { name, .. } => {
                let name = clean_name(&name);
                if name.is_empty() {
                    return Vec::new();
                }
                if let Some(member) = self.members.get_mut(&cid) {
                    member.name.clone_from(&name);
                }
                vec![all(ServerMsg::NameChanged { cid, name })]
            }
            ClientMsg::Start => self.start(cid, now_ms),
            ClientMsg::Chat { text } => {
                let text = clean_chat(&text);
                if text.is_empty() {
                    return Vec::new();
                }
                vec![all(ServerMsg::Chat { cid, text })]
            }
            // Takes effect from the next round: a round in progress keeps its players.
            ClientMsg::Spectate { on } => {
                if let Some(member) = self.members.get_mut(&cid) {
                    member.spectator = on;
                }
                vec![all(self.room_state())]
            }
            ClientMsg::GameOver { gid, pieces } => {
                if gid != self.gid {
                    return Vec::new();
                }
                if let Some(tally) = self.round.as_mut().and_then(|r| r.tallies.get_mut(&cid)) {
                    tally.pieces = pieces;
                }
                self.knock_out(cid, now_ms, false)
            }
            ClientMsg::Stats { gid, pieces } => {
                if gid != self.gid || self.round.is_some() {
                    return Vec::new();
                }
                let Some(row) = self.last_results.iter_mut().find(|r| r.cid == cid) else {
                    return Vec::new();
                };
                row.pieces = pieces;
                vec![all(ServerMsg::Results {
                    gid,
                    results: self.last_results.clone(),
                })]
            }
            ClientMsg::Attack {
                lines,
                combo_attack,
                gid,
                target,
                ..
            } => self.route_attack(cid, u32::from(lines) + u32::from(combo_attack), gid, target),
            ClientMsg::Snapshot { red_bar, matrix } => {
                let rc = self.members[&cid].rc;
                vec![Out {
                    to: To::AllExcept(cid),
                    msg: ServerMsg::Snapshot {
                        rc,
                        red_bar,
                        matrix,
                    },
                }]
            }
        }
    }

    /// Timers; call a few times per second.
    pub fn tick(&mut self, now_ms: u64) -> Vec<Out> {
        let sg_ms = self.conf.sg_secs.saturating_mul(1000);
        match self.round.as_mut() {
            Some(round)
                if !round.solid_sent && now_ms.saturating_sub(round.started_ms) >= sg_ms =>
            {
                round.solid_sent = true;
                vec![all(ServerMsg::SolidStart)]
            }
            _ => Vec::new(),
        }
    }

    fn start(&mut self, cid: u32, now_ms: u64) -> Vec<Out> {
        let refuse = |text: &str| {
            vec![one(
                cid,
                ServerMsg::Notice {
                    text: text.to_string(),
                },
            )]
        };
        if cid != self.host {
            return refuse("Only the host can start");
        }
        if self.round.is_some() {
            return refuse("Round already running");
        }
        // Members who watch do not play, and do not count.
        let mut alive: Vec<(u8, u32)> = self
            .members
            .iter()
            .filter(|(_, m)| !m.spectator)
            .map(|(cid, m)| (m.rc, *cid))
            .collect();
        if alive.len() < 2 {
            return refuse("Need at least 2 players");
        }
        alive.sort_unstable();
        let alive: Vec<u32> = alive.into_iter().map(|(_, cid)| cid).collect();
        self.gid += 1;
        self.round = Some(Round {
            // Every client shows READY / GO first; the clock starts after it.
            started_ms: now_ms + READY_GO_MS,
            tallies: alive.iter().map(|cid| (*cid, Tally::default())).collect(),
            alive,
            finished: Vec::new(),
            solid_sent: false,
        });
        // splitmix64: a fresh, well-mixed piece seed for every round.
        self.seed_state = self.seed_state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut seed = self.seed_state;
        seed = (seed ^ (seed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        seed = (seed ^ (seed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        seed ^= seed >> 31;
        // The state after the start says who plays and who watches.
        vec![
            all(ServerMsg::RoundStart {
                seed,
                gid: self.gid,
            }),
            all(self.room_state()),
        ]
    }

    /// Jstris "targets" mode: the attack goes to the sender's chosen target, or to
    /// the next living player when that target is gone.
    fn route_attack(&mut self, from: u32, lines: u32, gid: u32, target: u32) -> Vec<Out> {
        let Some(round) = self.round.as_mut() else {
            return Vec::new();
        };
        if lines == 0 || gid != (self.gid & 0xFFFF) {
            return Vec::new();
        }
        let Some(position) = round.alive.iter().position(|cid| *cid == from) else {
            return Vec::new();
        };
        let target = if target != from && round.alive.contains(&target) {
            target
        } else {
            round.alive[(position + 1) % round.alive.len()]
        };
        if target == from {
            return Vec::new();
        }
        if let Some(tally) = round.tallies.get_mut(&from) {
            tally.sent += lines;
        }
        if let Some(tally) = round.tallies.get_mut(&target) {
            tally.received += lines;
        }
        vec![one(target, ServerMsg::Attack { lines, from })]
    }

    /// A player topped out or left. Places count up from the bottom, as in Jstris
    /// (`players - notPlaying + 1`); the last one standing wins the round.
    fn knock_out(&mut self, cid: u32, now_ms: u64, forfeit: bool) -> Vec<Out> {
        let Some(round) = self.round.as_mut() else {
            return Vec::new();
        };
        let Some(position) = round.alive.iter().position(|c| *c == cid) else {
            return Vec::new();
        };
        let place = round.alive.len() as u32;
        round.alive.remove(position);
        let secs = now_ms.saturating_sub(round.started_ms) as f64 / 1000.0;
        let name = self
            .members
            .get(&cid)
            .map_or_else(String::new, |m| m.name.clone());
        round
            .finished
            .push((cid, name, place, if forfeit { -1.0 } else { secs }));
        let mut out = vec![all(ServerMsg::PlayerOut { cid, place })];
        if round.alive.len() > 1 {
            return out;
        }
        let Some(round) = self.round.take() else {
            return out;
        };
        let mut rows: Vec<(u32, String, u32, f64)> = round.finished;
        if let Some(winner) = round.alive.first().copied()
            && let Some(member) = self.members.get_mut(&winner)
        {
            member.wins += 1;
            rows.push((winner, member.name.clone(), 1, secs));
        }
        rows.sort_by_key(|row| row.2);
        self.last_results = rows
            .into_iter()
            .map(|(cid, name, place, time_secs)| {
                let tally = round.tallies.get(&cid).copied().unwrap_or_default();
                ResultRow {
                    cid,
                    name,
                    place,
                    wins: self.members.get(&cid).map_or(0, |m| m.wins),
                    time_secs,
                    sent: tally.sent,
                    received: tally.received,
                    pieces: tally.pieces,
                }
            })
            .collect();
        out.push(all(ServerMsg::RoundEnd {
            gid: self.gid,
            results: self.last_results.clone(),
        }));
        out
    }
}
