pub mod display;
pub mod error;
pub mod pattern;
#[cfg(test)]
mod tests;

use crate::board::error::BoardReadError;
use crate::piece::Piece;
use crate::rotation::{Orientation, kicks, piece_cells};
use rapidhash::v1::rapidhash_v1;
use std::backtrace::Backtrace;

const BOARD_DATA_WIDTH: usize = 16;
const BOARD_DATA_HEIGHT: usize = 32;

pub trait ReadBoard {
    // TODO: if we want to reuse this for the bitmask boards we might
    // want to make this BoardCell return generic so we can just return a bool
    /// (0, 0) is defined as the bottom left of the board
    fn read_cell(&self, x: usize, y: usize) -> Result<BoardCell, BoardReadError>;

    fn occupied(&self, x: usize, y: usize) -> bool;

    fn is_empty(&self) -> bool;

    fn rows_top_to_bottom(&self) -> RowTopDownIter<'_>;
    fn rows_bottom_to_top(&self) -> RowBottomUpIter<'_>;

    fn width(&self) -> usize;
    fn height(&self) -> usize;
}

impl ReadBoard for Board {
    fn read_cell(&self, x: usize, y: usize) -> Result<BoardCell, BoardReadError> {
        (&self).read_cell(x, y)
    }

    fn occupied(&self, x: usize, y: usize) -> bool {
        (&self).occupied(x, y)
    }

    fn is_empty(&self) -> bool {
        (&self).is_empty()
    }

    fn rows_top_to_bottom(&self) -> RowTopDownIter<'_> {
        RowTopDownIter {
            cells: &self.cells,
            x_offset: 0,
            y_offset: 0,
            width: self.width,
            current: 0,
            height: self.height,
        }
    }

    fn rows_bottom_to_top(&self) -> RowBottomUpIter<'_> {
        RowBottomUpIter {
            cells: &self.cells,
            x_offset: 0,
            y_offset: 0,
            width: self.width,
            current: 0,
            height: self.height,
        }
    }

    fn width(&self) -> usize {
        (&self).width()
    }

    fn height(&self) -> usize {
        (&self).height()
    }
}

impl ReadBoard for &Board {
    fn width(&self) -> usize {
        self.width
    }

    fn height(&self) -> usize {
        self.height
    }

    fn read_cell(&self, x: usize, y: usize) -> Result<BoardCell, BoardReadError> {
        if x >= self.width {
            return Err(BoardReadError::XDimensionOutOfBounds {
                requested_dimension: x,
                max_dimension: self.width,
                backtrace: Backtrace::capture(),
            });
        }

        if y >= self.height {
            return Err(BoardReadError::YDimensionOutOfBounds {
                requested_dimension: y,
                max_dimension: self.height,
                backtrace: Backtrace::capture(),
            });
        }

        Ok(self.cells[y][x])
    }

    fn occupied(&self, x: usize, y: usize) -> bool {
        self.read_cell(x, y)
            .map(|cell| !cell.is_empty())
            .unwrap_or(false)
    }

    fn is_empty(&self) -> bool {
        self.rows_top_to_bottom()
            .all(|row| row.iter().all(|cell| cell.is_empty()))
    }

    fn rows_top_to_bottom(&self) -> RowTopDownIter<'_> {
        RowTopDownIter {
            cells: &self.cells,
            x_offset: 0,
            y_offset: 0,
            width: self.width,
            current: 0,
            height: self.height,
        }
    }

    fn rows_bottom_to_top(&self) -> RowBottomUpIter<'_> {
        RowBottomUpIter {
            cells: &self.cells,
            x_offset: 0,
            y_offset: 0,
            width: self.width,
            current: 0,
            height: self.height,
        }
    }
}

impl ReadBoard for BoardSection<'_> {
    fn width(&self) -> usize {
        self.width
    }

    fn height(&self) -> usize {
        self.height
    }

    fn read_cell(&self, x: usize, y: usize) -> Result<BoardCell, BoardReadError> {
        (&self).read_cell(x, y)
    }

    fn occupied(&self, x: usize, y: usize) -> bool {
        (&self).occupied(x, y)
    }

    fn is_empty(&self) -> bool {
        (&self).is_empty()
    }

    fn rows_top_to_bottom(&self) -> RowTopDownIter<'_> {
        RowTopDownIter {
            cells: self.cells,
            x_offset: self.x_offset,
            y_offset: self.y_offset,
            width: self.width,
            current: 0,
            height: self.height,
        }
    }

    fn rows_bottom_to_top(&self) -> RowBottomUpIter<'_> {
        RowBottomUpIter {
            cells: self.cells,
            x_offset: self.x_offset,
            y_offset: self.y_offset,
            width: self.width,
            current: 0,
            height: self.height,
        }
    }
}

