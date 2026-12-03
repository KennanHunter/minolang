use crate::board::{Board, BoardCell};
use crate::piece::Piece;

#[derive(Debug, thiserror::Error)]
pub enum PatternError {
    #[error("pattern requires at least one row")]
    Empty,
    #[error("row {row} has width {actual}, expected {expected}")]
    UnevenRow {
        row: usize,
        actual: usize,
        expected: usize,
    },
    #[error("board width {width} exceeds maximum {max}")]
    TooWide { width: usize, max: usize },
    #[error("board height {height} exceeds maximum {max}")]
    TooTall { height: usize, max: usize },
    #[error("unknown cell '{c}' in row {row} col {col}")]
    UnknownCell { c: char, row: usize, col: usize },
}

/// Parse a visual pattern into a `Board`, using the same alphabet as
/// the `create_board!` macro:
/// - `.` or `+` — empty
/// - `x` / `X` — garbage
/// - `i` `o` `t` `s` `z` `j` `l` (case-insensitive) — settled piece
///
/// Rows are top-to-bottom (row 0 in the input is the top of the board).
/// Width is inferred from the first row; every row must match.
pub fn parse_board_rows<S: AsRef<str>>(rows: &[S]) -> Result<Board, PatternError> {
    if rows.is_empty() {
        return Err(PatternError::Empty);
    }

    let width = rows[0].as_ref().chars().count();
    let height = rows.len();

    let max_width = super::BOARD_DATA_WIDTH;
    let max_height = super::BOARD_DATA_HEIGHT;

    if width > max_width {
        return Err(PatternError::TooWide {
            width,
            max: max_width,
        });
    }
    if height > max_height {
        return Err(PatternError::TooTall {
            height,
            max: max_height,
        });
    }

    let mut cells = [[BoardCell::Empty; super::BOARD_DATA_WIDTH]; super::BOARD_DATA_HEIGHT];

    for (visual_y, row) in rows.iter().enumerate() {
        let row = row.as_ref();
        let count = row.chars().count();
        if count != width {
            return Err(PatternError::UnevenRow {
                row: visual_y,
                actual: count,
                expected: width,
            });
        }
        // Input is top-down; the Board stores (0,0) at the bottom-left, so
        // flip the y-axis.
        let board_y = height - 1 - visual_y;
        for (x, c) in row.chars().enumerate() {
            let cell = parse_cell(c).ok_or(PatternError::UnknownCell {
                c,
                row: visual_y,
                col: x,
            })?;
            cells[board_y][x] = cell;
        }
    }

    Ok(Board::create(width, height, cells))
}

fn parse_cell(c: char) -> Option<BoardCell> {
    match c {
        '.' | '+' | ' ' => Some(BoardCell::Empty),
        'x' | 'X' => Some(BoardCell::Garbage),
        'i' | 'I' => Some(BoardCell::Piece(Piece::I)),
        'o' | 'O' => Some(BoardCell::Piece(Piece::O)),
        't' | 'T' => Some(BoardCell::Piece(Piece::T)),
        's' | 'S' => Some(BoardCell::Piece(Piece::S)),
        'z' | 'Z' => Some(BoardCell::Piece(Piece::Z)),
        'j' | 'J' => Some(BoardCell::Piece(Piece::J)),
        'l' | 'L' => Some(BoardCell::Piece(Piece::L)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::board::ReadBoard;

    #[test]
    fn parses_simple_pattern() {
        let board = parse_board_rows(&["....", "..TT", "TT.."]).unwrap();
        assert_eq!(board.width(), 4);
        assert_eq!(board.height(), 3);
        // Bottom row (y=0) has TT on the left.
        assert_eq!(
            board.read_cell(0, 0).unwrap(),
            BoardCell::Piece(Piece::T)
        );
        assert_eq!(board.read_cell(2, 0).unwrap(), BoardCell::Empty);
        // Top row (y=2) is entirely empty.
        assert_eq!(board.read_cell(0, 2).unwrap(), BoardCell::Empty);
    }

    #[test]
    fn rejects_uneven_rows() {
        let err = parse_board_rows(&["...", ".."]).unwrap_err();
        assert!(matches!(err, PatternError::UnevenRow { .. }));
    }

    #[test]
    fn rejects_unknown_char() {
        let err = parse_board_rows(&["?"]).unwrap_err();
        assert!(matches!(err, PatternError::UnknownCell { c: '?', .. }));
    }
}
