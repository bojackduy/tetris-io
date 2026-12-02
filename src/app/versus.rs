//! One player's view of a multiplayer room: membership, the running round and
//! the local game, kept in step with the room server.

use std::io;
use std::net::UdpSocket;
use std::time::{Duration, Instant};

use crate::adapters::fx::{FxLevel, GameFx};
use crate::adapters::input::{InputConfig, InputState};
use crate::adapters::net::wire::{
    CHAT_MAX_CHARS, COLS, PROTOCOL_VERSION, ROWS, clean_chat, clean_name,
};
use crate::adapters::net::{
    ClientMsg, Endpoint, Matrix, NetClient, NetEvent, ResultRow, RoomConf, RoomServer, ServerMsg,
};
use crate::app::bot::{Bot, BotLevel};
use crate::app::config::AppConfig;
use crate::application::gameplay::{advance_sim_state, frame_dt_ms};
use crate::application::model::VersionGap;
use crate::application::session::NetSessionState;
use crate::domain::board::VISIBLE_START_Y;
use crate::domain::command::Command;
use crate::domain::events::Event as GameEvent;
use crate::domain::piece::PieceType;
use crate::domain::rng::random_seed;
use crate::domain::rules::RulesConfig;
use crate::domain::state::GameState;

/// Jstris `Game.update`: the attack target moves on every 64 animation frames.
const TARGET_PERIOD_FRAMES: u64 = 64;
/// Jstris `snapRate`: a board snapshot at least this often…
const SNAPSHOT_MAX_INTERVAL: Duration = Duration::from_millis(1000);
/// …and on a new piece once a quarter of it has passed.
const SNAPSHOT_MIN_INTERVAL: Duration = Duration::from_millis(250);
/// Largest attack accepted from the wire; the Jstris attack frame holds one byte.
const MAX_ATTACK_LINES: u32 = 255;
/// An opponent going out this soon after our attack counts as our knock-out.
const KO_CREDIT: Duration = Duration::from_secs(4);
const SOLID_CELL: u8 = 9;
const GARBAGE_CELL: u8 = 8;

#[derive(Debug, Clone)]
pub struct Member {
    pub cid: u32,
    pub name: String,
    pub rc: u8,
    pub wins: u32,
    /// In the running round and not topped out.
    pub playing: bool,
    /// Place in the running or last round; 0 = none.
    pub place: u32,
    pub matrix: Option<Matrix>,
    pub red_bar: u8,
    /// When this player went out of the running round.
    pub out_at: Option<Instant>,
    /// Watches rounds instead of playing them.
    pub spectator: bool,
}

/// One line of the room's chat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatLine {
    /// Who said it; `None` for the room's own lines (someone joined or left).
    pub who: Option<String>,
    pub text: String,
    pub at: Instant,
}

/// How long a new chat line stays on screen during a round.
pub const CHAT_FRESH: Duration = Duration::from_secs(6);
/// Chat lines kept; older ones are dropped.
const CHAT_KEPT: usize = 100;

pub struct NetGame {
    pub session: NetSessionState,
    pub input: InputState,
    pub fx: GameFx,
    /// The opponent the last attack went to, and when.
    pub last_hit: Option<(u32, Instant)>,
    pub gid: u32,
    /// Cid the next attack goes to; 0 when nobody else is alive.
    pub target: u32,
    next_target_at: Instant,
    last_snapshot: Option<Instant>,
    snapshot_pieces: u32,
}

