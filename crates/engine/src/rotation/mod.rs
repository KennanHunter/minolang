use crate::piece::Piece;

#[cfg(test)]
mod tests;

/// Returns the four (dx, dy) cell offsets for `piece` at `orientation`,
/// relative to the piece's origin. +x is right, +y is up.
pub fn piece_cells(piece: Piece, orientation: Orientation) -> [(i32, i32); 4] {
    rotate_cw_n(north_cells(piece), orientation as usize)
}

fn north_cells(piece: Piece) -> [(i32, i32); 4] {
    match piece {
        Piece::I => [(-1, 0), (0, 0), (1, 0), (2, 0)],
        Piece::O => [(0, 0), (1, 0), (0, 1), (1, 1)],
        Piece::T => [(-1, 0), (0, 0), (1, 0), (0, 1)],
        Piece::J => [(-1, 1), (-1, 0), (0, 0), (1, 0)],
        Piece::L => [(1, 1), (-1, 0), (0, 0), (1, 0)],
        Piece::S => [(-1, 0), (0, 0), (0, 1), (1, 1)],
        Piece::Z => [(-1, 1), (0, 1), (0, 0), (1, 0)],
    }
}

fn rotate_cw(cells: [(i32, i32); 4]) -> [(i32, i32); 4] {
    cells.map(|(x, y)| (y, -x))
}

fn rotate_cw_n(mut cells: [(i32, i32); 4], n: usize) -> [(i32, i32); 4] {
    for _ in 0..n {
        cells = rotate_cw(cells);
    }
    cells
}

/// One of the four rotation states. All pieces spawn in `North`.
///
/// Clockwise order: North → East → South → West → North.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Orientation {
    North = 0,
    East = 1,
    South = 2,
    West = 3,
}

impl Orientation {
    pub const ALL: [Orientation; 4] = [Self::North, Self::East, Self::South, Self::West];

    pub fn clockwise(self) -> Self {
        match self {
            Self::North => Self::East,
            Self::East => Self::South,
            Self::South => Self::West,
            Self::West => Self::North,
        }
    }

    pub fn counter_clockwise(self) -> Self {
        match self {
            Self::North => Self::West,
            Self::East => Self::North,
            Self::South => Self::East,
            Self::West => Self::South,
        }
    }

    pub fn flip(self) -> Self {
        match self {
            Self::North => Self::South,
            Self::East => Self::West,
            Self::South => Self::North,
            Self::West => Self::East,
        }
    }
}

/// An (x, y) kick translation. +x is right, +y is up.
pub type Kick = (i32, i32);

/// SRS kick translations to try when rotating `piece` from `from` to `to`.
///
/// Each kick is derived from TTC's offset tables as `from_offset[i] - to_offset[i]`.
/// Try each kick in order, accepting the first position that does not collide.
pub fn kicks(piece: Piece, from: Orientation, to: Orientation) -> impl Iterator<Item = Kick> {
    let a = srs_offsets(piece, from);
    let b = srs_offsets(piece, to);
    a.iter()
        .zip(b)
        .map(|(&(ax, ay), &(bx, by))| (ax - bx, ay - by))
}

/// TTC SRS offset data. Kick translations are derived as `from_offset - to_offset`.
///
/// Source: Tetris Guideline / <https://tetris.wiki/Super_Rotation_System>
fn srs_offsets(piece: Piece, o: Orientation) -> &'static [Kick] {
    use Orientation::*;

    match piece {
        Piece::O => match o {
            North => &[(0, 0)],
            East => &[(0, -1)],
            South => &[(-1, -1)],
            West => &[(-1, 0)],
        },
        Piece::I => match o {
            North => &[(0, 0), (-1, 0), (2, 0), (-1, 0), (2, 0)],
            East => &[(-1, 0), (0, 0), (0, 0), (0, 1), (0, -2)],
            South => &[(-1, 1), (1, 1), (-2, 1), (1, 0), (-2, 0)],
            West => &[(0, 1), (0, 1), (0, 1), (0, -1), (0, 2)],
        },
        // J, L, S, T, Z share the same offset data.
        _ => match o {
            North => &[(0, 0), (0, 0), (0, 0), (0, 0), (0, 0)],
            East => &[(0, 0), (1, 0), (1, -1), (0, 2), (1, 2)],
            South => &[(0, 0), (0, 0), (0, 0), (0, 0), (0, 0)],
            West => &[(0, 0), (-1, 0), (-1, -1), (0, 2), (-1, 2)],
        },
    }
}
