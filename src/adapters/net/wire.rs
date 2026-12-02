//! Wire format for multiplayer rooms, modelled on Jstris's live protocol
//! (`Live.prototype.handleResponse` / `onMessage` / `sendAttack` / `sendSnapshot`):
//! JSON text frames `{"t": <type>, ...}` plus binary frames for attacks and board
//! snapshots. Type ids and binary layouts are the ones Jstris uses.

use serde_json::{Map, Value, json};

/// 2: rounds begin with the 1.8 s READY / GO, which every client must share.
/// 3: rand 0.10 deals different pieces from the same round seed.
/// 4: chat, and members who watch instead of play.
pub const PROTOCOL_VERSION: u32 = 4;
/// Longest chat message, in characters.
pub const CHAT_MAX_CHARS: usize = 120;
/// This build's version, sent with the welcome so a refused player can be told
/// which version the room runs.
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const ROWS: usize = 20;
pub const COLS: usize = 10;
pub const NAME_MAX_CHARS: usize = 15;

/// Visible field, top row first. Cell ids are Jstris colours:
/// 0 empty, 1 Z, 2 L, 3 O, 4 S, 5 I, 6 J, 7 T, 8 garbage, 9 solid.
pub type Matrix = [[u8; COLS]; ROWS];

const T_WELCOME: u64 = 1;
const T_JOINED: u64 = 2;
const T_LEFT: u64 = 3;
const T_ROOM: u64 = 4;
const T_START: u64 = 5;
const T_CHAT: u64 = 6;
const T_OUT: u64 = 7;
const T_NAME: u64 = 8;
const T_END: u64 = 9;
const T_ROOM_JOINED: u64 = 12;
const T_ATTACK: u64 = 13;
const T_STATS: u64 = 14;
const T_RESULTS: u64 = 15;
const T_SOLID: u64 = 17;
/// Not a Jstris id: Jstris has no message for switching to watching.
const T_SPECTATE: u64 = 18;
const B_SNAPSHOT: u8 = 2;
const B_ATTACK: u8 = 13;
const SNAPSHOT_LEN: usize = 3 + ROWS * COLS / 2;
const ATTACK_LEN: usize = 11;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Frame {
    Text(String),
    Binary(Vec<u8>),
}

/// Room rules sent on join (Jstris `conf`). Defaults are Jstris's defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoomConf {
    /// Garbage distribution mode; 0 = "targets" (each attack goes to the sender's target).
    pub gdm: u8,
    /// Milliseconds an attack waits in the queue before it can enter the field.
    pub g_delay_ms: u64,
    /// Seconds into a round after which solid garbage starts rising.
    pub sg_secs: u64,
    pub max_players: usize,
}

