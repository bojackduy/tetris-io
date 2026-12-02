//! The pages around the game: what they show, that they fit, and that they
//! hold still unless effects are on Full.

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use tetris_io::adapters::fx::FxLevel;
use tetris_io::adapters::screens::{
    LobbyPlayer, LobbyView, SaveView, ScoreRow, ScreenAnim, SettingRow, render_high_scores,
    render_join, render_lobby, render_save_score, render_settings,
};
use tetris_io::application::flow::SETTINGS_ITEMS;

fn draw(size: (u16, u16), page: impl FnOnce(&mut ratatui::Frame)) -> (Vec<String>, Buffer) {
    let mut terminal = Terminal::new(TestBackend::new(size.0, size.1)).expect("terminal");
    terminal.draw(page).expect("draw");
    let buf = terminal.backend().buffer().clone();
    let lines = (0..size.1)
        .map(|y| {
            (0..size.0)
                .map(|x| buf[(x, y)].symbol())
                .collect::<String>()
        })
        .collect();
    (lines, buf)
}

fn moving(opened: f64) -> ScreenAnim {
    ScreenAnim {
        level: FxLevel::Full,
        opened,
        moved: opened,
    }
}

fn setting_rows() -> Vec<SettingRow> {
    SETTINGS_ITEMS
        .iter()
        .map(|item| SettingRow {
            group: item.group(),
            label: item.label(),
            value: match item.label() {
                "Sound volume (%)" => "60".to_string(),
                "Soft-drop speed" => "Fast 120/s".to_string(),
                "Back" => String::new(),
                _ => "val".to_string(),
            },
            gauge: (item.label() == "Sound volume (%)").then_some(0.6),
            adjustable: !item.is_binding() && item.label() != "Back",
        })
        .collect()
}

#[test]
fn settings_show_every_item_in_groups_and_mark_the_selected_one() {
    let rows = setting_rows();
    let (lines, _) = draw((80, 24), |f| {
        render_settings(
            f,
            &rows,
            0,
            false,
            "CHANGES SAVE AS YOU GO",
            ScreenAnim::still(),
        )
    });
    let text = lines.join("\n");
    for row in &rows {
        assert!(text.contains(row.label), "{} missing:\n{text}", row.label);
    }
    for group in ["HANDLING", "SOUND", "LOOK", "CONTROLS", "SETTINGS"] {
        assert!(text.contains(group), "{group} missing");
    }
    // Two columns: handling on the left, key bindings on the right, same row.
    let first = lines.iter().find(|l| l.contains("DAS (ms)")).expect("row");
    assert!(first.contains("Move Left"), "{first}");
    assert!(
        first.contains("◂ val ▸"),
        "selected value has arrows: {first}"
    );
    let volume = lines
        .iter()
        .find(|l| l.contains("Sound volume"))
        .expect("row");
    assert!(
        volume.contains("━━━━━───") && volume.contains("60"),
        "gauge: {volume}"
    );
    assert!(text.contains("CHANGES SAVE AS YOU GO") && text.contains("Esc back"));

    // Rebinding: the selected binding asks for a key.
    let bind = rows.iter().position(|r| r.label == "Hold").expect("hold");
    let (lines, _) = draw((80, 24), |f| {
        render_settings(
            f,
            &rows,
            bind,
            true,
            "PRESS A KEY FOR HOLD",
            ScreenAnim::still(),
        )
    });
    let hold = lines.iter().find(|l| l.contains("Hold")).expect("row");
    assert!(hold.contains("press a key"), "{hold}");
    assert!(lines.join("").contains("PRESS A KEY FOR HOLD"));
}

#[test]
fn settings_scroll_to_the_selected_row_when_the_terminal_is_small() {
    let rows = setting_rows();
    for selected in [0, 9, rows.len() - 1] {
        let (lines, _) = draw((50, 12), |f| {
            render_settings(f, &rows, selected, false, "", ScreenAnim::still())
        });
        let wanted = rows[selected].label;
        assert!(
            lines.iter().any(|l| l.contains(wanted)),
            "{wanted} scrolled out of view:\n{}",
            lines.join("\n")
        );
    }
    // A long value never runs into its label.
    let (lines, _) = draw((80, 24), |f| {
        render_settings(f, &rows, 3, false, "", ScreenAnim::still())
    });
    let row = lines
        .iter()
        .find(|l| l.contains("Fast 120/s"))
        .expect("row");
    assert!(row.contains("Soft-drop speed"), "{row}");
}

