//! Two game clients in one room over real WebSockets, without a terminal:
//! the game's own attacks, cancelling, snapshots and round end.

use std::thread::sleep;
use std::time::{Duration, Instant};

use tetris_io::adapters::net::parse_endpoint;
use tetris_io::app::config::AppConfig;
use tetris_io::app::versus::{NetRoom, RoomEvent};
use tetris_io::domain::board::{BOARD_HEIGHT, BOARD_WIDTH};
use tetris_io::domain::command::Command;
use tetris_io::domain::events::Event;
use tetris_io::domain::piece::{Piece, PieceType};
use tetris_io::domain::state::SPAWN_Y;
use tetris_io::domain::timing::READY_GO_MS;

const BOTTOM: i32 = BOARD_HEIGHT as i32 - 1;

fn pump(
    rooms: &mut [&mut NetRoom],
    config: &AppConfig,
    done: impl Fn(&[&mut NetRoom]) -> bool,
) -> Vec<RoomEvent> {
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut events = Vec::new();
    loop {
        for room in rooms.iter_mut() {
            events.extend(room.poll(config, Instant::now()));
        }
        if done(rooms) {
            return events;
        }
        assert!(
            Instant::now() < deadline,
            "room never reached the expected state; events {events:?}; members {:?}",
            rooms
                .iter()
                .map(|room| (
                    room.my_cid,
                    room.host,
                    room.members
                        .iter()
                        .map(|m| (m.cid, m.name.clone()))
                        .collect::<Vec<_>>()
                ))
                .collect::<Vec<_>>()
        );
        sleep(Duration::from_millis(2));
    }
}

/// Four rows filled except column 0, and an I piece to drop into the well.
fn set_up_quad(room: &mut NetRoom) -> Vec<Command> {
    let state = &mut room.game.as_mut().expect("game").session.state;
    for y in BOTTOM - 3..=BOTTOM {
        for x in 1..BOARD_WIDTH as i32 {
            state.board.set(x, y, Some(PieceType::O));
        }
    }
    // A leftover block keeps the quad from being a perfect clear (which sends 10).
    state.board.set(5, BOTTOM - 4, Some(PieceType::O));
    state.active = Piece::new(PieceType::I, 3, SPAWN_Y);
    let mut commands = vec![Command::RotateRight];
    commands.extend([Command::MoveLeft; 8]);
    commands.push(Command::HardDrop);
    commands
}

#[test]
fn a_quad_attacks_the_opponent_and_the_opponents_quad_cancels_it() {
    let config = AppConfig::default();
    let mut ann = NetRoom::host("Ann").expect("host");
    let port = ann.hosted_port().expect("port");
    let address = format!("http://127.0.0.1:{port}");
    let mut bo = NetRoom::join(parse_endpoint(&address).expect("address"), address, "Bo");
    // Slot order follows connection order, which is a race; names tell them apart.
    pump(&mut [&mut ann, &mut bo], &config, |rooms| {
        rooms.iter().all(|room| {
            let mut names: Vec<&str> = room.members.iter().map(|m| m.name.as_str()).collect();
            names.sort_unstable();
            names == ["Ann", "Bo"] && room.host != 0
        })
    });
    assert!(
        ann.is_host() && !bo.is_host(),
        "whoever connects first, the player running the room hosts it"
    );

    ann.request_start();
    let events = pump(&mut [&mut ann, &mut bo], &config, |rooms| {
        rooms.iter().all(|r| r.game.is_some())
    });
    assert_eq!(
        events
            .iter()
            .filter(|e| **e == RoomEvent::RoundStarted)
            .count(),
        2
    );
    let queue = |room: &NetRoom| {
        room.game
            .as_ref()
            .expect("game")
            .session
            .state
            .queue
            .clone()
    };
    assert_eq!(queue(&ann), queue(&bo), "both play the same piece sequence");

    // Ann clears four lines: the game sends its own attack frame to Bo.
    // READY / GO: for 1.8 s the game takes no input and sends nothing.
    let commands = set_up_quad(&mut ann);
    assert!(ann.step_game(&config, &commands, Instant::now()).is_empty());
    let go = Instant::now() + Duration::from_millis(READY_GO_MS);
    let events = ann.step_game(&config, &commands, go);
    assert!(events.contains(&Event::LinesCleared(4)), "{events:?}");
    assert!(events.contains(&Event::OutgoingGarbage(4)), "{events:?}");
    assert_eq!(
        ann.game.as_ref().expect("game").target,
        bo.my_cid,
        "the only opponent is the target"
    );
    let pending = |room: &NetRoom| {
        room.game
            .as_ref()
            .expect("game")
            .session
            .state
            .pending_garbage()
    };
    pump(&mut [&mut ann, &mut bo], &config, |rooms| {
        pending(rooms[1]) == 4
    });

    // Bo sees Ann's field (bottom row emptied by the quad), Ann gets Bo's snapshot too.
    bo.step_game(&config, &[], go);
    pump(&mut [&mut ann, &mut bo], &config, |rooms| {
        rooms
            .iter()
            .all(|room| room.opponents().all(|m| m.matrix.is_some()))
    });

    // Bo answers with a quad of its own: 4 attack lines cancel the 4 incoming, nothing is sent.
    let commands = set_up_quad(&mut bo);
    let events = bo.step_game(&config, &commands, go);
    assert!(events.contains(&Event::LinesCleared(4)), "{events:?}");
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::OutgoingGarbage(_))),
        "{events:?}"
    );
    assert_eq!(pending(&bo), 0);
    let until = Instant::now() + Duration::from_millis(300);
    while Instant::now() < until {
        ann.poll(&config, Instant::now());
        bo.poll(&config, Instant::now());
        sleep(Duration::from_millis(2));
    }
    assert_eq!(pending(&ann), 0, "a fully cancelled attack reaches nobody");

    // Bo's spawn area is blocked: the next lock ends Bo's game and Ann wins the round.
    let state = &mut bo.game.as_mut().expect("game").session.state;
    for y in 0..4 {
        for x in 3..7 {
            state.board.set(x, y, Some(PieceType::O));
        }
    }
    let mut now = go;
    for _ in 0..40 {
        now += Duration::from_millis(600);
        bo.step_game(&config, &[Command::HardDrop], now);
        if bo.game.as_ref().expect("game").finished() {
            break;
        }
    }
    assert!(
        bo.game.as_ref().expect("game").finished(),
        "Bo must top out"
    );
    let events = pump(&mut [&mut ann, &mut bo], &config, |rooms| {
        rooms.iter().all(|r| !r.round_running)
    });
    assert_eq!(
        events
            .iter()
            .filter(|e| **e == RoomEvent::RoundEnded)
            .count(),
        2
    );
    assert!(
        ann.game.as_ref().expect("game").finished(),
        "the winner's clock stops"
    );
    let places = |room: &NetRoom| -> Vec<(String, u32, u32)> {
        room.results
            .iter()
            .map(|r| (r.name.clone(), r.place, r.sent))
            .collect()
    };
    let want = vec![("Ann".to_string(), 1, 4), ("Bo".to_string(), 2, 0)];
    assert_eq!(places(&ann), want);
    assert_eq!(places(&bo), want);
    assert_eq!(ann.me().map(|m| (m.place, m.wins)), Some((1, 1)));

    // The host closing the room ends it for the other player.
    drop(ann);
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if bo
            .poll(&config, Instant::now())
            .iter()
            .any(|e| matches!(e, RoomEvent::Closed(_)))
        {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "Bo was never told the room closed"
        );
        sleep(Duration::from_millis(2));
    }
}