impl Default for RoomConf {
    fn default() -> Self {
        Self {
            gdm: 0,
            g_delay_ms: 500,
            sg_secs: 120,
            max_players: 12,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerInfo {
    pub cid: u32,
    pub name: String,
    /// Slot index in the room; binary snapshots are tagged with it.
    pub rc: u8,
    pub wins: u32,
    /// Taking part in the running round and not topped out yet.
    pub playing: bool,
    /// Place in the running round once out; 0 otherwise.
    pub place: u32,
    /// Watches rounds instead of playing them.
    pub spectator: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResultRow {
    pub cid: u32,
    pub name: String,
    pub place: u32,
    pub wins: u32,
    /// Seconds survived; negative marks a forfeit (left mid-round), as in Jstris.
    pub time_secs: f64,
    pub sent: u32,
    pub received: u32,
    pub pieces: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ServerMsg {
    Welcome {
        cid: u32,
        version: u32,
        /// The host's tetris-io version; rooms before 0.3.4 do not send it.
        app: Option<String>,
    },
    RoomJoined {
        rc: u8,
        host: u32,
        conf: RoomConf,
    },
    RoomState {
        players: Vec<PlayerInfo>,
        host: u32,
        playing: bool,
        gid: u32,
    },
    PlayerJoined(PlayerInfo),
    PlayerLeft {
        cid: u32,
    },
    NameChanged {
        cid: u32,
        name: String,
    },
    RoundStart {
        seed: u64,
        gid: u32,
    },
    PlayerOut {
        cid: u32,
        place: u32,
    },
    RoundEnd {
        gid: u32,
        results: Vec<ResultRow>,
    },
    /// Results resent once late statistics (the winner's) have arrived.
    Results {
        gid: u32,
        results: Vec<ResultRow>,
    },
    Attack {
        lines: u32,
        from: u32,
    },
    SolidStart,
    /// Something a member said.
    Chat {
        cid: u32,
        text: String,
    },
    Notice {
        text: String,
    },
    Snapshot {
        rc: u8,
        red_bar: u8,
        matrix: Matrix,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClientMsg {
    /// Sets the display name; the first one also carries the protocol version.
    Name {
        name: String,
        version: u32,
    },
    /// Host asks for a new round.
    Start,
    /// Says something to the room.
    Chat {
        text: String,
    },
    /// Watch the next rounds (`on`) or play them again.
    Spectate {
        on: bool,
    },
    GameOver {
        gid: u32,
        pieces: u32,
    },
    Stats {
        gid: u32,
        pieces: u32,
    },
    Attack {
        lines: u8,
        /// Clear type in the low 7 bits, back-to-back in bit 7.
        kind: u8,
        combo_attack: u8,
        combo: u8,
        gid: u32,
        target: u32,
    },
    Snapshot {
        red_bar: u8,
        matrix: Matrix,
    },
}

/// A chat message as the room passes it on: one line, no control characters,
/// at most [`CHAT_MAX_CHARS`]. Empty when nothing is left to say.
pub fn clean_chat(raw: &str) -> String {
    raw.chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .chars()
        .take(CHAT_MAX_CHARS)
        .collect()
}

pub fn clean_name(raw: &str) -> String {
    raw.chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .chars()
        .take(NAME_MAX_CHARS)
        .collect()
}

fn text(value: Value) -> Frame {
    Frame::Text(value.to_string())
}

fn u(value: &Value, key: &str) -> Option<u64> {
    value.get(key)?.as_u64()
}

fn u32_of(value: &Value, key: &str) -> Option<u32> {
    u32::try_from(u(value, key)?).ok()
}

fn player_json(p: &PlayerInfo) -> Value {
    json!({"n": p.name, "rc": p.rc, "w": p.wins, "pl": p.playing, "p": p.place, "sp": p.spectator})
}

fn player_from(cid: u32, value: &Value) -> Option<PlayerInfo> {
    Some(PlayerInfo {
        cid,
        name: value.get("n")?.as_str()?.to_string(),
        rc: u8::try_from(u(value, "rc")?).ok()?,
        wins: u32_of(value, "w").unwrap_or(0),
        playing: value.get("pl").and_then(Value::as_bool).unwrap_or(false),
        place: u32_of(value, "p").unwrap_or(0),
        spectator: value.get("sp").and_then(Value::as_bool).unwrap_or(false),
    })
}

fn results_json(results: &[ResultRow]) -> Value {
    Value::Array(
        results
            .iter()
            .map(|r| {
                json!({"c": r.cid, "n": r.name, "pl": r.place, "w": r.wins, "t": r.time_secs,
                       "a": r.sent, "r": r.received, "p": r.pieces})
            })
            .collect(),
    )
}

fn results_from(value: &Value) -> Option<(u32, Vec<ResultRow>)> {
    let r = value.get("r")?;
    let rows = r
        .get("res")?
        .as_array()?
        .iter()
        .filter_map(|row| {
            Some(ResultRow {
                cid: u32_of(row, "c")?,
                name: row.get("n")?.as_str()?.to_string(),
                place: u32_of(row, "pl")?,
                wins: u32_of(row, "w").unwrap_or(0),
                time_secs: row.get("t")?.as_f64()?,
                sent: u32_of(row, "a").unwrap_or(0),
                received: u32_of(row, "r").unwrap_or(0),
                pieces: u32_of(row, "p").unwrap_or(0),
            })
        })
        .collect();
    Some((u32_of(r, "gid")?, rows))
}

fn pack_matrix(out: &mut Vec<u8>, matrix: &Matrix) {
    let mut cells = matrix.iter().flatten();
    while let (Some(low), Some(high)) = (cells.next(), cells.next()) {
        out.push((low & 15) | ((high & 15) << 4));
    }
}

fn unpack_matrix(bytes: &[u8]) -> Matrix {
    let mut matrix = [[0u8; COLS]; ROWS];
    for (i, cell) in matrix.iter_mut().flatten().enumerate() {
        let byte = bytes[i / 2];
        *cell = if i % 2 == 0 { byte & 15 } else { byte >> 4 };
    }
    matrix
}

fn snapshot_frame(rc: u8, red_bar: u8, matrix: &Matrix) -> Frame {
    let mut bytes = Vec::with_capacity(SNAPSHOT_LEN);
    bytes.extend([B_SNAPSHOT, rc, red_bar]);
    pack_matrix(&mut bytes, matrix);
    Frame::Binary(bytes)
}

impl ServerMsg {
    pub fn encode(&self) -> Frame {
        match self {
            Self::Welcome { cid, version, app } => {
                text(json!({"t": T_WELCOME, "cid": cid, "v": version, "av": app}))
            }
            Self::RoomJoined { rc, host, conf } => text(json!({
                "t": T_ROOM_JOINED, "rc": rc, "h": host,
                "conf": {"gdm": conf.gdm, "gDelay": conf.g_delay_ms, "sg": conf.sg_secs, "max": conf.max_players},
            })),
            Self::RoomState {
                players,
                host,
                playing,
                gid,
            } => {
                let mut map = Map::new();
                for p in players {
                    map.insert(p.cid.to_string(), player_json(p));
                }
                text(json!({"t": T_ROOM, "players": map, "h": host, "play": playing, "gid": gid}))
            }
            Self::PlayerJoined(p) => {
                let mut value = player_json(p);
                value["t"] = json!(T_JOINED);
                value["cid"] = json!(p.cid);
                text(value)
            }
            Self::PlayerLeft { cid } => text(json!({"t": T_LEFT, "cid": cid})),
            Self::NameChanged { cid, name } => text(json!({"t": T_NAME, "cid": cid, "n": name})),
            // Jstris sends the seed as a string; it also keeps u64 exact in JSON.
            Self::RoundStart { seed, gid } => {
                text(json!({"t": T_START, "seed": seed.to_string(), "gid": gid}))
            }
            Self::PlayerOut { cid, place } => text(json!({"t": T_OUT, "cid": cid, "p": place})),
            Self::RoundEnd { gid, results } => {
                text(json!({"t": T_END, "r": {"gid": gid, "res": results_json(results)}}))
            }
            Self::Results { gid, results } => {
                text(json!({"t": T_RESULTS, "r": {"gid": gid, "res": results_json(results)}}))
            }
            Self::Attack { lines, from } => text(json!({"t": T_ATTACK, "a": lines, "cid": from})),
            Self::SolidStart => text(json!({"t": T_SOLID})),
            Self::Notice { text: msg } => text(json!({"t": T_CHAT, "cid": 0, "m": msg})),
            Self::Chat { cid, text: msg } => text(json!({"t": T_CHAT, "cid": cid, "m": msg})),
            Self::Snapshot {
                rc,
                red_bar,
                matrix,
            } => snapshot_frame(*rc, *red_bar, matrix),
        }
    }

    pub fn decode(frame: &Frame) -> Option<Self> {
        let raw = match frame {
            Frame::Binary(bytes) => {
                return (bytes.len() == SNAPSHOT_LEN && bytes[0] == B_SNAPSHOT).then(|| {
                    Self::Snapshot {
                        rc: bytes[1],
                        red_bar: bytes[2],
                        matrix: unpack_matrix(&bytes[3..]),
                    }
                });
            }
            Frame::Text(raw) => raw,
        };
        let v: Value = serde_json::from_str(raw).ok()?;
        Some(match u(&v, "t")? {
            T_WELCOME => Self::Welcome {
                cid: u32_of(&v, "cid")?,
                version: u32_of(&v, "v")?,
                app: v.get("av").and_then(Value::as_str).map(str::to_string),
            },
            T_ROOM_JOINED => {
                let conf = v.get("conf")?;
                Self::RoomJoined {
                    rc: u8::try_from(u(&v, "rc")?).ok()?,
                    host: u32_of(&v, "h")?,
                    conf: RoomConf {
                        gdm: u8::try_from(u(conf, "gdm")?).ok()?,
                        g_delay_ms: u(conf, "gDelay")?,
                        sg_secs: u(conf, "sg")?,
                        max_players: usize::try_from(u(conf, "max")?).ok()?,
                    },
                }
            }
            T_ROOM => {
                let mut players: Vec<PlayerInfo> = v
                    .get("players")?
                    .as_object()?
                    .iter()
                    .filter_map(|(cid, p)| player_from(cid.parse().ok()?, p))
                    .collect();
                players.sort_by_key(|p| p.rc);
                Self::RoomState {
                    players,
                    host: u32_of(&v, "h")?,
                    playing: v.get("play")?.as_bool()?,
                    gid: u32_of(&v, "gid")?,
                }
            }
            T_JOINED => Self::PlayerJoined(player_from(u32_of(&v, "cid")?, &v)?),
            T_LEFT => Self::PlayerLeft {
                cid: u32_of(&v, "cid")?,
            },
            T_NAME => Self::NameChanged {
                cid: u32_of(&v, "cid")?,
                name: v.get("n")?.as_str()?.to_string(),
            },
            T_START => Self::RoundStart {
                seed: v.get("seed")?.as_str()?.parse().ok()?,
                gid: u32_of(&v, "gid")?,
            },
            T_OUT => Self::PlayerOut {
                cid: u32_of(&v, "cid")?,
                place: u32_of(&v, "p")?,
            },
            T_END => {
                let (gid, results) = results_from(&v)?;
                Self::RoundEnd { gid, results }
            }
            T_RESULTS => {
                let (gid, results) = results_from(&v)?;
                Self::Results { gid, results }
            }
            T_ATTACK => Self::Attack {
                lines: u32_of(&v, "a")?,
                from: u32_of(&v, "cid").unwrap_or(0),
            },
            T_SOLID => Self::SolidStart,
            // Jstris's chat id: from the room itself (cid 0) it is a notice.
            T_CHAT => {
                let text = v.get("m")?.as_str()?.to_string();
                match u32_of(&v, "cid").unwrap_or(0) {
                    0 => Self::Notice { text },
                    cid => Self::Chat { cid, text },
                }
            }
            _ => return None,
        })
    }
}

impl ClientMsg {
    pub fn encode(&self) -> Frame {
        match self {
            Self::Name { name, version } => text(json!({"t": T_NAME, "n": name, "v": version})),
            Self::Start => text(json!({"t": T_START})),
            Self::Chat { text: msg } => text(json!({"t": T_CHAT, "m": msg})),
            Self::Spectate { on } => text(json!({"t": T_SPECTATE, "on": on})),
            Self::GameOver { gid, pieces } => {
                text(json!({"t": T_OUT, "g": gid, "d": {"pcs": pieces}}))
            }
            Self::Stats { gid, pieces } => {
                text(json!({"t": T_STATS, "gid": gid, "d": {"pcs": pieces}}))
            }
            // Byte layout of Jstris `Live.sendAttack` in "targets" mode.
            Self::Attack {
                lines,
                kind,
                combo_attack,
                combo,
                gid,
                target,
            } => {
                let mut bytes = vec![B_ATTACK, *lines, *kind, *combo_attack, *combo];
                bytes.extend(((*gid & 0xFFFF) as u16).to_be_bytes());
                bytes.extend(target.to_be_bytes());
                Frame::Binary(bytes)
            }
            // Byte layout of Jstris `Live.sendSnapshot`; the server fills in `rc`.
            Self::Snapshot { red_bar, matrix } => snapshot_frame(0, *red_bar, matrix),
        }
    }

    pub fn decode(frame: &Frame) -> Option<Self> {
        let raw = match frame {
            Frame::Binary(bytes) => {
                return match *bytes.first()? {
                    B_SNAPSHOT if bytes.len() == SNAPSHOT_LEN => Some(Self::Snapshot {
                        red_bar: bytes[2],
                        matrix: unpack_matrix(&bytes[3..]),
                    }),
                    B_ATTACK if bytes.len() == ATTACK_LEN => Some(Self::Attack {
                        lines: bytes[1],
                        kind: bytes[2],
                        combo_attack: bytes[3],
                        combo: bytes[4],
                        gid: u32::from(u16::from_be_bytes([bytes[5], bytes[6]])),
                        target: u32::from_be_bytes([bytes[7], bytes[8], bytes[9], bytes[10]]),
                    }),
                    _ => None,
                };
            }
            Frame::Text(raw) => raw,
        };
        let v: Value = serde_json::from_str(raw).ok()?;
        let pieces = |v: &Value| v.get("d").and_then(|d| u32_of(d, "pcs")).unwrap_or(0);
        Some(match u(&v, "t")? {
            T_NAME => Self::Name {
                name: v.get("n")?.as_str()?.to_string(),
                version: u32_of(&v, "v").unwrap_or(0),
            },
            T_START => Self::Start,
            T_CHAT => Self::Chat {
                text: v.get("m")?.as_str()?.to_string(),
            },
            T_SPECTATE => Self::Spectate {
                on: v.get("on").and_then(Value::as_bool).unwrap_or(true),
            },
            T_OUT => Self::GameOver {
                gid: u32_of(&v, "g")?,
                pieces: pieces(&v),
            },
            T_STATS => Self::Stats {
                gid: u32_of(&v, "gid")?,
                pieces: pieces(&v),
            },
            _ => return None,
        })
    }
}
