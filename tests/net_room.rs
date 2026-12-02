use std::io::{Read, Write};
use std::net::TcpStream;
use std::thread::sleep;
use std::time::{Duration, Instant};

use tetris_io::adapters::net::room::{Out, Room, To};
use tetris_io::adapters::net::wire::{Frame, PROTOCOL_VERSION};
use tetris_io::adapters::net::{
    ClientMsg, Endpoint, Matrix, NetClient, NetEvent, RoomConf, RoomServer, ServerMsg,
    parse_endpoint,
};

fn sample_matrix() -> Matrix {
    let mut matrix = [[0u8; 10]; 20];
    for (y, row) in matrix.iter_mut().enumerate() {
        for (x, cell) in row.iter_mut().enumerate() {
            *cell = ((x + 3 * y) % 10) as u8;
        }
    }
    matrix
}

// ---------------------------------------------------------------- wire format

#[test]
fn attack_frame_uses_the_jstris_send_attack_byte_layout() {
    let msg = ClientMsg::Attack {
        lines: 4,
        kind: 7 | 0x80,
        combo_attack: 2,
        combo: 5,
        gid: 0x0102,
        target: 0x0A0B_0C0D,
    };
    // Jstris Live.sendAttack: [13, attack, type|b2b<<7, comboAttack, combo, gid hi, gid lo, cid x4].
    assert_eq!(
        msg.encode(),
        Frame::Binary(vec![13, 4, 0x87, 2, 5, 0x01, 0x02, 0x0A, 0x0B, 0x0C, 0x0D])
    );
    assert_eq!(ClientMsg::decode(&msg.encode()), Some(msg));
}

#[test]
fn snapshot_frame_uses_the_jstris_send_snapshot_byte_layout() {
    let matrix = sample_matrix();
    let Frame::Binary(bytes) = (ServerMsg::Snapshot {
        rc: 3,
        red_bar: 6,
        matrix,
    })
    .encode() else {
        panic!("snapshot must be binary");
    };
    // Jstris Live.sendSnapshot: 103 bytes, [2, rc, redBar], then two cells per byte, low nibble first.
    assert_eq!(bytes.len(), 103);
    assert_eq!(&bytes[..3], &[2, 3, 6]);
    assert_eq!(bytes[3], matrix[0][0] | (matrix[0][1] << 4));
    assert_eq!(bytes[102], matrix[19][8] | (matrix[19][9] << 4));
    assert_eq!(
        ServerMsg::decode(&Frame::Binary(bytes)),
        Some(ServerMsg::Snapshot {
            rc: 3,
            red_bar: 6,
            matrix
        })
    );
    let client = ClientMsg::Snapshot { red_bar: 6, matrix };
    assert_eq!(ClientMsg::decode(&client.encode()), Some(client));
}

#[test]
fn text_frames_carry_jstris_type_ids_and_round_trip() {
    let Frame::Text(start) = (ServerMsg::RoundStart {
        seed: u64::MAX,
        gid: 9,
    })
    .encode() else {
        panic!("round start must be text");
    };
    let start: serde_json::Value = serde_json::from_str(&start).expect("json");
    assert_eq!(start["t"], 5);
    assert_eq!(start["seed"], u64::MAX.to_string());
    let Frame::Text(attack) = (ServerMsg::Attack { lines: 4, from: 2 }).encode() else {
        panic!("attack must be text");
    };
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&attack).expect("json")["t"],
        13
    );

    let row = tetris_io::adapters::net::ResultRow {
        cid: 2,
        name: "Bo".to_string(),
        place: 1,
        wins: 3,
        time_secs: 61.5,
        sent: 20,
        received: 8,
        pieces: 140,
    };
    let player = tetris_io::adapters::net::PlayerInfo {
        cid: 2,
        name: "Bo".to_string(),
        rc: 1,
        wins: 3,
        playing: true,
        place: 0,
        spectator: true,
    };
    let server = [
        ServerMsg::Chat {
            cid: 3,
            text: "nice quad".to_string(),
        },
        ServerMsg::Notice {
            text: "Room is full".to_string(),
        },
        ServerMsg::Welcome {
            cid: 4,
            version: PROTOCOL_VERSION,
            app: Some("0.3.4".to_string()),
        },
        ServerMsg::RoomJoined {
            rc: 2,
            host: 1,
            conf: RoomConf::default(),
        },
        ServerMsg::RoomState {
            players: vec![player.clone()],
            host: 1,
            playing: true,
            gid: 7,
        },
        ServerMsg::PlayerJoined(player),
        ServerMsg::PlayerLeft { cid: 2 },
        ServerMsg::NameChanged {
            cid: 2,
            name: "Bo".to_string(),
        },
        ServerMsg::RoundStart {
            seed: u64::MAX,
            gid: 7,
        },
        ServerMsg::PlayerOut { cid: 2, place: 3 },
        ServerMsg::RoundEnd {
            gid: 7,
            results: vec![row.clone()],
        },
        ServerMsg::Results {
            gid: 7,
            results: vec![row],
        },
        ServerMsg::Attack { lines: 4, from: 2 },
        ServerMsg::SolidStart,
        ServerMsg::Notice {
            text: "Need at least 2 players".to_string(),
        },
    ];
    for msg in server {
        assert_eq!(ServerMsg::decode(&msg.encode()), Some(msg));
    }
    let client = [
        ClientMsg::Name {
            name: "Bo".to_string(),
            version: PROTOCOL_VERSION,
        },
        ClientMsg::Start,
        ClientMsg::Chat {
            text: "gl hf".to_string(),
        },
        ClientMsg::Spectate { on: true },
        ClientMsg::Spectate { on: false },
        ClientMsg::GameOver { gid: 7, pieces: 55 },
        ClientMsg::Stats { gid: 7, pieces: 80 },
    ];
    for msg in client {
        assert_eq!(ClientMsg::decode(&msg.encode()), Some(msg));
    }
    assert_eq!(
        ServerMsg::decode(&Frame::Text("not json".to_string())),
        None
    );
    assert_eq!(ClientMsg::decode(&Frame::Binary(vec![13, 1])), None);
}

