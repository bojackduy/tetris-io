//! Practice drills: every drill handed out can be solved, by the technique it
//! is for, and a session keeps honest count.

use std::collections::VecDeque;

use rand::SeedableRng;
use rand::rngs::StdRng;
use tetris_io::application::practice::{
    CATALOG, Category, Drill, Goal, Hint, MISSED_PAUSE_MS, MISSES_BEFORE_HINT, Pack, Phase,
    PracticeRun, SOLVED_PAUSE_MS, Verdict, filter_catalog, generate, judge, judge_step,
};
use tetris_io::domain::board::{BOARD_HEIGHT, Board};
use tetris_io::domain::command::Command;
use tetris_io::domain::events::Event;
use tetris_io::domain::piece::{Piece, PieceType};
use tetris_io::domain::reach::{Route, play, routes};
use tetris_io::domain::rules::{RulesConfig, step};
use tetris_io::domain::state::{GameState, Spin};

const DRILLS_PER_PACK: u64 = 250;

fn drills(pack: Pack) -> impl Iterator<Item = Drill> {
    (0..DRILLS_PER_PACK).map(move |seed| generate(pack, &mut StdRng::seed_from_u64(seed)))
}

fn cells(piece: Piece) -> [(i32, i32); 4] {
    let mut cells = piece.blocks();
    cells.sort_unstable();
    cells
}

fn route_to(state: &GameState, piece: Piece) -> Option<Route> {
    routes(state)
        .into_iter()
        .find(|route| route.piece.kind == piece.kind && cells(route.piece) == cells(piece))
}

/// Plays a drill's own solution the way a player would: holding whenever the
/// piece in play is not the one the next step needs. Returns the verdict
/// after each placement.
fn play_solution(drill: &Drill) -> Vec<Verdict> {
    let mut state = drill.state();
    let mut verdicts = Vec::new();
    let mut progress = 0;
    for planned in &drill.solution {
        if state.active.kind != planned.kind {
            step(&mut state, PLAIN, 0, &[Command::Hold], false);
        }
        assert_eq!(
            state.active.kind, planned.kind,
            "the hold brings the planned piece into play: {drill:?}"
        );
        let route = route_to(&state, *planned)
            .unwrap_or_else(|| panic!("the planned place can be reached: {drill:?}"));
        play(&mut state, &route);
        verdicts.push(judge_step(
            drill.goal,
            &drill.solution,
            &state,
            &mut progress,
        ));
    }
    verdicts
}

const PLAIN: RulesConfig = RulesConfig {
    gravity_ms: 1000,
    soft_drop_factor: 20,
    lock_delay_ms: 500,
    lock_reset_limit: 0,
};

fn has_full_row(board: &Board) -> bool {
    board
        .cells()
        .iter()
        .any(|row| row.iter().all(Option::is_some))
}

const PROCEDURAL_PACKS: [Pack; 5] = [
    Pack::TSpinDouble,
    Pack::TSpinTriple,
    Pack::Kicks,
    Pack::PerfectClear,
    Pack::FourWide,
];

#[test]
fn every_drill_in_every_catalog_pack_solves_cleanly() {
    for info in CATALOG {
        let count = if PROCEDURAL_PACKS.contains(&info.pack) {
            80
        } else {
            10
        };
        for seed in 0..count {
            let drill = generate(info.pack, &mut StdRng::seed_from_u64(seed));
            assert!(
                !matches!(drill.pack, Pack::Mixed | Pack::PracticalOpeners),
                "a drill knows its real pack"
            );
            assert!(!drill.pieces.is_empty() && drill.pieces.len() == drill.solution.len());
            assert!(!has_full_row(&drill.board), "no row starts full: {drill:?}");
            if let Some(top) =
                (0..BOARD_HEIGHT).find(|y| drill.board.cells()[*y].iter().any(Option::is_some))
            {
                assert!(top >= 6, "room above the field for the piece: {drill:?}");
            }
            let verdicts = play_solution(&drill);
            let (last, earlier) = verdicts.split_last().expect("placements");
            assert_eq!(
                *last,
                Verdict::Solved,
                "{:?} seed={seed}: {drill:?}",
                info.pack
            );
            assert!(
                earlier.iter().all(|verdict| *verdict == Verdict::Open),
                "{:?} seed={seed}: {verdicts:?}",
                info.pack
            );
        }
    }
}