impl ReadBoard for &BoardSection<'_> {
    fn width(&self) -> usize {
        self.width
    }

    fn height(&self) -> usize {
        self.height
    }

    fn read_cell(&self, x: usize, y: usize) -> Result<BoardCell, BoardReadError> {
        if x >= self.width {
            return Err(BoardReadError::XDimensionOutOfBounds {
                requested_dimension: x,
                max_dimension: self.width,
                backtrace: Backtrace::capture(),
            });
        }

        if y >= self.height {
            return Err(BoardReadError::YDimensionOutOfBounds {
                requested_dimension: y,
                max_dimension: self.height,
                backtrace: Backtrace::capture(),
            });
        }

        Ok(self.cells[self.y_offset + y][self.x_offset + x])
    }

    fn occupied(&self, x: usize, y: usize) -> bool {
        self.read_cell(x, y)
            .map(|cell| !cell.is_empty())
            .unwrap_or(false)
    }

    fn is_empty(&self) -> bool {
        self.rows_top_to_bottom()
            .all(|row| row.iter().all(|cell| cell.is_empty()))
    }

    fn rows_top_to_bottom(&self) -> RowTopDownIter<'_> {
        RowTopDownIter {
            cells: self.cells,
            x_offset: self.x_offset,
            y_offset: self.y_offset,
            width: self.width,
            current: 0,
            height: self.height,
        }
    }

    fn rows_bottom_to_top(&self) -> RowBottomUpIter<'_> {
        RowBottomUpIter {
            cells: self.cells,
            x_offset: self.x_offset,
            y_offset: self.y_offset,
            width: self.width,
            current: 0,
            height: self.height,
        }
    }
}

pub struct Row<'a>(&'a [BoardCell]);

impl Row<'_> {
    pub fn iter(&self) -> impl Iterator<Item = BoardCell> + '_ {
        self.0.iter().copied()
    }
}

pub struct RowTopDownIter<'a> {
    cells: &'a [[BoardCell; BOARD_DATA_WIDTH]; BOARD_DATA_HEIGHT],
    x_offset: usize,
    y_offset: usize,
    width: usize,
    current: usize,
    height: usize,
}

impl<'a> Iterator for RowTopDownIter<'a> {
    type Item = Row<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.current >= self.height {
            return None;
        }
        let row = Row(&self.cells[self.y_offset + self.height - 1 - self.current]
            [self.x_offset..self.x_offset + self.width]);
        self.current += 1;
        Some(row)
    }
}

pub struct RowBottomUpIter<'a> {
    cells: &'a [[BoardCell; BOARD_DATA_WIDTH]; BOARD_DATA_HEIGHT],
    x_offset: usize,
    y_offset: usize,
    width: usize,
    current: usize,
    height: usize,
}

impl<'a> Iterator for RowBottomUpIter<'a> {
    type Item = Row<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.current >= self.height {
            return None;
        }
        let row =
            Row(&self.cells[self.y_offset + self.current]
                [self.x_offset..self.x_offset + self.width]);
        self.current += 1;
        Some(row)
    }
}

/// The settled cells of the playfield, indexed as `cells[y][x]`.
/// (0, 0) is bottom left
#[derive(Clone, PartialEq, Eq, Debug, Hash)]
pub struct Board {
    height: usize,
    width: usize,
    cells: [[BoardCell; BOARD_DATA_WIDTH]; BOARD_DATA_HEIGHT],
}

impl Board {
    pub fn rapidhash(&self) -> u64 {
        // SAFETY: It's probably fine i don't fucking know

        rapidhash_v1(unsafe {
            std::slice::from_raw_parts(
                self.cells.as_ptr() as *const u8,
                self.cells.len() * std::mem::size_of::<[BoardCell; BOARD_DATA_WIDTH]>(),
            )
        })
    }

    pub const fn new(width: usize, height: usize) -> Self {
        assert!(width <= BOARD_DATA_WIDTH);
        assert!(height <= BOARD_DATA_HEIGHT);
        Board {
            height,
            width,
            cells: [[BoardCell::Empty; BOARD_DATA_WIDTH]; BOARD_DATA_HEIGHT],
        }
    }

    pub const fn create(
        width: usize,
        height: usize,
        cells: [[BoardCell; BOARD_DATA_WIDTH]; BOARD_DATA_HEIGHT],
    ) -> Self {
        Self {
            height,
            width,
            cells,
        }
    }

    pub fn section<'a>(
        &'a self,
        x_offset: usize,
        y_offset: usize,
        height: usize,
        width: usize,
    ) -> Result<BoardSection<'a>, BoardReadError> {
        if x_offset + width > self.width {
            return Err(BoardReadError::XDimensionOutOfBounds {
                requested_dimension: x_offset + width,
                max_dimension: self.width,
                backtrace: Backtrace::capture(),
            });
        }

        if y_offset + height > self.height {
            return Err(BoardReadError::YDimensionOutOfBounds {
                requested_dimension: y_offset + height,
                max_dimension: self.height,
                backtrace: Backtrace::capture(),
            });
        }

        Ok(BoardSection {
            height,
            width,
            x_offset,
            y_offset,
            cells: &self.cells,
        })
    }
}