// ------------------------------------------------------------------ addresses

#[test]
fn join_address_accepts_host_port_and_tunnel_urls() {
    let ep = |tls, host: &str, port, path: &str| Endpoint {
        tls,
        host: host.to_string(),
        port,
        path: path.to_string(),
    };
    let cases = [
        ("127.0.0.1:7878", ep(false, "127.0.0.1", 7878, "/")),
        (
            " 192.168.1.20:52801 ",
            ep(false, "192.168.1.20", 52801, "/"),
        ),
        ("http://localhost:7878", ep(false, "localhost", 7878, "/")),
        (
            "https://ab12-34.ngrok-free.app",
            ep(true, "ab12-34.ngrok-free.app", 443, "/"),
        ),
        (
            "HTTPS://room.trycloudflare.com/",
            ep(true, "room.trycloudflare.com", 443, "/"),
        ),
        (
            "http://example.org/play?room=1",
            ep(false, "example.org", 80, "/play?room=1"),
        ),
        (
            "wss://example.org:8443/ws",
            ep(true, "example.org", 8443, "/ws"),
        ),
        ("ws://[::1]:7878", ep(false, "::1", 7878, "/")),
        (
            "ab12-34.ngrok-free.app",
            ep(true, "ab12-34.ngrok-free.app", 443, "/"),
        ),
    ];
    for (input, want) in cases {
        assert_eq!(parse_endpoint(input), Ok(want), "{input}");
    }
    assert_eq!(
        parse_endpoint("https://ab12.ngrok-free.app")
            .expect("url")
            .url(),
        "wss://ab12.ngrok-free.app:443/"
    );
    for bad in [
        "",
        "192.168.1.20",
        "localhost",
        "ftp://x.org",
        "host:notaport",
        "host:99999",
    ] {
        assert!(parse_endpoint(bad).is_err(), "{bad} accepted");
    }
}

// ----------------------------------------------------------------- room rules

fn sent_to(outs: &[Out], cid: u32) -> Vec<ServerMsg> {
    outs.iter()
        .filter(|out| match out.to {
            To::All => true,
            To::One(target) => target == cid,
            To::AllExcept(skip) => skip != cid,
        })
        .map(|out| out.msg.clone())
        .collect()
}

fn room_with(players: usize) -> (Room, Vec<u32>) {
    let mut room = Room::new(RoomConf::default(), 1);
    let cids = (0..players).map(|_| room.join().expect("join").0).collect();
    (room, cids)
}

fn attack(gid: u32, lines: u8, combo_attack: u8, target: u32) -> ClientMsg {
    ClientMsg::Attack {
        lines,
        kind: 0,
        combo_attack,
        combo: 0,
        gid,
        target,
    }
}