#[test]
fn high_scores_rank_the_runs_and_say_so_when_there_are_none() {
    let rows = [
        ScoreRow {
            name: "Duy",
            score: 1_234_567,
            lines: 240,
            time_secs: 615,
            mode: "Endless",
        },
        ScoreRow {
            name: "A name that is far too long",
            score: 9_000,
            lines: 40,
            time_secs: 59,
            mode: "40 Lines 40",
        },
        ScoreRow {
            name: "Cy",
            score: 120,
            lines: 2,
            time_secs: 5,
            mode: "Blitz 2:00",
        },
        ScoreRow {
            name: "Dee",
            score: 7,
            lines: 0,
            time_secs: 1,
            mode: "Endless",
        },
    ];
    let (lines, buf) = draw((80, 24), |f| {
        render_high_scores(f, &rows, ScreenAnim::still())
    });
    let text = lines.join("\n");
    let first = lines.iter().find(|l| l.contains("Duy")).expect("row");
    assert!(
        first.contains('★') && first.contains("1,234,567") && first.contains("10:15"),
        "{first}"
    );
    assert!(first.contains("240") && first.contains("Endless"));
    let second = lines.iter().find(|l| l.contains("9,000")).expect("row");
    assert!(
        second.contains("A name that is ") && !second.contains("far too long"),
        "{second}"
    );
    assert!(text.contains("TOP 4") && text.contains("SCORE") && text.contains("HIGH SCORES"));
    // Gold, silver, bronze, then the page colour.
    let y = |name: &str| lines.iter().position(|l| l.contains(name)).expect("row") as u16;
    let bar = |name: &str| buf[(2, y(name))].fg;
    let colours = [bar("Duy"), bar("9,000"), bar("Cy"), bar("Dee")];
    assert!(
        colours
            .iter()
            .enumerate()
            .all(|(i, c)| colours[i + 1..].iter().all(|d| d != c)),
        "{colours:?}"
    );

    // With effects on, the scores count up to their value.
    let (start, _) = draw((80, 24), |f| render_high_scores(f, &rows, moving(0.2)));
    assert!(!start.join("").contains("1,234,567"));
    let (done, _) = draw((80, 24), |f| render_high_scores(f, &rows, moving(3.0)));
    assert!(done.join("").contains("1,234,567"));

    let (lines, _) = draw((80, 24), |f| {
        render_high_scores(f, &[], ScreenAnim::still())
    });
    assert!(lines.join("").contains("NO RUNS YET") && lines.join("").contains("Nothing here yet"));
}

#[test]
fn join_shows_what_is_typed_the_error_and_examples() {
    let (lines, _) = draw((80, 24), |f| {
        render_join(
            f,
            "192.168.1.6:78",
            Some("Bad port: 78x"),
            ScreenAnim::still(),
        )
    });
    let text = lines.join("\n");
    assert!(text.contains("JOIN ROOM") && text.contains("ROOM ADDRESS"));
    assert!(
        text.contains("192.168.1.6:78▌"),
        "typed text with a cursor:\n{text}"
    );
    assert!(text.contains("⚠ Bad port: 78x"));
    assert!(text.contains("https://abc.ngrok-free.app") && text.contains("⏎ connect"));
    // A long address keeps its end in view.
    let long = format!("https://{}.example.org:7878", "x".repeat(120));
    let (lines, _) = draw((80, 24), |f| {
        render_join(f, &long, None, ScreenAnim::still())
    });
    assert!(lines.join("").contains("example.org:7878▌"));
}