impl NetGame {
    /// The local game has ended (topped out, or the round was decided).
    pub fn finished(&self) -> bool {
        self.session.end_ms.is_some()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RoomEvent {
    RoundStarted,
    RoundEnded,
    Closed(String),
    /// The room runs another version; the connection should be dropped.
    VersionMismatch(VersionGap),
    Changed,
}

pub struct NetRoom {
    client: NetClient,
    server: Option<RoomServer>,
    /// Address typed on the Join screen, or what to share when hosting.
    pub address: String,
    pub connected: bool,
    pub my_cid: u32,
    pub host: u32,
    pub conf: RoomConf,
    /// Everyone in the room, in slot order.
    pub members: Vec<Member>,
    pub round_running: bool,
    pub results: Vec<ResultRow>,
    pub notice: Option<String>,
    pub game: Option<NetGame>,
    /// What was said in the room, oldest first.
    pub chat: Vec<ChatLine>,
    /// The message being typed, while the chat field is open.
    pub chat_input: Option<String>,
    /// Computer players this host added; they leave when dropped.
    bots: Vec<Bot>,
    bots_added: u32,
    /// The level the next bot gets.
    pub bot_level: BotLevel,
    name: String,
}

/// The address other machines on the LAN can reach this one at. Opens no
/// connection: a UDP socket only picks the outgoing interface.
fn lan_ip() -> Option<String> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("192.0.2.1:9").ok()?;
    Some(socket.local_addr().ok()?.ip().to_string())
}

fn cell_id(kind: PieceType) -> u8 {
    match kind {
        PieceType::Z => 1,
        PieceType::L => 2,
        PieceType::O => 3,
        PieceType::S => 4,
        PieceType::I => 5,
        PieceType::J => 6,
        PieceType::T => 7,
    }
}

/// Jstris `Game.sendSnapshot`: the visible field with the active piece drawn in.
pub fn snapshot_matrix(state: &GameState) -> Matrix {
    let mut matrix = [[0u8; COLS]; ROWS];
    for (row, cells) in matrix.iter_mut().enumerate() {
        let y = row + VISIBLE_START_Y;
        for (x, cell) in cells.iter_mut().enumerate() {
            *cell = match state.board.get(x as i32, y as i32) {
                None => 0,
                Some(_) if state.board.is_solid_row(y) => SOLID_CELL,
                Some(_) if state.board.is_garbage_cell(x as i32, y as i32) => GARBAGE_CELL,
                Some(kind) => cell_id(kind),
            };
        }
    }
    if !state.game_over {
        for (x, y) in state.active.blocks() {
            let row = y - VISIBLE_START_Y as i32;
            if (0..ROWS as i32).contains(&row) && (0..COLS as i32).contains(&x) {
                matrix[row as usize][x as usize] = cell_id(state.active.kind);
            }
        }
    }
    matrix
}

impl NetRoom {
    /// Opens a room on a local port and joins it as the first player (the host).
    pub fn host(name: &str) -> io::Result<Self> {
        let server = RoomServer::start(RoomConf::default(), random_seed())?;
        let port = server.port;
        let endpoint = Endpoint {
            tls: false,
            host: "127.0.0.1".to_string(),
            port,
            path: server.host_path(),
        };
        let address = match lan_ip() {
            Some(ip) => format!("{ip}:{port}"),
            None => format!("<this machine's IP>:{port}"),
        };
        let mut room = Self::join(endpoint, address, name);
        room.server = Some(server);
        Ok(room)
    }

    pub fn join(endpoint: Endpoint, address: String, name: &str) -> Self {
        Self {
            client: NetClient::connect(endpoint),
            server: None,
            address,
            connected: false,
            my_cid: 0,
            host: 0,
            conf: RoomConf::default(),
            members: Vec::new(),
            round_running: false,
            results: Vec::new(),
            notice: None,
            game: None,
            chat: Vec::new(),
            chat_input: None,
            bots: Vec::new(),
            bots_added: 0,
            bot_level: BotLevel::Normal,
            name: name.to_string(),
        }
    }

    /// Port the room listens on when this player hosts it.
    /// Adds a computer player at the current level. Only the host's room can,
    /// and only while there is a free place.
    pub fn add_bot(&mut self, config: &AppConfig) -> bool {
        let Some(port) = self.hosted_port() else {
            return false;
        };
        if self.members.len() + 1 > self.conf.max_players || self.round_running {
            return false;
        }
        self.bots_added += 1;
        let name = format!("{} bot {}", self.bot_level.label(), self.bots_added);
        self.bots
            .push(Bot::spawn(port, name, self.bot_level, *config));
        true
    }

    /// Takes the bot added last out of the room.
    pub fn remove_bot(&mut self) -> bool {
        self.bots.pop().is_some()
    }

    pub fn bot_count(&self) -> usize {
        self.bots.len()
    }

    pub fn hosted_port(&self) -> Option<u16> {
        self.server.as_ref().map(|server| server.port)
    }

    pub fn is_host(&self) -> bool {
        self.my_cid != 0 && self.my_cid == self.host
    }

    pub fn me(&self) -> Option<&Member> {
        self.members.iter().find(|m| m.cid == self.my_cid)
    }

    /// The other contestants of the running or last round. Members who watch,
    /// or who joined after it began, have no board to show.
    pub fn opponents(&self) -> impl Iterator<Item = &Member> {
        self.members
            .iter()
            .filter(|m| m.cid != self.my_cid && (m.playing || m.place > 0))
    }

    /// Whether this player watches rounds instead of playing them.
    pub fn spectating(&self) -> bool {
        self.me().is_some_and(|me| me.spectator)
    }