#[test]
fn joining_announces_the_player_and_first_player_hosts() {
    let mut room = Room::new(RoomConf::default(), 1);
    let (a, outs) = room.join().expect("join");
    assert_eq!(
        sent_to(&outs, a)[..2],
        [
            ServerMsg::Welcome {
                cid: a,
                version: PROTOCOL_VERSION,
                app: Some(env!("CARGO_PKG_VERSION").to_string())
            },
            ServerMsg::RoomJoined {
                rc: 0,
                host: a,
                conf: RoomConf::default()
            },
        ]
    );
    let (b, outs) = room.join().expect("join");
    assert!(
        matches!(&sent_to(&outs, a)[..], [ServerMsg::PlayerJoined(p)] if p.cid == b && p.rc == 1)
    );
    assert!(sent_to(&outs, b).iter().any(
        |msg| matches!(msg, ServerMsg::RoomState { players, host, playing: false, .. } if players.len() == 2 && *host == a)
    ));
    let outs = room.handle(
        b,
        ClientMsg::Name {
            name: "  Duy\u{7} the very long name  ".to_string(),
            version: PROTOCOL_VERSION,
        },
        0,
    );
    assert_eq!(
        sent_to(&outs, a),
        [ServerMsg::NameChanged {
            cid: b,
            name: "Duy the very lo".to_string()
        }]
    );
}

