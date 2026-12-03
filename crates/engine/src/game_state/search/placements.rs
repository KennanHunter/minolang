use crate::board::{ActivePieceState, Board, ReadBoard};
use crate::piece::Piece;
use crate::rotation::Orientation;
use crate::scoring::LastAction;
use std::collections::HashSet;

/// A reachable terminal placement together with the action that produced the state we
/// hard-dropped from. `last_action == Rotate` is the only value that can trigger spin
/// classification; any other value guarantees no spin.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Placement {
    pub state: ActivePieceState,
    pub last_action: LastAction,
}

/// Enumerate every distinct piece placement reachable from the spawn position, tagged
/// with the `LastAction` that led to the pre-hard-drop state. The same terminal state
/// reached via `Rotate` and via `Drop` is emitted twice because the two produce different
/// scoring (spin vs no spin).
pub fn legal_placements_with_action(board: &Board, piece: Piece) -> Vec<Placement> {
    let start = ActivePieceState {
        piece,
        orientation: Orientation::North,
        x: board.width() as i32 / 2 - 1,
        y: board.height() as i32 - 4,
    };

    let mut visited: HashSet<(ActivePieceState, LastAction)> = HashSet::new();
    let mut placements: HashSet<Placement> = HashSet::new();
    let mut stack: Vec<(ActivePieceState, LastAction)> = vec![(start, LastAction::Spawn)];

    while let Some((state, last_action)) = stack.pop() {
        if !visited.insert((state, last_action)) {
            continue;
        }

        placements.insert(Placement {
            state: state.hard_drop(board),
            last_action,
        });

        if let Some(next) = state.try_shift(board, -1) {
            stack.push((next, LastAction::Shift));
        }
        if let Some(next) = state.try_shift(board, 1) {
            stack.push((next, LastAction::Shift));
        }
        if let Some(next) = state.try_rotate(board, state.orientation.clockwise()) {
            stack.push((next, LastAction::Rotate));
        }
        if let Some(next) = state.try_rotate(board, state.orientation.counter_clockwise()) {
            stack.push((next, LastAction::Rotate));
        }
        if let Some(next) = state.try_soft_drop(board) {
            stack.push((next, LastAction::Drop));
        }
    }

    let mut sorted: Vec<Placement> = placements.into_iter().collect();
    sorted.sort_by(|a, b| {
        i32::cmp(&a.state.y, &b.state.y)
            .then_with(|| i32::cmp(&a.state.x, &b.state.x))
            .then_with(|| {
                usize::cmp(
                    &(a.state.orientation as usize),
                    &(b.state.orientation as usize),
                )
            })
            .then_with(|| usize::cmp(&(a.last_action as usize), &(b.last_action as usize)))
    });

    sorted
}

/// Enumerate every distinct piece placement reachable from the spawn position by any
/// combination of shifts, rotations, and soft/hard drops. The returned placements are
/// unique by (position, orientation) — callers that need to distinguish spin-producing
/// paths from non-spin paths should use `legal_placements_with_action`.
pub fn legal_placements(board: &Board, piece: Piece) -> Vec<ActivePieceState> {
    let mut seen: HashSet<ActivePieceState> = HashSet::new();
    let mut result: Vec<ActivePieceState> = Vec::new();
    for p in legal_placements_with_action(board, piece) {
        if seen.insert(p.state) {
            result.push(p.state);
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_board_has_placements() {
        let board = Board::new(10, 24);
        let placements = legal_placements(&board, Piece::T);
        assert!(!placements.is_empty());
    }

    #[test]
    fn placements_with_action_include_rotate_paths() {
        let board = Board::new(10, 24);
        let placements = legal_placements_with_action(&board, Piece::T);
        // Every terminal state must be reachable — trivially — via a Spawn-only path if it's
        // at the spawn column, but we care that at least some placements are marked Rotate.
        assert!(
            placements
                .iter()
                .any(|p| p.last_action == LastAction::Rotate)
        );
    }
}