    /// Asks the room to switch this player between watching and playing. It
    /// applies from the next round.
    pub fn toggle_spectating(&self) {
        self.client.send(&ClientMsg::Spectate {
            on: !self.spectating(),
        });
    }

    /// A round is running and this player is not in it: a spectator, or
    /// someone who joined after it began.
    pub fn watching(&self) -> bool {
        self.round_running && self.game.is_none()
    }

    /// Opens the chat field.
    pub fn open_chat(&mut self) {
        self.chat_input.get_or_insert_with(String::new);
    }

    /// A key typed into the open chat field.
    pub fn chat_type(&mut self, c: char) {
        if let Some(text) = self.chat_input.as_mut()
            && !c.is_control()
            && text.chars().count() < CHAT_MAX_CHARS
        {
            text.push(c);
        }
    }

    pub fn chat_backspace(&mut self) {
        if let Some(text) = self.chat_input.as_mut() {
            text.pop();
        }
    }

    /// Sends what was typed and closes the field. The line shows up when the
    /// room sends it back, like everyone else's.
    pub fn chat_send(&mut self) {
        if let Some(text) = self.chat_input.take() {
            let text = clean_chat(&text);
            if !text.is_empty() {
                self.client.send(&ClientMsg::Chat { text });
            }
        }
    }

    /// The newest chat line, while it is still fresh enough to show in a round.
    pub fn fresh_chat(&self, now: Instant) -> Option<&ChatLine> {
        // Only what people say: comings and goings stay in the lobby's log.
        self.chat
            .iter()
            .rev()
            .find(|line| line.who.is_some())
            .filter(|line| now.duration_since(line.at) < CHAT_FRESH)
    }

    fn push_chat(&mut self, line: ChatLine) {
        if line.text.is_empty() {
            return;
        }
        self.chat.push(line);
        if self.chat.len() > CHAT_KEPT {
            self.chat.remove(0);
        }
    }

    fn say_as_room(&mut self, text: String, at: Instant) {
        // Not while the list of players first arrives: only real comings and goings.
        if self.connected && self.my_cid != 0 {
            self.push_chat(ChatLine {
                who: None,
                text,
                at,
            });
        }
    }

    pub fn request_start(&self) {
        self.client.send(&ClientMsg::Start);
    }

    pub fn rename(&mut self, name: &str) {
        self.name = name.to_string();
        self.client.send(&ClientMsg::Name {
            name: self.name.clone(),
            version: PROTOCOL_VERSION,
        });
    }

    fn member_mut(&mut self, cid: u32) -> Option<&mut Member> {
        self.members.iter_mut().find(|m| m.cid == cid)
    }

    /// Applies everything the room sent since the last call.
    pub fn poll(&mut self, config: &AppConfig, now: Instant) -> Vec<RoomEvent> {
        let mut events = Vec::new();
        while let Some(event) = self.client.try_recv() {
            match event {
                NetEvent::Connected => {
                    self.connected = true;
                    self.client.send(&ClientMsg::Name {
                        name: self.name.clone(),
                        version: PROTOCOL_VERSION,
                    });
                    events.push(RoomEvent::Changed);
                }
                NetEvent::Closed(reason) => {
                    events.push(RoomEvent::Closed(reason));
                    return events;
                }
                NetEvent::Msg(msg) => self.apply(msg, config, now, &mut events),
            }
        }
        events
    }