#[test]
fn every_procedural_pack_makes_many_different_drills_and_catalog_covers_all_categories() {
    for pack in PROCEDURAL_PACKS {
        let mut seen: Vec<String> = drills(pack)
            .map(|drill| format!("{:?}{:?}", drill.board.cells(), drill.pieces))
            .collect();
        seen.sort();
        seen.dedup();
        assert!(
            seen.len() as u64 >= DRILLS_PER_PACK * 9 / 10,
            "{pack:?}: {} different drills of {DRILLS_PER_PACK}",
            seen.len()
        );
    }
    // Every category has entries and search finds by label, category or keyword.
    for cat in Category::ALL {
        let hits = filter_catalog(cat.label());
        assert!(!hits.is_empty(), "empty category {cat:?}");
    }
    assert!(filter_catalog("tki").iter().any(|i| i.pack == Pack::Tki));
    assert!(filter_catalog("stsd").iter().any(|i| i.pack == Pack::Stsd));
    assert!(filter_catalog("finesse").len() >= 2);
    assert!(filter_catalog("zzznomatch").is_empty());

    // Mixed draws from many packs across all categories.
    let mut mixed_cats: Vec<Category> = drills(Pack::Mixed)
        .map(|drill| drill.pack.category())
        .collect();
    mixed_cats.sort_by_key(|c| *c as u8);
    mixed_cats.dedup();
    assert_eq!(mixed_cats.len(), Category::ALL.len());
}

/// Every game that can follow from `state` by playing its pieces in any way
/// the hold allows, one placement deep.
fn after_one_placement(state: &GameState) -> Vec<GameState> {
    let mut starts = vec![state.clone()];
    let mut held = state.clone();
    if step(&mut held, PLAIN, 0, &[Command::Hold], false).contains(&Event::Held) {
        starts.push(held);
    }
    let mut out = Vec::new();
    for start in starts {
        for route in routes(&start) {
            let mut after = start.clone();
            play(&mut after, &route);
            out.push(after);
        }
    }
    out
}

#[test]
fn a_t_spin_drill_needs_the_spin_and_its_roof() {
    for (pack, lines) in [(Pack::TSpinDouble, 2), (Pack::TSpinTriple, 3)] {
        let mut with_roof_to_build = 0;
        for drill in drills(pack) {
            assert_eq!(drill.goal, Goal::TSpin { lines }, "{drill:?}");
            assert_eq!(
                *drill
                    .pieces
                    .iter()
                    .max_by_key(|p| **p == PieceType::T)
                    .unwrap(),
                PieceType::T
            );
            // Placing the T without a last turn never does it.
            let t_only = GameState::scripted(drill.board.clone(), &[PieceType::T], None);
            for route in routes(&t_only) {
                let mut after = t_only.clone();
                play(&mut after, &route);
                let lock = after.last_lock.as_ref().expect("locked");
                let spun = lock.spin == Spin::Full && lock.cleared_rows.len() == usize::from(lines);
                if drill.pieces.len() == 1 {
                    assert!(!spun || route.by_turn, "solved without a turn: {drill:?}");
                } else {
                    assert!(!spun, "the roof piece is not needed: {drill:?}");
                }
            }
            with_roof_to_build += u64::from(drill.pieces.len() == 2);
        }
        assert!(
            (DRILLS_PER_PACK / 5..DRILLS_PER_PACK * 4 / 5).contains(&with_roof_to_build),
            "{pack:?}: both kinds of drill come up ({with_roof_to_build} with a roof to build)"
        );
    }
}

#[test]
fn a_kick_drill_is_only_solved_by_turning_the_piece_in() {
    let mut kinds = Vec::new();
    for drill in drills(Pack::Kicks) {
        let Goal::Clear { lines } = drill.goal else {
            panic!("{drill:?}");
        };
        assert_eq!(drill.pieces.len(), 1);
        kinds.push(drill.pieces[0]);
        let start = drill.state();
        let mut solved = 0;
        for route in routes(&start) {
            let mut after = start.clone();
            play(&mut after, &route);
            if judge(drill.goal, &after) == Verdict::Solved {
                solved += 1;
                assert!(route.by_turn, "solved by dropping or sliding: {drill:?}");
                assert_eq!(cells(route.piece), cells(drill.solution[0]), "one answer");
                assert!(after.last_lock.as_ref().unwrap().cleared_rows.len() >= usize::from(lines));
            }
        }
        assert!(solved >= 1, "{drill:?}");
    }
    kinds.sort_by_key(|kind| kind.index());
    kinds.dedup();
    assert_eq!(
        kinds,
        [
            PieceType::I,
            PieceType::S,
            PieceType::Z,
            PieceType::J,
            PieceType::L
        ],
        "every piece but O and T gets kick drills"
    );
}