#[test]
fn a_welcome_from_a_room_before_0_3_4_has_no_app_version() {
    let old = Frame::Text(r#"{"t":1,"cid":3,"v":2}"#.to_string());
    assert_eq!(
        ServerMsg::decode(&old),
        Some(ServerMsg::Welcome {
            cid: 3,
            version: 2,
            app: None
        })
    );
}

#[test]
fn a_player_on_another_version_leaves_the_room_and_is_told_why() {
    let (mut room, cids) = room_with(2);
    let (host, old) = (cids[0], cids[1]);
    let outs = room.handle(
        old,
        ClientMsg::Name {
            name: "Old".to_string(),
            version: PROTOCOL_VERSION - 1,
        },
        0,
    );
    assert!(!room.has_member(old));
    assert!(sent_to(&outs, host).contains(&ServerMsg::PlayerLeft { cid: old }));
    let told = sent_to(&outs, old);
    let Some(ServerMsg::Notice { text }) = told.last() else {
        panic!("no notice: {told:?}");
    };
    assert!(
        text.contains(env!("CARGO_PKG_VERSION")) && text.contains("npm i -g"),
        "{text}"
    );
    // A round needs two players: the refused one does not count.
    assert!(
        room.handle(host, ClientMsg::Start, 0)
            .iter()
            .all(|out| !matches!(out.msg, ServerMsg::RoundStart { .. }))
    );

    let (mut room, cids) = room_with(1);
    let outs = room.handle(
        cids[0],
        ClientMsg::Name {
            name: "Future".to_string(),
            version: PROTOCOL_VERSION + 1,
        },
        0,
    );
    let Some(ServerMsg::Notice { text }) = sent_to(&outs, cids[0]).last().cloned() else {
        panic!("no notice");
    };
    assert!(text.contains("Ask the host to update"), "{text}");
}

#[test]
fn chat_goes_to_everyone_cleaned_up_and_empty_lines_go_nowhere() {
    let (mut room, c) = room_with(3);
    let outs = room.handle(
        c[1],
        ClientMsg::Chat {
            text: "  gl\u{7} hf  ".to_string(),
        },
        0,
    );
    let want = ServerMsg::Chat {
        cid: c[1],
        text: "gl hf".to_string(),
    };
    for cid in &c {
        assert_eq!(
            sent_to(&outs, *cid),
            std::slice::from_ref(&want),
            "everyone, the sender too"
        );
    }
    assert!(
        room.handle(
            c[1],
            ClientMsg::Chat {
                text: " \n ".to_string()
            },
            0
        )
        .is_empty()
    );
    let long = room.handle(
        c[0],
        ClientMsg::Chat {
            text: "x".repeat(500),
        },
        0,
    );
    let ServerMsg::Chat { text, .. } = &sent_to(&long, c[2])[0] else {
        panic!("no chat");
    };
    assert_eq!(text.chars().count(), 120);
}

#[test]
fn a_watcher_is_not_dealt_into_rounds_and_does_not_count_as_a_player() {
    let (mut room, c) = room_with(3);
    let outs = room.handle(c[2], ClientMsg::Spectate { on: true }, 0);
    let ServerMsg::RoomState { players, .. } = &sent_to(&outs, c[0])[0] else {
        panic!("everyone hears who watches");
    };
    assert_eq!(
        players.iter().map(|p| p.spectator).collect::<Vec<_>>(),
        [false, false, true]
    );

    // Two players and a watcher: the round has two contestants.
    let outs = room.handle(c[0], ClientMsg::Start, 0);
    assert!(
        sent_to(&outs, c[2])
            .iter()
            .any(|m| matches!(m, ServerMsg::RoundStart { .. })),
        "the watcher hears the round start"
    );
    let ServerMsg::RoomState { players, .. } = sent_to(&outs, c[2])
        .into_iter()
        .rev()
        .find(|m| matches!(m, ServerMsg::RoomState { .. }))
        .expect("state")
    else {
        unreachable!()
    };
    assert_eq!(
        players.iter().map(|p| p.playing).collect::<Vec<_>>(),
        [true, true, false]
    );
    // An attack aimed at the watcher goes to a real player instead.
    let outs = room.handle(c[0], attack(1, 4, 0, c[2]), 1000);
    assert_eq!(sent_to(&outs, c[2]), [], "nothing lands on a watcher");
    assert!(sent_to(&outs, c[1]).contains(&ServerMsg::Attack {
        lines: 4,
        from: c[0]
    }));
    // One player out ends the round; the watcher is in no result.
    let outs = room.handle(c[1], ClientMsg::GameOver { gid: 1, pieces: 9 }, 5000);
    let Some(ServerMsg::RoundEnd { results, .. }) = sent_to(&outs, c[2])
        .into_iter()
        .find(|m| matches!(m, ServerMsg::RoundEnd { .. }))
    else {
        panic!("the watcher sees the results");
    };
    assert_eq!(
        results.iter().map(|r| r.cid).collect::<Vec<_>>(),
        [c[0], c[1]]
    );

    // A watcher alone with one player is not a game; playing again makes it one.
    let (mut room, c) = room_with(2);
    room.handle(c[1], ClientMsg::Spectate { on: true }, 0);
    let refused = room.handle(c[0], ClientMsg::Start, 0);
    assert_eq!(
        sent_to(&refused, c[0]),
        [ServerMsg::Notice {
            text: "Need at least 2 players".to_string()
        }]
    );
    room.handle(c[1], ClientMsg::Spectate { on: false }, 0);
    assert!(
        room.handle(c[0], ClientMsg::Start, 0)
            .iter()
            .any(|o| matches!(o.msg, ServerMsg::RoundStart { .. }))
    );
}

#[test]
fn only_the_host_starts_and_a_round_needs_two_players() {
    let (mut room, cids) = room_with(1);
    let outs = room.handle(cids[0], ClientMsg::Start, 0);
    assert_eq!(
        outs,
        [Out {
            to: To::One(cids[0]),
            msg: ServerMsg::Notice {
                text: "Need at least 2 players".to_string()
            }
        }]
    );
    let (b, _) = room.join().expect("join");
    let outs = room.handle(b, ClientMsg::Start, 0);
    assert!(matches!(
        &outs[..],
        [Out {
            to: To::One(_),
            msg: ServerMsg::Notice { .. }
        }]
    ));
    let outs = room.handle(cids[0], ClientMsg::Start, 0);
    let [
        Out {
            to: To::All,
            msg:
                ServerMsg::RoundStart {
                    seed: first,
                    gid: 1,
                },
        },
        // ...followed by who plays and who watches.
        Out {
            to: To::All,
            msg: ServerMsg::RoomState { playing: true, .. },
        },
    ] = outs[..]
    else {
        panic!("expected a round start, got {outs:?}");
    };
    // Finish and restart: every round gets a new piece seed.
    room.handle(b, ClientMsg::GameOver { gid: 1, pieces: 3 }, 1000);
    let outs = room.handle(cids[0], ClientMsg::Start, 2000);
    let [
        Out {
            msg:
                ServerMsg::RoundStart {
                    seed: second,
                    gid: 2,
                },
            ..
        },
        _,
    ] = outs[..]
    else {
        panic!("expected a second round, got {outs:?}");
    };
    assert_ne!(first, second);
}

#[test]
fn attack_goes_to_the_chosen_target_and_combo_attack_is_added() {
    let (mut room, c) = room_with(4);
    room.handle(c[0], ClientMsg::Start, 0);
    let outs = room.handle(c[0], attack(1, 4, 1, c[2]), 100);
    assert_eq!(
        outs,
        [Out {
            to: To::One(c[2]),
            msg: ServerMsg::Attack {
                lines: 5,
                from: c[0]
            }
        }]
    );
    // Stale round id, zero lines and attacks outside a round are dropped.
    assert!(room.handle(c[0], attack(9, 4, 0, c[2]), 100).is_empty());
    assert!(room.handle(c[0], attack(1, 0, 0, c[2]), 100).is_empty());
}

#[test]
fn attack_falls_back_to_the_next_living_player() {
    let (mut room, c) = room_with(4);
    room.handle(c[0], ClientMsg::Start, 0);
    room.handle(c[1], ClientMsg::GameOver { gid: 1, pieces: 10 }, 500);
    // Dead target, self target and unknown target all move on to the next living player.
    for target in [c[1], c[0], 999] {
        let outs = room.handle(c[0], attack(1, 2, 0, target), 600);
        assert_eq!(
            outs,
            [Out {
                to: To::One(c[2]),
                msg: ServerMsg::Attack {
                    lines: 2,
                    from: c[0]
                }
            }]
        );
    }
    let outs = room.handle(c[3], attack(1, 2, 0, c[3]), 600);
    assert_eq!(
        outs[0].to,
        To::One(c[0]),
        "wraps around to the first living player"
    );
    // A dead player cannot attack.
    assert!(room.handle(c[1], attack(1, 4, 0, c[0]), 700).is_empty());
}

#[test]
fn places_count_up_from_the_bottom_and_last_player_wins() {
    let (mut room, c) = room_with(3);
    room.handle(
        c[1],
        ClientMsg::Name {
            name: "Mid".to_string(),
            version: PROTOCOL_VERSION,
        },
        0,
    );
    room.handle(c[0], ClientMsg::Start, 0);
    room.handle(c[0], attack(1, 4, 0, c[2]), 1000);
    room.handle(c[1], attack(1, 3, 0, c[2]), 1000);

    let outs = room.handle(c[2], ClientMsg::GameOver { gid: 1, pieces: 21 }, 30_000);
    assert_eq!(
        outs,
        [Out {
            to: To::All,
            msg: ServerMsg::PlayerOut {
                cid: c[2],
                place: 3
            }
        }]
    );
    // A second game-over from the same player changes nothing.
    assert!(
        room.handle(c[2], ClientMsg::GameOver { gid: 1, pieces: 21 }, 31_000)
            .is_empty()
    );

    let outs = room.handle(c[0], ClientMsg::GameOver { gid: 1, pieces: 60 }, 45_500);
    assert_eq!(
        outs[0].msg,
        ServerMsg::PlayerOut {
            cid: c[0],
            place: 2
        }
    );
    let ServerMsg::RoundEnd { gid: 1, results } = &outs[1].msg else {
        panic!("round must end when one player is left: {outs:?}");
    };
    let summary: Vec<_> = results
        .iter()
        .map(|r| {
            (
                r.place,
                r.cid,
                r.name.as_str(),
                r.wins,
                r.time_secs,
                r.sent,
                r.received,
                r.pieces,
            )
        })
        .collect();
    assert_eq!(
        summary,
        [
            // Times start after READY / GO (1.8 s): 45.5 s and 30 s since Start.
            (1, c[1], "Mid", 1, 43.7, 3, 0, 0),
            (2, c[0], "Player1", 0, 43.7, 4, 0, 60),
            (3, c[2], "Player3", 0, 28.2, 0, 7, 21),
        ]
    );
    // The winner reports its piece count afterwards; everyone gets updated results.
    let outs = room.handle(c[1], ClientMsg::Stats { gid: 1, pieces: 77 }, 46_000);
    assert!(
        matches!(&outs[..], [Out { to: To::All, msg: ServerMsg::Results { results, .. } }] if results[0].pieces == 77)
    );
}

#[test]
fn leaving_mid_round_forfeits_and_host_moves_on() {
    let (mut room, c) = room_with(3);
    room.handle(c[0], ClientMsg::Start, 0);
    let outs = room.leave(c[0], 5000);
    let msgs = sent_to(&outs, c[1]);
    assert_eq!(
        msgs[0],
        ServerMsg::PlayerOut {
            cid: c[0],
            place: 3
        }
    );
    assert_eq!(msgs[1], ServerMsg::PlayerLeft { cid: c[0] });
    assert!(
        matches!(&msgs[2], ServerMsg::RoomState { host, playing: true, players, .. } if *host == c[1] && players.len() == 2)
    );

    let outs = room.leave(c[2], 6000);
    let ServerMsg::RoundEnd { results, .. } = &outs[1].msg else {
        panic!("round must end: {outs:?}");
    };
    assert_eq!(results[0].cid, c[1]);
    assert!(
        results[1].time_secs < 0.0 && results[2].time_secs < 0.0,
        "forfeits are negative times"
    );
    assert_eq!(room.player_count(), 1);
}

#[test]
fn late_joiner_watches_and_room_has_a_size_limit() {
    let conf = RoomConf {
        max_players: 3,
        ..RoomConf::default()
    };
    let mut room = Room::new(conf, 1);
    let a = room.join().expect("join").0;
    let b = room.join().expect("join").0;
    room.handle(a, ClientMsg::Start, 0);
    room.handle(b, ClientMsg::GameOver { gid: 1, pieces: 1 }, 10);
    room.handle(a, ClientMsg::Start, 20);
    let (late, outs) = room.join().expect("join");
    let state = sent_to(&outs, late)
        .into_iter()
        .find_map(|msg| match msg {
            ServerMsg::RoomState {
                players,
                playing,
                gid,
                ..
            } => Some((players, playing, gid)),
            _ => None,
        })
        .expect("room state");
    assert!(state.1 && state.2 == 2);
    let playing: Vec<bool> = state.0.iter().map(|p| p.playing).collect();
    assert_eq!(
        playing,
        [true, true, false],
        "the late joiner is not in the running round"
    );
    // Attacks never reach or come from a spectator.
    assert!(room.handle(late, attack(2, 4, 0, a), 30).is_empty());
    assert_eq!(room.handle(a, attack(2, 4, 0, late), 30)[0].to, To::One(b));
    assert_eq!(room.join().unwrap_err(), "Room is full");
}

#[test]
fn a_hosted_room_keeps_its_owner_as_host_even_when_others_connect_first() {
    let mut room = Room::with_reserved_host(RoomConf::default(), 1);
    let (early, outs) = room.join().expect("join");
    assert!(
        sent_to(&outs, early).contains(&ServerMsg::RoomJoined {
            rc: 0,
            host: 0,
            conf: RoomConf::default()
        }),
        "an early joiner is not promoted to host"
    );
    assert!(matches!(
        &room.handle(early, ClientMsg::Start, 0)[..],
        [Out {
            to: To::One(_),
            msg: ServerMsg::Notice { .. }
        }]
    ));
    let (owner, outs) = room.join_as_owner().expect("join");
    assert!(
        sent_to(&outs, early)
            .iter()
            .any(|msg| matches!(msg, ServerMsg::RoomState { host, .. } if *host == owner)),
        "the early joiner is told who hosts"
    );
    let outs = room.handle(owner, ClientMsg::Start, 0);
    assert!(matches!(
        &outs[..],
        [
            Out {
                to: To::All,
                msg: ServerMsg::RoundStart { .. }
            },
            Out {
                to: To::All,
                msg: ServerMsg::RoomState { .. }
            }
        ]
    ));
    // When the owner goes, nobody inherits the room: its process is closing it.
    let outs = room.leave(owner, 10);
    assert!(
        !outs
            .iter()
            .any(|out| matches!(&out.msg, ServerMsg::RoomState { host, .. } if *host == early))
    );
}

#[test]
fn snapshots_are_relayed_with_the_senders_slot_and_solid_garbage_starts_on_time() {
    let (mut room, c) = room_with(3);
    let matrix = sample_matrix();
    let outs = room.handle(c[1], ClientMsg::Snapshot { red_bar: 4, matrix }, 0);
    assert_eq!(
        outs,
        [Out {
            to: To::AllExcept(c[1]),
            msg: ServerMsg::Snapshot {
                rc: 1,
                red_bar: 4,
                matrix
            }
        }]
    );
    assert!(room.tick(500_000).is_empty(), "no round, no solid garbage");
    room.handle(c[0], ClientMsg::Start, 1000);
    // 120 s of play, counted after the 1.8 s READY / GO.
    assert!(room.tick(122_799).is_empty());
    assert_eq!(
        room.tick(122_800),
        [Out {
            to: To::All,
            msg: ServerMsg::SolidStart
        }]
    );
    assert!(room.tick(130_000).is_empty(), "sent once per round");
}

// ----------------------------------------------------- real sockets, end to end

struct Player {
    client: NetClient,
    log: Vec<ServerMsg>,
    cid: u32,
}

impl Player {
    fn join(address: &str, name: &str) -> Self {
        let client = NetClient::connect(parse_endpoint(address).expect("address"));
        let mut player = Self {
            client,
            log: Vec::new(),
            cid: 0,
        };
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            match player.client.try_recv() {
                Some(NetEvent::Connected) => break,
                Some(NetEvent::Closed(reason)) => panic!("{address}: {reason}"),
                _ => {}
            }
            assert!(Instant::now() < deadline, "{address}: no connection");
            sleep(Duration::from_millis(2));
        }
        player.client.send(&ClientMsg::Name {
            name: name.to_string(),
            version: PROTOCOL_VERSION,
        });
        let ServerMsg::Welcome { cid, .. } =
            player.wait(|m| matches!(m, ServerMsg::Welcome { .. }))
        else {
            unreachable!()
        };
        player.cid = cid;
        player
    }

    fn wait(&mut self, want: impl Fn(&ServerMsg) -> bool) -> ServerMsg {
        if let Some(at) = self.log.iter().position(&want) {
            return self.log.remove(at);
        }
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            match self.client.try_recv() {
                Some(NetEvent::Msg(msg)) if want(&msg) => return msg,
                Some(NetEvent::Msg(msg)) => self.log.push(msg),
                Some(NetEvent::Closed(reason)) => panic!("closed: {reason}"),
                _ => sleep(Duration::from_millis(1)),
            }
            assert!(
                Instant::now() < deadline,
                "message never arrived; saw {:?}",
                self.log
            );
        }
    }
}