    fn apply(
        &mut self,
        msg: ServerMsg,
        config: &AppConfig,
        now: Instant,
        events: &mut Vec<RoomEvent>,
    ) {
        let mut event = Some(RoomEvent::Changed);
        match msg {
            ServerMsg::Welcome { cid, version, app } => {
                self.my_cid = cid;
                if version != PROTOCOL_VERSION {
                    events.push(RoomEvent::VersionMismatch(VersionGap {
                        host_newer: version > PROTOCOL_VERSION,
                        host_app: app,
                    }));
                    return;
                }
            }
            ServerMsg::RoomJoined { host, conf, .. } => {
                self.host = host;
                self.conf = conf;
            }
            ServerMsg::RoomState {
                players,
                host,
                playing,
                ..
            } => {
                self.host = host;
                self.round_running = playing;
                self.members = players
                    .into_iter()
                    .map(|p| {
                        let old = self.members.iter().find(|m| m.cid == p.cid);
                        Member {
                            cid: p.cid,
                            name: clean_name(&p.name),
                            rc: p.rc,
                            wins: p.wins,
                            playing: p.playing,
                            place: p.place,
                            matrix: old.and_then(|m| m.matrix),
                            red_bar: old.map_or(0, |m| m.red_bar),
                            out_at: old.and_then(|m| m.out_at),
                            spectator: p.spectator,
                        }
                    })
                    .collect();
            }
            ServerMsg::PlayerJoined(p) => {
                self.members.retain(|m| m.cid != p.cid);
                self.members.push(Member {
                    cid: p.cid,
                    name: clean_name(&p.name),
                    rc: p.rc,
                    wins: p.wins,
                    playing: p.playing,
                    place: p.place,
                    matrix: None,
                    red_bar: 0,
                    out_at: None,
                    spectator: p.spectator,
                });
                self.members.sort_by_key(|m| m.rc);
            }
            ServerMsg::PlayerLeft { cid } => {
                if let Some(name) = self
                    .members
                    .iter()
                    .find(|m| m.cid == cid)
                    .map(|m| m.name.clone())
                {
                    self.say_as_room(format!("{name} left"), now);
                }
                self.members.retain(|m| m.cid != cid);
            }
            ServerMsg::Chat { cid, text } => {
                let who = self
                    .members
                    .iter()
                    .find(|m| m.cid == cid)
                    .map_or_else(|| "?".to_string(), |m| m.name.clone());
                self.push_chat(ChatLine {
                    who: Some(who),
                    text: clean_chat(&text),
                    at: now,
                });
            }
            ServerMsg::NameChanged { cid, name } => {
                let name = clean_name(&name);
                // A newcomer carries a placeholder until their name arrives:
                // that is the moment to say who joined.
                let old = self
                    .members
                    .iter()
                    .find(|m| m.cid == cid)
                    .map(|m| m.name.clone());
                if cid != self.my_cid
                    && let Some(old) = old
                {
                    if old == format!("Player{cid}") {
                        self.say_as_room(format!("{name} joined"), now);
                    } else if old != name {
                        self.say_as_room(format!("{old} is now {name}"), now);
                    }
                }
                if let Some(member) = self.member_mut(cid) {
                    member.name = name;
                }
            }
            ServerMsg::RoundStart { seed, gid } => {
                for member in &mut self.members {
                    member.playing = !member.spectator;
                    member.place = 0;
                    member.matrix = None;
                    member.red_bar = 0;
                    member.out_at = None;
                }
                self.round_running = true;
                self.notice = None;
                if self.spectating() {
                    // Watching: no board of our own this round.
                    self.game = None;
                } else {
                    let mut session = NetSessionState::new(seed);
                    session.arm_countdown(now);
                    session.state.garbage_delay_ms = self.conf.g_delay_ms;
                    self.game = Some(NetGame {
                        session,
                        input: InputState::new(
                            InputConfig {
                                das_ms: config.das_ms,
                                arr_ms: config.arr_ms,
                                dcd_ms: config.dcd_ms,
                                frame_hz: config.ref_hz,
                            },
                            config.key_bindings,
                        ),
                        fx: GameFx::new(
                            FxLevel::from_setting(config.effects),
                            config.shake_pct,
                            now,
                        ),
                        last_hit: None,
                        gid,
                        target: 0,
                        next_target_at: now,
                        last_snapshot: None,
                        snapshot_pieces: 0,
                    });
                }
                event = Some(RoomEvent::RoundStarted);
            }
            ServerMsg::PlayerOut { cid, place } => {
                if let Some(member) = self.member_mut(cid) {
                    member.playing = false;
                    member.place = place;
                    member.out_at = Some(now);
                }
                if let Some(game) = self.game.as_mut() {
                    if cid == self.my_cid {
                        game.session.finish(now);
                        game.fx.finish(false, now);
                    } else if game
                        .last_hit
                        .is_some_and(|(hit, at)| hit == cid && now.duration_since(at) < KO_CREDIT)
                    {
                        game.fx.toast("K.O.!", (255, 90, 110), now);
                    }
                }
            }
            ServerMsg::RoundEnd { gid, results } => {
                self.round_running = false;
                for row in &results {
                    if let Some(member) = self.member_mut(row.cid) {
                        member.playing = false;
                        member.place = row.place;
                        member.wins = row.wins;
                    }
                }
                self.results = results;
                // Still standing: this player won. Jstris sends its stats now.
                if let Some(game) = self.game.as_mut()
                    && game.gid == gid
                    && !game.finished()
                {
                    game.session.finish(now);
                    game.fx.finish(true, now);
                    game.input.clear_motion();
                    self.client.send(&ClientMsg::Stats {
                        gid,
                        pieces: game.session.state.pieces_placed,
                    });
                }
                event = Some(RoomEvent::RoundEnded);
            }
            ServerMsg::Results { results, .. } => self.results = results,
            ServerMsg::Attack { lines, .. } => {
                if let Some(game) = self.game.as_mut()
                    && !game.finished()
                {
                    game.session
                        .state
                        .receive_garbage(lines.min(MAX_ATTACK_LINES));
                }
            }
            ServerMsg::SolidStart => {
                if let Some(game) = self.game.as_mut()
                    && !game.finished()
                {
                    game.session.state.start_solid_garbage();
                }
                event = None;
            }
            ServerMsg::Notice { text } => self.notice = Some(text),
            ServerMsg::Snapshot {
                rc,
                red_bar,
                matrix,
            } => {
                if let Some(member) = self.members.iter_mut().find(|m| m.rc == rc) {
                    member.matrix = Some(matrix);
                    member.red_bar = red_bar;
                }
            }
        }
        events.extend(event);
    }