#[test]
fn a_perfect_clear_drill_uses_every_piece_and_empties_the_field() {
    for drill in drills(Pack::PerfectClear) {
        assert_eq!(drill.goal, Goal::PerfectClear);
        assert!((2..=4).contains(&drill.pieces.len()), "{drill:?}");
        let gaps = drill
            .board
            .cells()
            .iter()
            .filter(|row| row.iter().any(Option::is_some))
            .map(|row| row.iter().filter(|cell| cell.is_none()).count())
            .sum::<usize>();
        assert_eq!(
            gaps,
            drill.pieces.len() * 4,
            "the pieces fit exactly: {drill:?}"
        );
    }
}

#[test]
fn a_four_wide_drill_breaks_on_the_first_piece_that_clears_nothing() {
    for drill in drills(Pack::FourWide).take(60) {
        let Goal::Combo { clears } = drill.goal else {
            panic!("{drill:?}");
        };
        assert_eq!(usize::from(clears), drill.pieces.len());
        // Whatever the first placement, it either clears a line or loses.
        for after in after_one_placement(&drill.state()) {
            let cleared = after.last_lock.as_ref().unwrap().cleared_rows.len();
            let verdict = judge(drill.goal, &after);
            assert_eq!(verdict == Verdict::Missed, cleared == 0, "{drill:?}");
        }
    }
}

#[test]
fn judging_follows_the_goal() {
    let drill = drills(Pack::TSpinDouble)
        .find(|drill| drill.pieces == [PieceType::T])
        .expect("a ready slot");
    // Nothing placed yet: still open.
    assert_eq!(judge(drill.goal, &drill.state()), Verdict::Open);
    // A T dropped anywhere but into the spin is a miss: there is no other T.
    let start = drill.state();
    let mut outcomes = VecDeque::new();
    for route in routes(&start) {
        let mut after = start.clone();
        play(&mut after, &route);
        outcomes.push_back(judge(drill.goal, &after));
    }
    assert!(outcomes.contains(&Verdict::Solved) && outcomes.contains(&Verdict::Missed));
    assert!(!outcomes.contains(&Verdict::Open), "one piece, one verdict");
}

#[test]
fn a_set_position_deals_only_its_pieces_and_the_hold_gives_the_last_one_back() {
    let mut state = GameState::scripted(Board::new(), &[PieceType::I, PieceType::O], None);
    assert!(
        state.scripted && state.queue.len() == 1,
        "nothing is dealt after them"
    );
    // Hold the I, play the O: the I comes back by itself, and then it is over.
    step(&mut state, PLAIN, 0, &[Command::Hold], false);
    assert_eq!(
        (state.active.kind, state.hold),
        (PieceType::O, Some(PieceType::I))
    );
    step(&mut state, PLAIN, 0, &[Command::HardDrop], false);
    assert_eq!((state.active.kind, state.hold), (PieceType::I, None));
    assert!(!state.out_of_pieces);
    // The last piece has nothing to swap with.
    assert!(!step(&mut state, PLAIN, 0, &[Command::Hold], false).contains(&Event::Held));
    step(&mut state, PLAIN, 0, &[Command::HardDrop], false);
    assert!(state.out_of_pieces && !state.game_over);
    // And nothing moves any more.
    assert!(step(&mut state, PLAIN, 1000, &[Command::HardDrop], false).is_empty());
}

#[test]
fn routes_play_back_through_the_real_rules_to_where_they_say() {
    for drill in drills(Pack::Mixed).take(40) {
        let start = drill.state();
        let all = routes(&start);
        assert!(!all.is_empty());
        for route in &all {
            let mut after = start.clone();
            play(&mut after, route);
            let lock = after.last_lock.as_ref().expect("the route ends in a lock");
            let mut locked = lock.cells;
            locked.sort_unstable();
            assert_eq!(locked, cells(route.piece), "{route:?}");
            assert_eq!(lock.drop_rows, 0, "the piece was already at rest");
            assert!(
                !route.commands.contains(&Command::Rotate180),
                "playable without a 180 key"
            );
        }
    }
}