#[test]
fn three_players_play_a_round_over_real_websockets() {
    let server = RoomServer::start_on(0, RoomConf::default(), 42).expect("server");
    let port = server.port;
    // The owner's secret path makes this connection the host, whoever connects first.
    let mut host = Player::join(
        &format!("ws://127.0.0.1:{port}{}", server.host_path()),
        "Host",
    );
    // The same room joined by plain address and by the http:// URL a tunnel would print.
    let mut bo = Player::join(&format!("http://127.0.0.1:{port}"), "Bo");
    let mut cy = Player::join(&format!("ws://localhost:{port}/"), "Cy");
    host.wait(|m| matches!(m, ServerMsg::NameChanged { name, .. } if name == "Cy"));

    host.client.send(&ClientMsg::Start);
    let mut seeds = Vec::new();
    for player in [&mut host, &mut bo, &mut cy] {
        let ServerMsg::RoundStart { seed, gid: 1 } =
            player.wait(|m| matches!(m, ServerMsg::RoundStart { .. }))
        else {
            panic!("no round start");
        };
        seeds.push(seed);
    }
    assert!(
        seeds[0] == seeds[1] && seeds[1] == seeds[2],
        "everyone gets the same piece seed"
    );

    let matrix = sample_matrix();
    bo.client.send(&ClientMsg::Snapshot { red_bar: 2, matrix });
    for player in [&mut host, &mut cy] {
        assert_eq!(
            player.wait(|m| matches!(m, ServerMsg::Snapshot { .. })),
            ServerMsg::Snapshot {
                rc: 1,
                red_bar: 2,
                matrix
            }
        );
    }

    host.client.send(&attack(1, 4, 0, cy.cid));
    assert_eq!(
        cy.wait(|m| matches!(m, ServerMsg::Attack { .. })),
        ServerMsg::Attack {
            lines: 4,
            from: host.cid
        }
    );

    cy.client.send(&ClientMsg::GameOver { gid: 1, pieces: 12 });
    assert_eq!(
        bo.wait(|m| matches!(m, ServerMsg::PlayerOut { .. })),
        ServerMsg::PlayerOut {
            cid: cy.cid,
            place: 3
        }
    );
    // Bo closes the game mid-round: a forfeit, and the host is the last one standing.
    let bo_cid = bo.cid;
    drop(bo);
    let ServerMsg::RoundEnd { results, .. } =
        host.wait(|m| matches!(m, ServerMsg::RoundEnd { .. }))
    else {
        unreachable!()
    };
    let order: Vec<_> = results
        .iter()
        .map(|r| (r.place, r.name.as_str(), r.sent, r.received))
        .collect();
    assert_eq!(order, [(1, "Host", 4, 0), (2, "Bo", 0, 0), (3, "Cy", 0, 4)]);
    assert_eq!(
        host.wait(|m| matches!(m, ServerMsg::PlayerLeft { .. })),
        ServerMsg::PlayerLeft { cid: bo_cid }
    );

    // Closing the room disconnects whoever is still in it.
    drop(server);
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if let Some(NetEvent::Closed(_)) = cy.client.try_recv() {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "player was not told the room closed"
        );
        sleep(Duration::from_millis(2));
    }
}

