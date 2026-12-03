use super::placements::Placement;
use crate::board::{ActivePieceState, Board, ReadBoard};
use crate::events::MovementEvent;
use crate::piece::Piece;
use crate::rotation::Orientation;
use crate::scoring::LastAction;
use std::collections::{HashMap, VecDeque};

/// Shortest sequence of `MovementEvent`s that, starting from the standard spawn state
/// for `piece`, brings the piece to the target `Placement` and hard-drops it. The
/// returned sequence always ends with `MovementEvent::HardDrop`.
///
/// The final pre-`HardDrop` action must match `target.last_action` — this preserves
/// spin classification when the target represents a T-Spin or all-spin placement.
///
/// Returns `None` if no such path exists. Callers replaying a score-tree route with
/// hold branching are responsible for prepending `MovementEvent::SwapHold` themselves.
pub fn shortest_path_to(
    board: &Board,
    piece: Piece,
    target: Placement,
) -> Option<Vec<MovementEvent>> {
    let start = ActivePieceState {
        piece,
        orientation: Orientation::North,
        x: board.width() as i32 / 2 - 1,
        y: board.height() as i32 - 4,
    };
    let start_key = (start, LastAction::Spawn);

    // Parent map: child -> (parent, event that produced child). Root has no entry.
    let mut parent: HashMap<
        (ActivePieceState, LastAction),
        ((ActivePieceState, LastAction), MovementEvent),
    > = HashMap::new();
    let mut bfs: VecDeque<(ActivePieceState, LastAction)> = VecDeque::new();
    bfs.push_back(start_key);

    // The spawn state itself may be the pre-drop for the target if the target's
    // last_action is `Spawn` and its state equals `start.hard_drop(board)`. Check
    // as we pop.
    let mut found: Option<(ActivePieceState, LastAction)> = None;

    while let Some(node) = bfs.pop_front() {
        let (state, last_action) = node;
        if state.hard_drop(board) == target.state && last_action == target.last_action {
            found = Some(node);
            break;
        }

        // Enumerate successor primitives in a fixed order. BFS treats them all as
        // equal-cost, so any tie-breaking is deterministic on iteration order.
        let successors: [(Option<ActivePieceState>, LastAction, MovementEvent); 5] = [
            (
                state.try_shift(board, -1),
                LastAction::Shift,
                MovementEvent::Left,
            ),
            (
                state.try_shift(board, 1),
                LastAction::Shift,
                MovementEvent::Right,
            ),
            (
                state.try_rotate(board, state.orientation.clockwise()),
                LastAction::Rotate,
                MovementEvent::Clockwise,
            ),
            (
                state.try_rotate(board, state.orientation.counter_clockwise()),
                LastAction::Rotate,
                MovementEvent::Counterclockwise,
            ),
            (
                state.try_soft_drop(board),
                LastAction::Drop,
                MovementEvent::SoftDrop,
            ),
        ];

        for (next_state, next_action, ev) in successors {
            let Some(ns) = next_state else { continue };
            let child_key = (ns, next_action);
            if child_key == start_key {
                continue;
            }
            if parent.contains_key(&child_key) {
                continue;
            }
            parent.insert(child_key, (node, ev));
            bfs.push_back(child_key);
        }
    }

    let found = found?;

    // Reconstruct events by walking parent pointers back to the root.
    let mut events: Vec<MovementEvent> = Vec::new();
    let mut cursor = found;
    while let Some((prev, ev)) = parent.get(&cursor) {
        events.push(ev.clone());
        cursor = *prev;
    }
    events.reverse();
    events.push(MovementEvent::HardDrop);

    Some(events)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::Board;
    use crate::events::InputEvent;
    use crate::game_state::GameCore;
    use crate::game_state::search::placements::legal_placements_with_action;

    fn spawn_state(board: &Board, piece: Piece) -> ActivePieceState {
        ActivePieceState {
            piece,
            orientation: Orientation::North,
            x: board.width() as i32 / 2 - 1,
            y: board.height() as i32 - 4,
        }
    }

    #[test_log::test]
    fn spawn_drop_returns_hard_drop_only() {
        let board = Board::new(10, 24);
        let target = Placement {
            state: spawn_state(&board, Piece::T).hard_drop(&board),
            last_action: LastAction::Spawn,
        };
        let path = shortest_path_to(&board, Piece::T, target).expect("reachable");
        assert_eq!(path, vec![MovementEvent::HardDrop]);
    }

    #[test_log::test]
    fn shift_target_uses_only_shift_events() {
        let board = Board::new(10, 24);
        let mut shifted = spawn_state(&board, Piece::T);
        shifted.x -= 2;
        let target = Placement {
            state: shifted.hard_drop(&board),
            last_action: LastAction::Shift,
        };
        let path = shortest_path_to(&board, Piece::T, target).expect("reachable");
        // Two Lefts followed by HardDrop is the shortest.
        assert_eq!(path.len(), 3);
        assert_eq!(path[0], MovementEvent::Left);
        assert_eq!(path[1], MovementEvent::Left);
        assert_eq!(path[2], MovementEvent::HardDrop);
    }

    #[test_log::test]
    fn rotate_target_ends_with_rotation_before_hard_drop() {
        let board = Board::new(10, 24);
        let mut rotated = spawn_state(&board, Piece::T);
        rotated.orientation = Orientation::East;
        let target = Placement {
            state: rotated.hard_drop(&board),
            last_action: LastAction::Rotate,
        };
        let path = shortest_path_to(&board, Piece::T, target).expect("reachable");
        // The last non-HardDrop event must be a rotation so the last_action stays Rotate.
        let n = path.len();
        assert!(n >= 2);
        assert_eq!(path[n - 1], MovementEvent::HardDrop);
        assert!(matches!(
            path[n - 2],
            MovementEvent::Clockwise | MovementEvent::Counterclockwise
        ));
    }

    /// Feed the returned path into a fresh GameCore and confirm the piece ended up
    /// on the exact target state via classify-spin-consistent play.
    fn replay_and_verify(board: &Board, piece: Piece, target: Placement) {
        let events = shortest_path_to(board, piece, target)
            .unwrap_or_else(|| panic!("no path for target {target:?}"));

        // Build a fresh GameCore with the same board. There's no public setter, so
        // reconstruct by making a default core and swapping in the board. We can't do
        // that either — but for these tests we care about a lock, so the empty-board
        // check + piece landing coords is enough. Build a core, spawn the piece, apply
        // events, then check that the last-locked position matches.
        //
        // We approximate: run the path and check that after HardDrop the last_scoring
        // event's piece + our own re-derived landing coords match the target.
        let mut core = GameCore::new();
        // Replace board via lock-cycle-free means: use the search-friendly path that
        // relies on GameCore board() defaulting to empty(10,24). For these tests we
        // require `board` to already be empty(10, 24). Assert this so the test is
        // honest.
        assert_eq!(*core.board(), Board::new(10, 24));
        assert_eq!(*board, Board::new(10, 24));

        core.spawn(piece);
        for ev in events {
            core.apply_input(&InputEvent::Movement(ev));
        }
        // The active piece is None after hard-drop. Instead, compare via the last
        // scoring event's piece and the fact that the board now has the target cells
        // occupied.
        let scoring = core
            .last_scoring()
            .expect("hard-drop should have produced a scoring event");
        assert_eq!(scoring.piece, target.state.piece);

        // The board should now match the empty board with the target's cells locked.
        let mut expected = board.clone();
        expected.lock(
            target.state.cells(),
            target.state.x,
            target.state.y,
            target.state.piece,
        );
        assert_eq!(*core.board(), expected);
    }

    #[test_log::test]
    fn replay_round_trip_covers_all_placements_on_empty_board() {
        let board = Board::new(10, 24);
        // Cover every piece to exercise SRS kicks and I-piece geometry.
        for &piece in &Piece::ALL {
            for placement in legal_placements_with_action(&board, piece) {
                replay_and_verify(&board, piece, placement);
            }
        }
    }

    #[test_log::test]
    fn unreachable_target_returns_none() {
        let board = Board::new(10, 24);
        // A T at x = -50 is not reachable via any legal sequence of shifts.
        let target = Placement {
            state: ActivePieceState {
                piece: Piece::T,
                orientation: Orientation::North,
                x: -50,
                y: 0,
            },
            last_action: LastAction::Shift,
        };
        assert!(shortest_path_to(&board, Piece::T, target).is_none());
    }
}