/// A session driven like the game drives it.
struct Session {
    run: PracticeRun,
    state: GameState,
    now_ms: u64,
}

impl Session {
    fn new(pack: Pack, seed: u64) -> Self {
        let (run, state) = PracticeRun::new(pack, seed);
        Self {
            run,
            state,
            now_ms: 0,
        }
    }

    fn place(&mut self, piece: Piece) -> Option<Verdict> {
        if self.state.active.kind != piece.kind {
            step(&mut self.state, PLAIN, 0, &[Command::Hold], false);
        }
        let route = route_to(&self.state, piece).expect("reachable");
        play(&mut self.state, &route);
        self.now_ms += 400;
        self.run.observe(&self.state, self.now_ms)
    }

    fn solve(&mut self) {
        let solution = self.run.drill.solution.clone();
        let (last, earlier) = solution.split_last().unwrap();
        for piece in earlier {
            assert_eq!(self.place(*piece), None);
        }
        assert_eq!(self.place(*last), Some(Verdict::Solved));
    }

    /// Drops the pieces straight down until the attempt is decided.
    fn miss(&mut self) {
        loop {
            step(&mut self.state, PLAIN, 0, &[Command::HardDrop], false);
            self.now_ms += 400;
            match self.run.observe(&self.state, self.now_ms) {
                Some(Verdict::Missed) => return,
                Some(other) => panic!("dropping blindly gave {other:?}"),
                None => {}
            }
        }
    }

    fn wait(&mut self, ms: u64) -> bool {
        self.now_ms += ms;
        self.run.advance(&mut self.state, self.now_ms)
    }
}

#[test]
fn a_session_moves_on_after_a_solve_and_repeats_a_miss() {
    let mut s = Session::new(Pack::TSpinDouble, 5);
    let first = format!("{:?}", s.run.drill.board.cells());
    s.solve();
    assert!(matches!(s.run.phase, Phase::Solved { .. }));
    assert_eq!((s.run.solved, s.run.streak, s.run.misses), (1, 1, 0));
    // The solved field stays up for a moment, then a new drill is dealt.
    assert!(!s.wait(SOLVED_PAUSE_MS - 1));
    assert!(s.wait(1));
    assert_eq!(s.run.phase, Phase::Playing);
    let second = format!("{:?}", s.run.drill.board.cells());
    assert_ne!(first, second);
    assert_eq!(s.run.clock_ms(s.now_ms), 0, "the clock is the new drill's");

    // A miss breaks the streak and brings the same drill back.
    s.miss();
    assert!(matches!(s.run.phase, Phase::Missed { .. }));
    assert_eq!((s.run.solved, s.run.streak, s.run.misses), (1, 0, 1));
    assert!(s.state.out_of_pieces || s.state.active.kind != PieceType::T);
    assert!(!s.wait(MISSED_PAUSE_MS - 1));
    assert!(s.wait(1));
    assert_eq!(format!("{:?}", s.run.drill.board.cells()), second);
    assert_eq!(
        format!("{:?}", s.state.board.cells()),
        second,
        "the field is reset"
    );
    assert!(
        s.run.clock_ms(s.now_ms) >= MISSED_PAUSE_MS,
        "the clock kept running"
    );
    // Solved at the second attempt: it counts, but not towards the streak.
    s.solve();
    assert_eq!((s.run.solved, s.run.streak, s.run.best_streak), (2, 0, 1));
}

#[test]
fn the_solution_shows_after_two_misses_and_follows_the_player() {
    // A drill with a roof to build, dealt in the order it is played.
    let mut seed = 0;
    let mut s = loop {
        let s = Session::new(Pack::TSpinTriple, seed);
        let drill = &s.run.drill;
        if drill.pieces.len() == 2 && drill.pieces[1] == PieceType::T {
            break s;
        }
        seed += 1;
    };
    assert_eq!(s.run.hint(&s.state), None, "no help before it is needed");
    for _ in 0..MISSES_BEFORE_HINT {
        s.miss();
        assert_eq!(s.run.hint(&s.state), None, "nor while a result is up");
        assert!(s.wait(MISSED_PAUSE_MS));
    }
    let solution = s.run.drill.solution.clone();
    assert_eq!(
        s.run.hint(&s.state),
        Some(Hint::Place(solution[0].blocks()))
    );
    // With the other piece in play, the help is to hold.
    step(&mut s.state, PLAIN, 0, &[Command::Hold], false);
    assert_eq!(s.run.hint(&s.state), Some(Hint::Hold));
    step(&mut s.state, PLAIN, 0, &[Command::HardDrop], false);
    // Off the solution, there is nothing left to show.
    s.now_ms += 100;
    s.run.observe(&s.state, s.now_ms);
    assert_eq!(s.run.hint(&s.state), None);

    // Following it shows each step in turn.
    let mut s2 = Session::new(Pack::TSpinTriple, seed);
    for _ in 0..MISSES_BEFORE_HINT {
        s2.miss();
        s2.wait(MISSED_PAUSE_MS);
    }
    assert_eq!(s2.place(solution[0]), None);
    assert_eq!(
        s2.run.hint(&s2.state),
        Some(Hint::Place(solution[1].blocks()))
    );
    assert_eq!(s2.place(solution[1]), Some(Verdict::Solved));
}