#[test]
fn a_refused_player_hears_only_the_notice_over_real_websockets() {
    let server = RoomServer::start_on(0, RoomConf::default(), 7).expect("server");
    let port = server.port;
    let mut host = Player::join(
        &format!("ws://127.0.0.1:{port}{}", server.host_path()),
        "Host",
    );
    // An old build: connects, then names itself with the previous protocol.
    let old = NetClient::connect(parse_endpoint(&format!("127.0.0.1:{port}")).expect("address"));
    let deadline = Instant::now() + Duration::from_secs(5);
    while !matches!(old.try_recv(), Some(NetEvent::Connected)) {
        assert!(Instant::now() < deadline, "no connection");
        sleep(Duration::from_millis(2));
    }
    old.send(&ClientMsg::Name {
        name: "Old".to_string(),
        version: PROTOCOL_VERSION - 1,
    });
    host.wait(|m| matches!(m, ServerMsg::PlayerLeft { .. }));
    host.client.send(&ClientMsg::Name {
        name: "Renamed".to_string(),
        version: PROTOCOL_VERSION,
    });
    host.wait(|m| matches!(m, ServerMsg::NameChanged { name, .. } if name == "Renamed"));
    sleep(Duration::from_millis(100));

    let mut heard = Vec::new();
    while let Some(event) = old.try_recv() {
        if let NetEvent::Msg(msg) = event {
            heard.push(msg);
        }
    }
    let notice = heard
        .iter()
        .position(|m| matches!(m, ServerMsg::Notice { .. }));
    let notice = notice.unwrap_or_else(|| panic!("no notice in {heard:?}"));
    assert!(
        heard[notice + 1..].is_empty(),
        "room traffic after the refusal: {:?}",
        &heard[notice + 1..]
    );
}

