use crate::board::{ActivePieceState, Board, ReadBoard, can_place};
use crate::piece::Piece;
use crate::rotation::{Orientation, piece_cells};

#[cfg(test)]
mod tests;

#[derive(
    rkyv::Archive,
    rkyv::Deserialize,
    rkyv::Serialize,
    serde::Serialize,
    serde::Deserialize,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Debug,
    Hash,
)]
pub enum SpinKind {
    None,
    Mini,
    Full,
}

#[derive(
    rkyv::Archive,
    rkyv::Deserialize,
    rkyv::Serialize,
    serde::Serialize,
    serde::Deserialize,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Debug,
    Hash,
)]
pub enum LineClearKind {
    Zero,
    Single,
    Double,
    Triple,
    Tetris,
}

impl LineClearKind {
    pub fn from_count(n: u32) -> Self {
        match n {
            0 => Self::Zero,
            1 => Self::Single,
            2 => Self::Double,
            3 => Self::Triple,
            _ => Self::Tetris,
        }
    }

    pub fn count(self) -> u32 {
        match self {
            Self::Zero => 0,
            Self::Single => 1,
            Self::Double => 2,
            Self::Triple => 3,
            Self::Tetris => 4,
        }
    }
}

#[derive(
    rkyv::Archive,
    rkyv::Deserialize,
    rkyv::Serialize,
    serde::Serialize,
    serde::Deserialize,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Debug,
    Hash,
)]
pub enum LastAction {
    Spawn,
    Shift,
    Rotate,
    Drop,
    Hold,
}

#[derive(
    rkyv::Archive,
    rkyv::Deserialize,
    rkyv::Serialize,
    serde::Serialize,
    serde::Deserialize,
    Clone,
    Copy,
    PartialEq,
    Eq,
    Debug,
    Hash,
)]
pub struct ScoringEvent {
    pub piece: Piece,
    pub spin: SpinKind,
    pub lines: LineClearKind,
    pub perfect_clear: bool,
    pub combo: u32,
    pub back_to_back: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScoringState {
    pub combo: u32,
    pub back_to_back: u32,
}

pub fn next_combo(prev: u32, lines: LineClearKind) -> u32 {
    match lines {
        LineClearKind::Zero => 0,
        _ => prev + 1,
    }
}

/// B2B chain length after this lock. Unchanged on 0-line locks. Increments on Tetris or
/// any spin with ≥1 line. Resets to 0 on a regular Single/Double/Triple.
pub fn next_b2b(prev: u32, spin: SpinKind, lines: LineClearKind) -> u32 {
    match lines {
        LineClearKind::Zero => prev,
        LineClearKind::Tetris => prev + 1,
        _ => {
            if spin != SpinKind::None {
                prev + 1
            } else {
                0
            }
        }
    }
}

/// Corners occupied around the T's origin cell (x, y). Returns [BL, BR, TL, TR] where
/// each entry is `true` if the corner is filled or out of bounds.
fn t_corners(board: &Board, x: i32, y: i32) -> [bool; 4] {
    let w = board.width() as i32;
    let h = board.height() as i32;
    let corner = |cx: i32, cy: i32| -> bool {
        if cx < 0 || cx >= w || cy < 0 || cy >= h {
            return true;
        }
        board.occupied(cx as usize, cy as usize)
    };
    [
        corner(x - 1, y - 1),
        corner(x + 1, y - 1),
        corner(x - 1, y + 1),
        corner(x + 1, y + 1),
    ]
}

/// The pair of "front" corner indices for a T-piece in the given orientation, indexing
/// the [BL, BR, TL, TR] array from `t_corners`.
fn t_front_indices(o: Orientation) -> [usize; 2] {
    match o {
        Orientation::North => [2, 3], // top corners
        Orientation::East => [1, 3],  // right corners
        Orientation::South => [0, 1], // bottom corners
        Orientation::West => [0, 2],  // left corners
    }
}

pub fn classify_t_spin(
    board: &Board,
    state: &ActivePieceState,
    last_action: LastAction,
) -> SpinKind {
    if state.piece != Piece::T || last_action != LastAction::Rotate {
        return SpinKind::None;
    }
    let corners = t_corners(board, state.x, state.y);
    let occupied_count = corners.iter().filter(|c| **c).count();
    if occupied_count < 3 {
        return SpinKind::None;
    }
    let [f1, f2] = t_front_indices(state.orientation);
    if corners[f1] && corners[f2] {
        SpinKind::Full
    } else {
        SpinKind::Mini
    }
}

/// True if the piece cannot be shifted by ±1 x or +1 y from its current position, and
/// cannot rotate into any other orientation. This is the "immobile" test used for
/// generic spin detection on non-T pieces.
pub fn is_immobile(board: &Board, state: &ActivePieceState) -> bool {
    let cells = state.cells();
    if can_place(board, cells, state.x - 1, state.y)
        || can_place(board, cells, state.x + 1, state.y)
        || can_place(board, cells, state.x, state.y + 1)
    {
        return false;
    }
    for other in Orientation::ALL {
        if other == state.orientation {
            continue;
        }
        let rotated = piece_cells(state.piece, other);
        if can_place(board, rotated, state.x, state.y) {
            return false;
        }
    }
    true
}

pub fn classify_spin(board: &Board, state: &ActivePieceState, last_action: LastAction) -> SpinKind {
    if last_action != LastAction::Rotate {
        return SpinKind::None;
    }
    match state.piece {
        Piece::T => classify_t_spin(board, state, last_action),
        Piece::O => SpinKind::None,
        _ => {
            if is_immobile(board, state) {
                SpinKind::Full
            } else {
                SpinKind::None
            }
        }
    }
}