#[test]
fn hint_can_be_toggled_off_after_auto_appearing_on_misses() {
    let mut s = Session::new(Pack::TSpinDouble, 5);
    assert_eq!(s.run.hint(&s.state), None);
    for _ in 0..MISSES_BEFORE_HINT {
        s.miss();
        assert!(s.wait(MISSED_PAUSE_MS));
    }
    assert!(s.run.hint(&s.state).is_some(), "auto-shown after misses");
    // Pressing H must turn it off even after reaching the miss threshold.
    s.run.toggle_hint();
    assert_eq!(s.run.hint(&s.state), None, "H turns auto-hint off");
    // Missing again or retrying keeps it off until the player toggles it back on.
    s.run.retry(&mut s.state, s.now_ms);
    assert_eq!(s.run.hint(&s.state), None, "stays off across retries");
    s.run.toggle_hint();
    assert!(s.run.hint(&s.state).is_some(), "H turns it back on");
}

#[test]
fn retrying_counts_as_a_miss_and_skipping_deals_another() {
    let mut s = Session::new(Pack::PerfectClear, 9);
    let board = format!("{:?}", s.run.drill.board.cells());
    step(&mut s.state, PLAIN, 0, &[Command::HardDrop], false);
    s.run.observe(&s.state, 100);
    s.run.retry(&mut s.state, 200);
    assert_eq!(
        (s.run.misses, s.run.misses_here, s.run.phase),
        (1, 1, Phase::Playing)
    );
    assert_eq!(
        format!("{:?}", s.state.board.cells()),
        board,
        "the same drill, untouched"
    );
    assert_eq!(s.state.pieces_placed, 0);
    s.run.skip(&mut s.state, 300);
    assert_ne!(format!("{:?}", s.state.board.cells()), board);
    assert_eq!((s.run.misses_here, s.run.solved, s.run.streak), (0, 0, 0));
    assert_eq!(s.run.clock_ms(300), 0);
    // A streak survives being skipped past a solved drill, not past an open one.
    s.solve();
    s.run.skip(&mut s.state, s.now_ms);
    assert_eq!(s.run.streak, 1);
    s.run.skip(&mut s.state, s.now_ms);
    assert_eq!(s.run.streak, 0);
}

#[test]
fn locking_the_last_scripted_piece_by_lock_delay_or_cap_does_not_hang() {
    // Reproducer: when the final piece of a scripted drill locks via lock delay
    // with remaining frame time (dt_ms > lock_delay remaining), step() must
    // stop immediately once out_of_pieces becomes true instead of looping.
    let mut state = GameState::scripted(Board::new(), &[PieceType::T], None);
    let instant_sd = RulesConfig {
        soft_drop_factor: 0,
        ..PLAIN
    };
    // Drop to floor without locking, then let lock delay expire with leftover dt.
    step(&mut state, instant_sd, 10, &[Command::SoftDrop], true);
    let events = step(&mut state, PLAIN, 600, &[], false);
    assert!(state.out_of_pieces);
    assert_eq!(
        events.iter().filter(|e| matches!(e, Event::Locked)).count(),
        1
    );

    // Same for the 20s piece force-lock cap when airborne.
    let mut state2 = GameState::scripted(Board::new(), &[PieceType::T], None);
    let events2 = step(&mut state2, PLAIN, 25_000, &[], false);
    assert!(state2.out_of_pieces);
    assert_eq!(
        events2
            .iter()
            .filter(|e| matches!(e, Event::Locked))
            .count(),
        1
    );
}