    /// Jstris `Live.changeTarget`: the next living opponent after the current one.
    fn next_target(&self, current: u32) -> u32 {
        let alive: Vec<u32> = self
            .opponents()
            .filter(|m| m.playing)
            .map(|m| m.cid)
            .collect();
        match alive.iter().position(|cid| *cid == current) {
            Some(at) => alive[(at + 1) % alive.len()],
            None => alive.first().copied().unwrap_or(0),
        }
    }

    /// Runs the local game for one loop iteration and talks to the room about it.
    pub fn step_game(
        &mut self,
        config: &AppConfig,
        commands: &[Command],
        now: Instant,
    ) -> Vec<GameEvent> {
        let Some(game) = self.game.as_ref() else {
            return Vec::new();
        };
        if game.finished() || game.session.ready_go(now).is_some() {
            return Vec::new();
        }
        let mut target = game.target;
        let mut next_target_at = game.next_target_at;
        let target_alive = self.opponents().any(|m| m.playing && m.cid == target);
        if now >= next_target_at || !target_alive {
            target = self.next_target(target);
            let hz = u64::from(if config.ref_hz == 0 {
                60
            } else {
                config.ref_hz
            });
            next_target_at = now + Duration::from_micros(TARGET_PERIOD_FRAMES * 1_000_000 / hz);
        }
        let Some(game) = self.game.as_mut() else {
            return Vec::new();
        };
        game.target = target;
        game.next_target_at = next_target_at;

        let dt_ms = frame_dt_ms(&mut game.session.last_frame, now, 50);
        let rules = RulesConfig {
            gravity_ms: config.gravity_ms,
            soft_drop_factor: config.soft_drop_factor,
            lock_delay_ms: config.lock_delay_ms,
            lock_reset_limit: config.lock_reset_limit,
        };
        let soft_drop = game.input.soft_drop_active();
        let events = advance_sim_state(&mut game.session.state, rules, dt_ms, commands, soft_drop);
        let state = &game.session.state;
        let mut game_over = false;
        for event in &events {
            match event {
                GameEvent::OutgoingGarbage(lines) if game.target != 0 => {
                    game.last_hit = Some((game.target, now));
                    self.client.send(&ClientMsg::Attack {
                        lines: (*lines).min(255) as u8,
                        kind: 0,
                        combo_attack: 0,
                        combo: state.combo.min(255) as u8,
                        gid: game.gid,
                        target: game.target,
                    });
                }
                GameEvent::GameOver => game_over = true,
                _ => {}
            }
        }
        let since = game.last_snapshot.map(|at| now.duration_since(at));
        let new_piece = state.pieces_placed != game.snapshot_pieces;
        let due = match since {
            None => true,
            Some(since) => {
                since >= SNAPSHOT_MAX_INTERVAL || (new_piece && since >= SNAPSHOT_MIN_INTERVAL)
            }
        };
        if due || game_over {
            game.last_snapshot = Some(now);
            game.snapshot_pieces = state.pieces_placed;
            self.client.send(&ClientMsg::Snapshot {
                red_bar: state.pending_garbage().min(20) as u8,
                matrix: snapshot_matrix(state),
            });
        }
        if game_over {
            self.client.send(&ClientMsg::GameOver {
                gid: game.gid,
                pieces: state.pieces_placed,
            });
            game.fx.finish(false, now);
            game.session.finish(now);
            game.input.clear_motion();
        }
        events
    }
}