impl<'a> BoardSection<'a> {
    pub fn section(
        &self,
        x_offset: usize,
        y_offset: usize,
        height: usize,
        width: usize,
    ) -> BoardSection<'a> {
        BoardSection {
            height,
            width,
            x_offset: self.x_offset + x_offset,
            y_offset: self.y_offset + y_offset,
            cells: self.cells,
        }
    }

    pub fn x_offset(&self) -> usize {
        self.x_offset
    }

    pub fn y_offset(&self) -> usize {
        self.y_offset
    }
}

#[derive(Clone, Copy)]
pub struct BoardSection<'a> {
    height: usize,
    width: usize,
    x_offset: usize,
    y_offset: usize,
    cells: &'a [[BoardCell; BOARD_DATA_WIDTH]; BOARD_DATA_HEIGHT],
}

/// The contents of a single settled playfield cell.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum BoardCell {
    Empty,
    /// A cell left behind by a settled tetromino.
    Piece(Piece),
    /// An un-clearable garbage cell (reserved for future garbage mechanics).
    #[allow(dead_code)]
    Garbage,
}

impl BoardCell {
    fn is_empty(self) -> bool {
        self == BoardCell::Empty
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ActivePieceState {
    pub piece: Piece,
    pub orientation: Orientation,
    pub x: i32,
    pub y: i32,
}

impl ActivePieceState {
    pub fn cells(&self) -> [(i32, i32); 4] {
        piece_cells(self.piece, self.orientation)
    }

    pub fn try_shift(&self, board: &Board, dx: i32) -> Option<Self> {
        let new_x = self.x + dx;
        if can_place(board, self.cells(), new_x, self.y) {
            Some(Self { x: new_x, ..*self })
        } else {
            None
        }
    }

    pub fn try_rotate(&self, board: &Board, to: Orientation) -> Option<Self> {
        let new_cells = piece_cells(self.piece, to);
        for (kx, ky) in kicks(self.piece, self.orientation, to) {
            let nx = self.x + kx;
            let ny = self.y + ky;
            if can_place(board, new_cells, nx, ny) {
                return Some(Self {
                    orientation: to,
                    x: nx,
                    y: ny,
                    ..*self
                });
            }
        }
        None
    }

    pub fn try_soft_drop(&self, board: &Board) -> Option<Self> {
        let new_y = self.y - 1;
        if can_place(board, self.cells(), self.x, new_y) {
            Some(Self { y: new_y, ..*self })
        } else {
            None
        }
    }

    pub fn hard_drop(&self, board: &Board) -> Self {
        let cells = self.cells();
        let mut y = self.y;
        while can_place(board, cells, self.x, y - 1) {
            y -= 1;
        }
        Self { y, ..*self }
    }

    pub fn is_grounded(&self, board: &Board) -> bool {
        !can_place(board, self.cells(), self.x, self.y - 1)
    }
}

pub fn can_place(board: &Board, cells: [(i32, i32); 4], ox: i32, oy: i32) -> bool {
    let w = board.width() as i32;
    let h = board.height() as i32;
    for (dx, dy) in cells {
        let bx = ox + dx;
        let by = oy + dy;
        if bx < 0 || bx >= w || by < 0 || by >= h {
            return false;
        }
        if board.occupied(bx as usize, by as usize) {
            return false;
        }
    }
    true
}

impl Board {
    /// Settle the four cells of an active piece into the board, then clear any full lines.
    /// Returns the number of lines cleared.
    pub fn lock(&mut self, cells: [(i32, i32); 4], ox: i32, oy: i32, piece: Piece) -> u32 {
        for (dx, dy) in cells {
            let bx = (ox + dx) as usize;
            let by = (oy + dy) as usize;
            self.cells[by][bx] = BoardCell::Piece(piece);
        }
        self.clear_lines()
    }

    /// Remove any fully-filled rows, shifting everything above downward.
    /// Returns the number of rows cleared.
    fn clear_lines(&mut self) -> u32 {
        let mut clear_count = 0;

        loop {
            let row_to_clear = self
                .cells
                .iter()
                .enumerate()
                .rev()
                .find(|(_, row)| row.iter().take(self.width).all(|cell| !cell.is_empty()));

            let Some((index_of_row_to_clear, _)) = row_to_clear else {
                break;
            };

            clear_count += 1;

            for row_to_shift in index_of_row_to_clear..self.height {
                self.cells.swap(row_to_shift, row_to_shift + 1);
            }

            self.cells[self.height] = [BoardCell::Empty; BOARD_DATA_WIDTH];
        }

        // for row in self.cells.iter_mut().rev().take(write) {
        //     *row = [BoardCell::Empty; BOARD_DATA_WIDTH];
        // }
        clear_count
    }
}
