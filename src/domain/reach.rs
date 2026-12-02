//! Where the piece in play can come to rest.
//!
//! A search over everything a player can do with it: shift, turn either way
//! (with the kicks the rules allow) and let it fall a row. Half turns are left
//! out, so whatever is found here can be played without a 180° key.

use std::collections::VecDeque;

use super::board::BOARD_WIDTH;
use super::command::Command;
use super::events::Event;
use super::piece::Piece;
use super::rules::{RotationDir, RulesConfig, can_place, offset_piece, rotate_with_kicks, step};
use super::state::GameState;

/// One way to bring the piece in play to rest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Route {
    /// The piece where it rests.
    pub piece: Piece,
    /// The last move was a turn, which is what makes a T-spin count.
    pub by_turn: bool,
    /// The moves from where the piece is now. It is locked by a hard drop
    /// after them, which does not move it.
    pub commands: Vec<Command>,
}

const MOVES: [Command; 5] = [
    Command::MoveLeft,
    Command::MoveRight,
    Command::SoftDrop,
    Command::RotateLeft,
    Command::RotateRight,
];
const X_SHIFT: i32 = 3;
const Y_SHIFT: i32 = 3;
const X_SPAN: usize = BOARD_WIDTH + 6;
const Y_SPAN: usize = super::board::BOARD_HEIGHT + 6;

fn slot(piece: Piece, by_turn: bool) -> Option<usize> {
    let x = usize::try_from(piece.x + X_SHIFT)
        .ok()
        .filter(|x| *x < X_SPAN)?;
    let y = usize::try_from(piece.y + Y_SHIFT)
        .ok()
        .filter(|y| *y < Y_SPAN)?;
    Some(((usize::from(piece.rotation.0 % 4) * Y_SPAN + y) * X_SPAN + x) * 2 + usize::from(by_turn))
}

/// Every resting place of the piece in play, each with the shortest way there.
/// A place that can be reached both by a turn and without one is listed twice.
pub fn routes(state: &GameState) -> Vec<Route> {
    if state.game_over || state.out_of_pieces || !can_place(&state.board, state.active) {
        return Vec::new();
    }
    let board = &state.board;
    // For each pose: the pose it was reached from and the move that did it.
    let mut from: Vec<Option<(usize, Command)>> = vec![None; 4 * Y_SPAN * X_SPAN * 2];
    let mut seen = vec![false; from.len()];
    let mut poses: Vec<(Piece, bool)> = Vec::new();
    let mut index_of = vec![usize::MAX; from.len()];
    let mut queue = VecDeque::new();
    let Some(start) = slot(state.active, false) else {
        return Vec::new();
    };
    seen[start] = true;
    index_of[start] = 0;
    poses.push((state.active, false));
    queue.push_back(start);
    let mut found = Vec::new();
    while let Some(at) = queue.pop_front() {
        let (piece, by_turn) = poses[index_of[at]];
        if !can_place(board, offset_piece(piece, 0, 1)) {
            let mut commands = Vec::new();
            let mut step_back = at;
            while let Some((before, command)) = from[step_back] {
                commands.push(command);
                step_back = before;
            }
            commands.reverse();
            found.push(Route {
                piece,
                by_turn,
                commands,
            });
        }
        for command in MOVES {
            let moved = match command {
                Command::MoveLeft => Some(offset_piece(piece, -1, 0)),
                Command::MoveRight => Some(offset_piece(piece, 1, 0)),
                Command::SoftDrop => Some(offset_piece(piece, 0, 1)),
                Command::RotateLeft => rotate_with_kicks(board, piece, RotationDir::Ccw),
                _ => rotate_with_kicks(board, piece, RotationDir::Cw),
            };
            let turned = matches!(command, Command::RotateLeft | Command::RotateRight);
            let Some(next) = moved.filter(|next| turned || can_place(board, *next)) else {
                continue;
            };
            let Some(to) = slot(next, turned) else {
                continue;
            };
            if !seen[to] {
                seen[to] = true;
                from[to] = Some((at, command));
                index_of[to] = poses.len();
                poses.push((next, turned));
                queue.push_back(to);
            }
        }
    }
    found
}

/// Rules under which a [`Route`] plays back exactly: a soft drop is one row,
/// and nothing falls or locks by itself.
const PLAYBACK: RulesConfig = RulesConfig {
    gravity_ms: u64::MAX,
    soft_drop_factor: 1,
    lock_delay_ms: u64::MAX,
    lock_reset_limit: 1,
};

/// Plays a route through the real rules and locks the piece.
pub fn play(state: &mut GameState, route: &Route) -> Vec<Event> {
    let mut commands = route.commands.clone();
    commands.push(Command::HardDrop);
    step(state, PLAYBACK, 0, &commands, false)
}