fn lobby<'a>(players: &'a [LobbyPlayer<'a>]) -> LobbyView<'a> {
    LobbyView {
        connected: true,
        address: "192.168.1.6:7878",
        hosted_port: Some(7878),
        bot_level: "Normal",
        bots: 0,
        players,
        max_players: 12,
        is_host: true,
        round_running: false,
        last_winner: None,
        notice: None,
        renaming: None,
        chat: &[],
        chat_input: None,
    }
}

#[test]
fn the_lobby_shows_players_how_to_join_and_what_happens_next() {
    let alone = [LobbyPlayer {
        name: "Ann",
        wins: 0,
        host: true,
        you: true,
        spectator: false,
    }];
    let three = [
        LobbyPlayer {
            name: "Ann",
            wins: 2,
            host: true,
            you: true,
            spectator: false,
        },
        LobbyPlayer {
            name: "Bo",
            wins: 0,
            host: false,
            you: false,
            spectator: false,
        },
        LobbyPlayer {
            name: "Cy",
            wins: 1,
            host: false,
            you: false,
            spectator: false,
        },
    ];
    let page = |view: &LobbyView| {
        draw((80, 24), |f| render_lobby(f, view, ScreenAnim::still()))
            .0
            .join("\n")
    };

    let text = page(&lobby(&alone));
    assert!(
        text.contains("YOUR ROOM") && text.contains("PLAYERS 1/12"),
        "{text}"
    );
    assert!(text.contains("192.168.1.6:7878") && text.contains("ngrok http 7878"));
    assert!(text.contains("Waiting for players") && text.contains("YOU ARE THE HOST"));
    assert!(text.contains("· open"), "free slots are hinted at");

    let text = page(&LobbyView {
        last_winner: Some("Cy"),
        ..lobby(&three)
    });
    let ann = text.lines().find(|l| l.contains("Ann")).expect("row");
    assert!(
        ann.contains('★') && ann.contains("2 wins") && ann.contains("YOU"),
        "{ann}"
    );
    let bo = text.lines().find(|l| l.contains("Bo")).expect("row");
    assert!(!bo.contains('★') && !bo.contains("YOU"), "{bo}");
    assert!(text.contains("PLAYERS 3/12") && text.contains("Press ⏎ to start"));
    assert!(text.contains("last round: ★ Cy") && text.contains("⏎ start"));
    assert!(text.contains("B Normal bot"), "the host can add a bot");
    assert!(text.contains("T chat") && text.contains("S watch"));

    // Chat sits under the invite panel; a watcher is counted apart and tagged.
    let with_watcher = [
        three[0],
        three[1],
        LobbyPlayer {
            spectator: true,
            ..three[2]
        },
    ];
    let said = [
        (None, "Cy joined"),
        (Some("Bo"), "ready when you are"),
        (Some("Ann"), "gl hf"),
    ];
    let text = page(&LobbyView {
        chat: &said,
        ..lobby(&with_watcher)
    });
    assert!(text.contains("PLAYERS 2/12  +1 watching"), "{text}");
    let cy = text
        .lines()
        .find(|l| l.contains("Cy") && !l.contains("joined"))
        .expect("row");
    assert!(cy.contains("watching") && !cy.contains("wins"), "{cy}");
    assert!(
        text.contains("CHAT") && text.contains("· Cy joined"),
        "{text}"
    );
    assert!(text.contains("Bo: ready when you are") && text.contains("Ann: gl hf"));
    let typing = page(&LobbyView {
        chat: &said,
        chat_input: Some("one more?"),
        ..lobby(&with_watcher)
    });
    assert!(
        typing.contains("SAY") && typing.contains("one more?"),
        "{typing}"
    );
    assert!(typing.contains("⏎ send  Esc cancel"));

    // A guest sees where they are connected and who hosts.
    let guest_players = [
        LobbyPlayer {
            name: "Ann",
            wins: 0,
            host: true,
            you: false,
            spectator: false,
        },
        LobbyPlayer {
            name: "Bo",
            wins: 0,
            host: false,
            you: true,
            spectator: false,
        },
    ];
    let guest = LobbyView {
        hosted_port: None,
        is_host: false,
        address: "https://abc.ngrok-free.app",
        ..lobby(&guest_players)
    };
    let text = page(&guest);
    assert!(
        text.contains("CONNECTED TO") && text.contains("https://abc.ngrok-free.app"),
        "{text}"
    );
    assert!(
        text.contains("Waiting for the host to start") && text.contains("WAITING FOR THE HOST")
    );
    assert!(!text.contains("ngrok http"), "tunnel help is for the host");

    let text = page(&LobbyView {
        round_running: true,
        ..guest
    });
    assert!(text.contains("Round in progress - you join the next one"));
    let text = page(&LobbyView {
        notice: Some("Need at least 2 players"),
        ..lobby(&alone)
    });
    assert!(text.contains("⚠ Need at least 2 players"));
    let text = page(&LobbyView {
        renaming: Some("Duy"),
        ..lobby(&alone)
    });
    assert!(text.contains("NEW NAME") && text.contains("Duy▌") && text.contains("⏎ save"));
    let text = page(&LobbyView {
        connected: false,
        ..guest
    });
    assert!(
        text.contains("Connecting to https://abc.ngrok-free.app") && text.contains("Esc cancel")
    );
}

#[test]
fn a_full_room_fits_and_narrow_terminals_stack_the_panels() {
    let names: Vec<String> = (1..=12).map(|i| format!("Player{i}")).collect();
    let players: Vec<LobbyPlayer> = names
        .iter()
        .enumerate()
        .map(|(i, name)| LobbyPlayer {
            name,
            wins: i as u32,
            host: i == 0,
            you: i == 11,
            spectator: false,
        })
        .collect();
    let (lines, _) = draw((80, 24), |f| {
        render_lobby(f, &lobby(&players), ScreenAnim::still())
    });
    let text = lines.join("\n");
    for name in &names {
        assert!(
            text.contains(name.as_str()),
            "{name} missing from a 24-row lobby:\n{text}"
        );
    }
    assert!(text.contains("PLAYERS 12/12") && text.contains("ngrok http 7878"));

    let (lines, _) = draw((60, 24), |f| {
        render_lobby(f, &lobby(&players[..3]), ScreenAnim::still())
    });
    let text = lines.join("\n");
    let players_row = lines
        .iter()
        .position(|l| l.contains("Player1"))
        .expect("players");
    let invite_row = lines
        .iter()
        .position(|l| l.contains("SAME NETWORK"))
        .expect("invite");
    assert!(
        invite_row > players_row,
        "narrow: the invite panel goes under the players\n{text}"
    );
}

#[test]
fn save_score_shows_the_score_in_block_digits_and_the_name_being_typed() {
    let view = SaveView {
        name: "Duy",
        score: 98_765,
        lines: 120,
        time_secs: 185,
        mode: "Blitz 2:00",
    };
    let (lines, _) = draw((80, 24), |f| {
        render_save_score(f, &view, ScreenAnim::still())
    });
    let text = lines.join("\n");
    assert!(
        text.contains("SAVE SCORE") && text.contains("YOUR NAME") && text.contains("Duy▌"),
        "{text}"
    );
    assert!(
        text.contains("LINES 120") && text.contains("TIME 3:05") && text.contains("Blitz 2:00")
    );
    let blocks = text.chars().filter(|c| "█▀▄".contains(*c)).count();
    assert!(blocks > 60, "five block digits, saw {blocks} cells");
    // No room for block digits: the score is written out instead.
    let (lines, _) = draw((80, 12), |f| {
        render_save_score(f, &view, ScreenAnim::still())
    });
    assert!(lines.join("").contains("98,765"));
}

#[test]
fn pages_fit_any_terminal_and_only_move_on_full() {
    let rows = setting_rows();
    let scores = [ScoreRow {
        name: "Duy",
        score: 10,
        lines: 1,
        time_secs: 1,
        mode: "Endless",
    }];
    let players = [LobbyPlayer {
        name: "Ann",
        wins: 0,
        host: true,
        you: true,
        spectator: false,
    }];
    let view = lobby(&players);
    let save = SaveView {
        name: "",
        score: 5,
        lines: 0,
        time_secs: 0,
        mode: "Endless",
    };
    let all = |size: (u16, u16), anim: ScreenAnim| {
        [
            draw(size, |f| render_settings(f, &rows, 4, false, "", anim)).0,
            draw(size, |f| render_high_scores(f, &scores, anim)).0,
            draw(size, |f| render_join(f, "abc", Some("nope"), anim)).0,
            draw(size, |f| render_lobby(f, &view, anim)).0,
            draw(size, |f| render_save_score(f, &save, anim)).0,
        ]
    };
    for size in [
        (1, 1),
        (10, 3),
        (20, 5),
        (40, 10),
        (60, 20),
        (80, 24),
        (200, 60),
    ] {
        for anim in [ScreenAnim::still(), moving(0.0), moving(0.1), moving(9.0)] {
            for page in all(size, anim) {
                assert_eq!(page.len(), usize::from(size.1), "{size:?}");
            }
        }
    }
    let calm = ScreenAnim {
        level: FxLevel::Calm,
        opened: 0.05,
        moved: 0.01,
    };
    assert_eq!(
        all((80, 24), calm),
        all((80, 24), ScreenAnim::still()),
        "calm pages hold still"
    );
    assert_ne!(
        all((80, 24), moving(0.05)),
        all((80, 24), ScreenAnim::still()),
        "full pages slide in"
    );
    assert_eq!(
        all((80, 24), moving(30.0))[0],
        all((80, 24), ScreenAnim::still())[0]
    );
}

#[test]
fn game_screens_and_overlays_fit_any_terminal() {
    use std::time::Instant;
    use tetris_io::adapters::fx::GameFx;
    use tetris_io::adapters::net::ResultRow;
    use tetris_io::adapters::render::{
        ChatRow, OpponentSlot, RenderContext, ResultsView, VersusView, render_chat_row,
        render_game, render_game_over, render_pause, render_results_overlay, render_versus,
        render_watch,
    };
    use tetris_io::domain::state::GameState;

    let mut state = GameState::new(7);
    state.combo = 9;
    state.last_clear_label = Some("T-Spin Double | Perfect Clear | B2B x3 | Combo x8".to_string());
    let now = Instant::now();
    let mut fx = GameFx::new(FxLevel::Full, 200, now);
    fx.observe(&state, now);
    fx.finish(true, now);
    let ctx = RenderContext {
        time_ms: 61_230,
        time_label: "Time",
        enhanced_input: true,
        ghost: true,
        grid_style: 1,
        key_presses: 10,
        lock_delay_ms: 500,
        mode_label: "VERSUS",
        lines_target: None,
        hide_active: false,
        restart_key: crossterm::event::KeyCode::Char('r'),
    };
    let results = [ResultRow {
        cid: 1,
        name: "Ann".to_string(),
        place: 1,
        wins: 1,
        time_secs: 61.2,
        sent: 12,
        received: 4,
        pieces: 80,
    }];
    let slots = [OpponentSlot {
        name: "Bo",
        matrix: None,
        red_bar: 3,
        playing: false,
        place: 2,
        targeted: true,
        hit: 0.5,
        place_fresh: true,
    }];
    for size in [(1, 1), (8, 4), (30, 10), (46, 22), (80, 24), (160, 50)] {
        draw(size, |f| {
            let rects = render_game(f, &state, ctx);
            fx.draw(f.buffer_mut(), &rects, &state, now);
        });
        draw(size, |f| render_pause(f, &state, ctx, 1));
        draw(size, |f| render_game_over(f, &state, ctx, 2, "GAME OVER"));
        draw(size, |f| {
            let view = VersusView {
                slots: &slots,
                place: 2,
            };
            let rects = render_versus(f, &state, ctx, view);
            fx.draw(f.buffer_mut(), &rects, &state, now);
            render_results_overlay(
                f,
                ResultsView {
                    results: &results,
                    my_cid: 1,
                    selected: 0,
                    items: &["Lobby", "Leave room"],
                },
            );
        });
        // A watcher's view and the chat row never panic either, at any size.
        draw(size, |f| {
            let at = render_watch(f, &slots, true);
            render_chat_row(
                f,
                at,
                ChatRow::Typing("a rather long message that will not fit"),
            );
            render_chat_row(
                f,
                at,
                ChatRow::Said {
                    who: Some("Bo"),
                    text: "gg",
                },
            );
        });
    }
    // Watching: every contestant's board, a header, and why you are not playing.
    let two = [
        OpponentSlot {
            name: "Ann",
            playing: true,
            place: 0,
            targeted: false,
            hit: 0.0,
            place_fresh: false,
            ..slots[0]
        },
        slots[0],
    ];
    let (lines, _) = draw((100, 24), |f| {
        render_watch(f, &two, false);
    });
    let text = lines.join("\n");
    assert!(
        text.contains("WATCHING") && text.contains("1 of 2 still playing"),
        "{text}"
    );
    assert!(
        text.contains("Ann") && text.contains("Bo") && text.contains("2nd"),
        "{text}"
    );
    assert!(text.contains("You joined during this round") && text.contains("T chat"));
    let (lines, _) = draw((100, 24), |f| {
        render_watch(f, &two, true);
    });
    assert!(
        lines
            .join("\n")
            .contains("press S in the lobby to play again")
    );
    // The chat row replaces the bottom row: the newest line, or the field.
    let (lines, _) = draw((80, 24), |f| {
        let at = render_watch(f, &two, true);
        render_chat_row(
            f,
            at,
            ChatRow::Said {
                who: Some("Bo"),
                text: "nice quad",
            },
        );
    });
    assert!(
        lines[23].contains("CHAT") && lines[23].contains("Bo: nice quad"),
        "{}",
        lines[23]
    );
    let (lines, _) = draw((80, 24), |f| {
        let at = render_watch(f, &two, true);
        render_chat_row(
            f,
            at,
            ChatRow::Said {
                who: None,
                text: "Cy joined",
            },
        );
        render_chat_row(f, at, ChatRow::Typing("thx"));
    });
    assert!(
        lines[23].contains("SAY") && lines[23].contains("thx▌") && lines[23].contains("⏎ send"),
        "{}",
        lines[23]
    );
    // The overlays keep their content readable at the standard size.
    let (lines, _) = draw((80, 24), |f| render_pause(f, &state, ctx, 1));
    let text = lines.join("\n");
    assert!(
        text.contains("PAUSED") && text.contains("▸ Menu") && text.contains("1:01.23"),
        "{text}"
    );
    let (lines, _) = draw((80, 24), |f| {
        render_results_overlay(
            f,
            ResultsView {
                results: &results,
                my_cid: 1,
                selected: 1,
                items: &["Lobby", "Leave room"],
            },
        )
    });
    let text = lines.join("\n");
    assert!(
        text.contains("1ST - YOU WIN") && text.contains("▸ Leave room") && text.contains("Ann"),
        "{text}"
    );
}

#[test]
fn practice_shows_the_goal_the_session_and_the_outlined_answer() {
    use rand::SeedableRng;
    use rand::rngs::StdRng;
    use tetris_io::adapters::render::{PracticeView, RenderContext, render_practice};
    use tetris_io::application::practice::{Pack, generate};
    use tetris_io::domain::board::VISIBLE_START_Y;
    use tetris_io::domain::piece::PieceType;

    // A drill whose slot is ready: one T, and the place it ends up.
    let drill = (0..)
        .map(|seed| generate(Pack::TSpinDouble, &mut StdRng::seed_from_u64(seed)))
        .find(|drill| drill.pieces == [PieceType::T])
        .expect("a ready slot");
    let state = drill.state();
    let ctx = RenderContext {
        time_ms: 3_210,
        time_label: "Time",
        enhanced_input: true,
        ghost: true,
        grid_style: 1,
        key_presses: 0,
        lock_delay_ms: 500,
        mode_label: "PRACTICE",
        lines_target: None,
        hide_active: false,
        restart_key: crossterm::event::KeyCode::Char('r'),
    };
    let goal = drill.goal.label();
    let view = PracticeView {
        goal: &goal,
        note: drill.note,
        result: None,
        finesse_fault: false,
        is_finesse: false,
        hold_first: false,
        hint: None,
        solved: 12,
        streak: 5,
        best: 9,
        misses: 3,
    };
    let (lines, _) = draw((80, 24), |f| {
        render_practice(f, &state, ctx, view);
    });
    let text = lines.join("\n");
    for want in [
        "GOAL",
        "T-Spin Double",
        "the slot is ready:",
        "spin the T in",
        "Solved  12",
        "Streak  5",
        "Best    9",
        "Misses  3",
        "0:03.21",
        "PRACTICE",
        "R: Retry  H: Hint  Tab: Skip",
    ] {
        assert!(text.contains(want), "{want} missing:\n{text}");
    }
    assert!(
        !text.contains("PPS") && !text.contains("Finesse"),
        "the live stats make way for the session's numbers"
    );
    assert!(!text.contains('▒'), "no outline until it is asked for");

    // The outline: the four cells of the answer, and nothing else.
    let cells = drill.solution[0].blocks();
    let (lines, buf) = draw((80, 24), |f| {
        let rects = render_practice(
            f,
            &state,
            ctx,
            PracticeView {
                hint: Some(cells),
                ..view
            },
        );
        for (x, y) in cells {
            let at = (
                rects.board.x + x as u16 * 2,
                rects.board.y + (y as usize - VISIBLE_START_Y) as u16,
            );
            assert_eq!(f.buffer_mut()[at].symbol(), "▒", "cell {x},{y}");
        }
    });
    let outlined = buf.content().iter().filter(|c| c.symbol() == "▒").count();
    assert_eq!(outlined, 8, "four cells, two columns each");
    let text = lines.join("\n");
    assert!(text.contains("it goes where") && text.contains("the outline is"));

    // A result, or the advice to hold, takes the place of the note.
    for (changed, words) in [
        (
            PracticeView {
                result: Some(true),
                ..view
            },
            ["✓ SOLVED", "next one coming"],
        ),
        (
            PracticeView {
                result: Some(false),
                ..view
            },
            ["✗ MISSED", "same one again"],
        ),
        (
            PracticeView {
                hold_first: true,
                ..view
            },
            ["hold first", "the other piece"],
        ),
    ] {
        let (lines, _) = draw((80, 24), |f| {
            render_practice(f, &state, ctx, changed);
        });
        let text = lines.join("\n");
        assert!(text.contains(words[0]) && text.contains(words[1]), "{text}");
        assert!(!text.contains("the slot is ready:"));
    }
    // No size makes it panic.
    for size in [(1, 1), (8, 4), (30, 10), (46, 22), (80, 24), (160, 50)] {
        draw(size, |f| {
            render_practice(
                f,
                &state,
                ctx,
                PracticeView {
                    hint: Some(cells),
                    ..view
                },
            );
        });
    }
}

#[test]
fn practice_browser_shows_search_categories_and_details_and_never_panics() {
    use tetris_io::adapters::screens::{PracticeMenuView, PracticeRow, render_practice_menu};
    use tetris_io::application::practice::{CATALOG, filter_catalog};

    let make_rows = |q: &str| -> Vec<PracticeRow<'static>> {
        filter_catalog(q)
            .into_iter()
            .map(|info| PracticeRow {
                category: info.category.label(),
                label: info.label,
                goal_tag: info.goal_tag,
                forms_tag: info.pack.form_summary(),
                blurb: info.blurb,
            })
            .collect()
    };

    let all = make_rows("");
    let (lines, _) = draw((90, 28), |f| {
        render_practice_menu(
            f,
            &PracticeMenuView {
                query: "",
                rows: &all,
                total: CATALOG.len(),
                selected: 0,
            },
            ScreenAnim::still(),
        );
    });
    let text = lines.join("\n");
    assert!(
        text.contains("PRACTICE") && text.contains("SEARCH"),
        "{text}"
    );
    assert!(text.contains("OPENERS") && text.contains("TKI"), "{text}");
    assert!(text.contains("60/60"), "{text}");

    let filtered = make_rows("stsd");
    let (lines, _) = draw((90, 28), |f| {
        render_practice_menu(
            f,
            &PracticeMenuView {
                query: "stsd",
                rows: &filtered,
                total: CATALOG.len(),
                selected: 0,
            },
            ScreenAnim::still(),
        );
    });
    let text = lines.join("\n");
    assert!(
        text.contains("stsd") && text.contains("STSD") && text.contains("METHODS"),
        "{text}"
    );

    let none = make_rows("zzznomatch");
    let (lines, _) = draw((90, 28), |f| {
        render_practice_menu(
            f,
            &PracticeMenuView {
                query: "zzznomatch",
                rows: &none,
                total: CATALOG.len(),
                selected: 0,
            },
            ScreenAnim::still(),
        );
    });
    assert!(lines.join("\n").contains("No drills match"));

    for size in [(1, 1), (8, 4), (30, 10), (46, 22), (80, 24), (160, 50)] {
        draw(size, |f| {
            render_practice_menu(
                f,
                &PracticeMenuView {
                    query: "dt",
                    rows: &all,
                    total: CATALOG.len(),
                    selected: 5,
                },
                ScreenAnim::still(),
            );
        });
    }
}
