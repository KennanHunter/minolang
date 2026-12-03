use super::*;
use crate::board::{ActivePieceState, Board, BoardCell};
use crate::create_board;
use crate::piece::Piece;
use crate::rotation::Orientation;

// --- Pure counter logic ---

#[test_log::test]
fn combo_resets_on_zero_lines() {
    assert_eq!(next_combo(0, LineClearKind::Single), 1);
    assert_eq!(next_combo(1, LineClearKind::Single), 2);
    assert_eq!(next_combo(5, LineClearKind::Zero), 0);
    assert_eq!(next_combo(3, LineClearKind::Tetris), 4);
}

#[test_log::test]
fn b2b_unchanged_on_zero_lines() {
    assert_eq!(next_b2b(3, SpinKind::None, LineClearKind::Zero), 3);
    assert_eq!(next_b2b(0, SpinKind::None, LineClearKind::Zero), 0);
}

#[test_log::test]
fn b2b_increments_on_tetris() {
    assert_eq!(next_b2b(0, SpinKind::None, LineClearKind::Tetris), 1);
    assert_eq!(next_b2b(2, SpinKind::None, LineClearKind::Tetris), 3);
}

#[test_log::test]
fn b2b_increments_on_spin_with_lines() {
    assert_eq!(next_b2b(0, SpinKind::Full, LineClearKind::Single), 1);
    assert_eq!(next_b2b(1, SpinKind::Mini, LineClearKind::Double), 2);
}

#[test_log::test]
fn b2b_resets_on_regular_clear() {
    assert_eq!(next_b2b(3, SpinKind::None, LineClearKind::Single), 0);
    assert_eq!(next_b2b(3, SpinKind::None, LineClearKind::Double), 0);
    assert_eq!(next_b2b(3, SpinKind::None, LineClearKind::Triple), 0);
}

// --- T-spin classification ---

fn t_at(x: i32, y: i32, orientation: Orientation) -> ActivePieceState {
    ActivePieceState {
        piece: Piece::T,
        orientation,
        x,
        y,
    }
}

#[test_log::test]
fn t_spin_requires_rotate() {
    // Board with all 4 corners around T origin (2, 1) filled.
    let board = create_board! {
        +++++
        +x+x+
        +++++
        +x+x+
    };
    let state = t_at(2, 1, Orientation::North);
    assert_eq!(
        classify_t_spin(&board, &state, LastAction::Shift),
        SpinKind::None
    );
    assert_eq!(
        classify_t_spin(&board, &state, LastAction::Drop),
        SpinKind::None
    );
}

#[test_log::test]
fn t_spin_full_all_four_corners() {
    // All four corners filled — north front (top) corners both filled → Full.
    let board = create_board! {
        +++++
        +x+x+
        +++++
        +x+x+
    };
    let state = t_at(2, 1, Orientation::North);
    assert_eq!(
        classify_t_spin(&board, &state, LastAction::Rotate),
        SpinKind::Full
    );
}

#[test_log::test]
fn t_spin_mini_only_back_corners() {
    // Only bottom (back) corners filled for north T + one top corner = 3 corners, but
    // both front corners NOT both filled → Mini.
    let board = create_board! {
        +++++
        +x+++
        +++++
        +x+x+
    };
    let state = t_at(2, 1, Orientation::North);
    assert_eq!(
        classify_t_spin(&board, &state, LastAction::Rotate),
        SpinKind::Mini
    );
}

#[test_log::test]
fn t_spin_none_with_two_corners() {
    let board = create_board! {
        +++++
        +++++
        +++++
        +x+x+
    };
    let state = t_at(2, 1, Orientation::North);
    assert_eq!(
        classify_t_spin(&board, &state, LastAction::Rotate),
        SpinKind::None
    );
}

#[test_log::test]
fn t_spin_uses_orientation_for_front() {
    // West T: origin (2,1). Front corners are LEFT: (1,0) and (1,2).
    // Fill left corners + one right corner → Full.
    let board = create_board! {
        +++++
        +x+x+
        +++++
        +x+++
    };
    let state = t_at(2, 1, Orientation::West);
    assert_eq!(
        classify_t_spin(&board, &state, LastAction::Rotate),
        SpinKind::Full
    );
}

#[test_log::test]
fn t_spin_out_of_bounds_counts_as_filled() {
    // T at (0, 1) with north orientation. The (x-1, y±1) corners are OOB (x = -1)
    // → those count as occupied. Both front corners for North are (-1, 2) OOB
    // and (1, 2). Fill (1, 2) → both front corners "filled" + BL OOB = 3 → Full.
    let board = create_board! {
        +++++
        +x+++
        +++++
        +++++
    };
    let state = t_at(0, 1, Orientation::North);
    assert_eq!(
        classify_t_spin(&board, &state, LastAction::Rotate),
        SpinKind::Full
    );
}

// --- All-spin (immobility) classification ---

#[test_log::test]
fn all_spin_requires_rotate() {
    // S piece boxed in — but if we didn't rotate, still None.
    let board = create_board! {
        +++++
        +xxxx
        xx+++
        xxxxx
    };
    let state = ActivePieceState {
        piece: Piece::S,
        orientation: Orientation::North,
        x: 2,
        y: 1,
    };
    assert_eq!(
        classify_spin(&board, &state, LastAction::Shift),
        SpinKind::None
    );
}

#[test_log::test]
fn immobile_when_surrounded() {
    // S north cells at origin (-1,0),(0,0),(0,1),(1,1). At (2,1) → (1,1),(2,1),(2,2),(3,2).
    // Board carved so those 4 cells are empty and every shift/rotation is blocked.
    let board = create_board! {
        xxxxx
        x+xxx
        xx++x
        x++xx
        xxxxx
    };
    let state = ActivePieceState {
        piece: Piece::S,
        orientation: Orientation::North,
        x: 2,
        y: 1,
    };
    for (dx, dy) in state.cells() {
        assert!(
            !board.occupied((state.x + dx) as usize, (state.y + dy) as usize),
            "piece cell at ({},{}) must be empty",
            state.x + dx,
            state.y + dy
        );
    }
    assert!(is_immobile(&board, &state));
    assert_eq!(
        classify_spin(&board, &state, LastAction::Rotate),
        SpinKind::Full
    );
}

#[test_log::test]
fn not_immobile_when_can_shift() {
    // S piece with space to move left — not immobile.
    let board = create_board! {
        +++++
        +++++
        +++++
        +++++
    };
    let state = ActivePieceState {
        piece: Piece::S,
        orientation: Orientation::North,
        x: 2,
        y: 1,
    };
    assert!(!is_immobile(&board, &state));
    assert_eq!(
        classify_spin(&board, &state, LastAction::Rotate),
        SpinKind::None
    );
}

// --- O piece never spins ---

#[test_log::test]
fn o_piece_never_spins() {
    let board = create_board! {
        xxxxx
        x++xx
        x++xx
        xxxxx
    };
    let state = ActivePieceState {
        piece: Piece::O,
        orientation: Orientation::North,
        x: 1,
        y: 1,
    };
    assert_eq!(
        classify_spin(&board, &state, LastAction::Rotate),
        SpinKind::None
    );
}

// --- LineClearKind ---

#[test_log::test]
fn line_clear_kind_from_count() {
    assert_eq!(LineClearKind::from_count(0), LineClearKind::Zero);
    assert_eq!(LineClearKind::from_count(1), LineClearKind::Single);
    assert_eq!(LineClearKind::from_count(4), LineClearKind::Tetris);
    assert_eq!(LineClearKind::from_count(99), LineClearKind::Tetris);
}