#[test]
fn a_browser_visiting_the_room_url_gets_a_plain_http_answer() {
    let server = RoomServer::start_on(0, RoomConf::default(), 1).expect("server");
    let mut stream = TcpStream::connect(("127.0.0.1", server.port)).expect("connect");
    stream
        .write_all(b"GET / HTTP/1.1\r\nHost: example.ngrok-free.app\r\nAccept: text/html\r\n\r\n")
        .expect("request");
    let mut response = String::new();
    stream.read_to_string(&mut response).expect("response");
    assert!(response.starts_with("HTTP/1.1 200 OK\r\n"), "{response}");
    assert!(
        response.contains("tetris-io multiplayer room"),
        "{response}"
    );
}

#[test]
fn connecting_to_nothing_fails_fast_with_a_reason() {
    let port = {
        let server = RoomServer::start_on(0, RoomConf::default(), 1).expect("server");
        server.port
    };
    sleep(Duration::from_millis(50));
    // Closed local port and a non-routable address (TEST-NET-3).
    for address in [format!("127.0.0.1:{port}"), "203.0.113.1:9".to_string()] {
        let started = Instant::now();
        let client = NetClient::connect(parse_endpoint(&address).expect("address"));
        loop {
            match client.try_recv() {
                Some(NetEvent::Closed(reason)) => {
                    assert!(!reason.is_empty());
                    break;
                }
                Some(other) => panic!("{address}: unexpected {other:?}"),
                None => sleep(Duration::from_millis(5)),
            }
            assert!(
                started.elapsed() < Duration::from_secs(8),
                "{address} never failed"
            );
        }
    }
}

/// Needs internet, so it is opt-in: `cargo test --test net_room -- --ignored`.
/// Proves the `https://` path a tunnel URL takes: TLS (rustls + bundled web
/// roots) and the WebSocket upgrade against a public echo server.
#[test]
#[ignore = "needs internet access"]
fn https_url_completes_a_tls_websocket_handshake() {
    let client = NetClient::connect(parse_endpoint("https://echo.websocket.org").expect("url"));
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        match client.try_recv() {
            Some(NetEvent::Connected) => break,
            Some(NetEvent::Closed(reason)) => panic!("TLS WebSocket handshake failed: {reason}"),
            _ => sleep(Duration::from_millis(10)),
        }
        assert!(Instant::now() < deadline, "no answer from the echo server");
    }
}
