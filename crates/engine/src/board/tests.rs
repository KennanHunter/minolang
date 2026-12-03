use super::*;
use crate::create_board;

fn fill_row(board: &mut Board, y: usize) {
    for x in 0..board.width {
        board.cells[y][x] = BoardCell::Piece(Piece::I);
    }
}

// --- create_board! macro ---

#[test_log::test]
fn macro_empty_board() {
    let board = create_board! {
        ++++
        ++++
        ++++
    };
    assert!(board.is_empty());
    assert_eq!(board.rows_top_to_bottom().count(), 3);
    assert_eq!(board.rows_top_to_bottom().next().unwrap().iter().count(), 4);
}

#[test_log::test]
fn macro_piece_cells() {
    let board = create_board! {
        +i++
        x++x
        ++zz
    };
    assert_eq!(board.read_cell(1, 2).unwrap(), BoardCell::Piece(Piece::I));
    assert_eq!(board.read_cell(0, 1).unwrap(), BoardCell::Garbage);
    assert_eq!(board.read_cell(3, 1).unwrap(), BoardCell::Garbage);
    assert_eq!(board.read_cell(2, 0).unwrap(), BoardCell::Piece(Piece::Z));
    assert_eq!(board.read_cell(3, 0).unwrap(), BoardCell::Piece(Piece::Z));
    assert!(board.read_cell(0, 0).unwrap().is_empty());
}

#[test_log::test]
fn macro_board_dimensions() {
    let board = create_board! {
        ++++
        ++++
        ++++
        ++++
    };
    assert_eq!(board.width(), 4);
    assert_eq!(board.height(), 4);
}

#[test_log::test]
fn macro_single_line_semicolons() {
    let board = create_board! { ++++; x++x; ++xx };

    assert_eq!(board.height(), 3);
    assert_eq!(board.width(), 4);
    assert_eq!(board.read_cell(0, 1).unwrap(), BoardCell::Garbage);
}

#[test_log::test]
fn macro_const_board() {
    const BOARD: Board = create_board! {
        +++++++++++++++
        ttttttttttttttt
    };
    assert!(!BOARD.is_empty());
    assert_eq!(BOARD.rows_top_to_bottom().count(), 2);
}

// --- BoardCell ---

#[test_log::test]
fn board_cell_is_empty() {
    assert!(BoardCell::Empty.is_empty());
    assert!(!BoardCell::Piece(Piece::I).is_empty());
    assert!(!BoardCell::Garbage.is_empty());
}

// --- Board::clear_lines ---

#[test_log::test]
fn clear_lines_empty_board() {
    let mut board = Board::new(10, 20);
    assert_eq!(board.clear_lines(), 0);
}

#[test_log::test]
fn clear_lines_partial_row_not_cleared() {
    let mut board = Board::new(10, 20);
    board.cells[19][0] = BoardCell::Piece(Piece::I);
    board.cells[19][1] = BoardCell::Piece(Piece::I);
    assert_eq!(board.clear_lines(), 0);
    assert!(!board.cells[19][0].is_empty());
}

#[test_log::test]
fn clear_lines_one_full_row() {
    let mut board = Board::new(10, 20);
    fill_row(&mut board, 19);
    assert_eq!(board.clear_lines(), 1);
    for x in 0..10 {
        assert!(board.cells[19][x].is_empty());
    }
}

#[test_log::test]
fn clear_lines_multiple_full_rows() {
    let mut board = Board::new(10, 20);
    fill_row(&mut board, 17);
    fill_row(&mut board, 18);
    fill_row(&mut board, 19);
    assert_eq!(board.clear_lines(), 3);
    for y in 0..20 {
        for x in 0..10 {
            assert!(
                board.cells[y][x].is_empty(),
                "cell [{y}][{x}] should be empty"
            );
        }
    }
}

#[test_log::test]
fn clear_lines_shifts_rows_down() {
    let mut board = Board::new(10, 20);
    // Marker piece above two full rows (y=0 is bottom)
    board.cells[2][0] = BoardCell::Piece(Piece::T);
    fill_row(&mut board, 0);
    fill_row(&mut board, 1);
    assert_eq!(board.clear_lines(), 2);
    assert_eq!(board.cells[0][0], BoardCell::Piece(Piece::T));
    assert!(board.cells[1][0].is_empty());
    assert!(board.cells[2][0].is_empty());
}

#[test_log::test]
fn clear_lines_ignores_cells_outside_width() {
    let mut board = Board::new(4, 10);
    // Fill only the board width; leave extra data columns untouched
    fill_row(&mut board, 9);
    // Set a cell outside the board width — this row should still be considered full
    board.cells[9][5] = BoardCell::Garbage;
    assert_eq!(board.clear_lines(), 1);
}

// --- ReadCell for Board ---

#[test_log::test]
fn board_read_cell_empty() {
    let board = Board::new(10, 20);
    assert_eq!(board.read_cell(0, 0).unwrap(), BoardCell::Empty);
}

#[test_log::test]
fn board_read_cell_piece() {
    let mut board = Board::new(10, 20);
    board.cells[5][3] = BoardCell::Piece(Piece::S);
    assert_eq!(board.read_cell(3, 5).unwrap(), BoardCell::Piece(Piece::S));
}

#[test_log::test]
fn board_read_cell_x_out_of_bounds() {
    let board = Board::new(10, 20);
    assert!(matches!(
        board.read_cell(10, 0),
        Err(BoardReadError::XDimensionOutOfBounds {
            requested_dimension: 10,
            ..
        })
    ));
}

#[test_log::test]
fn board_read_cell_y_out_of_bounds() {
    let board = Board::new(10, 20);
    assert!(matches!(
        board.read_cell(0, 20),
        Err(BoardReadError::YDimensionOutOfBounds {
            requested_dimension: 20,
            ..
        })
    ));
}

#[test_log::test]
fn board_occupied_empty_cell() {
    let board = Board::new(10, 20);
    assert!(!board.occupied(0, 0));
}

#[test_log::test]
fn board_occupied_piece_cell() {
    let mut board = Board::new(10, 20);
    board.cells[3][7] = BoardCell::Piece(Piece::Z);
    assert!(board.occupied(7, 3));
}

#[test_log::test]
fn board_occupied_out_of_bounds_returns_false() {
    let board = Board::new(10, 20);
    assert!(!board.occupied(100, 100));
}

// --- Board::section ---

#[test_log::test]
fn board_section_valid() {
    let board = Board::new(10, 20);
    assert!(board.section(0, 0, 4, 4).is_ok());
}

#[test_log::test]
fn board_section_exact_bounds() {
    let board = Board::new(10, 20);
    assert!(board.section(0, 0, 20, 10).is_ok());
}

#[test_log::test]
fn board_section_x_out_of_bounds() {
    let board = Board::new(10, 20);
    assert!(matches!(
        board.section(5, 0, 4, 6),
        Err(BoardReadError::XDimensionOutOfBounds {
            requested_dimension: 11,
            ..
        })
    ));
}

#[test_log::test]
fn board_section_y_out_of_bounds() {
    let board = Board::new(10, 20);
    assert!(matches!(
        board.section(0, 18, 4, 4),
        Err(BoardReadError::YDimensionOutOfBounds {
            requested_dimension: 22,
            ..
        })
    ));
}

// --- ReadCell for BoardSection ---

#[test_log::test]
fn section_read_cell_translates_coords() {
    let mut board = Board::new(10, 20);
    board.cells[3][5] = BoardCell::Piece(Piece::J);
    // section origin at (x=2, y=1); relative (3,2) -> absolute (5,3)
    let section = board.section(2, 1, 5, 6).unwrap();
    assert_eq!(section.read_cell(3, 2).unwrap(), BoardCell::Piece(Piece::J));
}

#[test_log::test]
fn section_read_cell_x_out_of_bounds() {
    let board = Board::new(10, 20);
    let section = board.section(0, 0, 4, 4).unwrap();
    assert!(matches!(
        section.read_cell(4, 0),
        Err(BoardReadError::XDimensionOutOfBounds { .. })
    ));
}

#[test_log::test]
fn section_read_cell_y_out_of_bounds() {
    let board = Board::new(10, 20);
    let section = board.section(0, 0, 4, 4).unwrap();
    assert!(matches!(
        section.read_cell(0, 4),
        Err(BoardReadError::YDimensionOutOfBounds { .. })
    ));
}

#[test_log::test]
fn section_occupied() {
    let mut board = Board::new(10, 20);
    board.cells[2][4] = BoardCell::Piece(Piece::L);
    // section origin at (x=3, y=1); relative (1,1) -> absolute (4,2)
    let section = board.section(3, 1, 4, 4).unwrap();
    assert!(section.occupied(1, 1));
    assert!(!section.occupied(0, 0));
}

// --- Board::is_empty / BoardSection::is_empty ---

#[test_log::test]
fn board_is_empty_fresh() {
    assert!(Board::new(10, 20).is_empty());
}

#[test_log::test]
fn board_is_empty_with_piece() {
    let mut board = Board::new(10, 20);
    board.cells[0][0] = BoardCell::Piece(Piece::I);
    assert!(!board.is_empty());
}

#[test_log::test]
fn section_is_empty() {
    let mut board = Board::new(10, 20);
    board.cells[0][0] = BoardCell::Piece(Piece::I);
    // Section that doesn't include (0,0) is still empty
    let section = board.section(1, 0, 4, 4).unwrap();
    assert!(section.is_empty());
    // Section that includes (0,0) is not empty
    let section2 = board.section(0, 0, 4, 4).unwrap();
    assert!(!section2.is_empty());
}

// --- Board::rows / Row::iter ---

#[test_log::test]
fn rows_count_matches_height() {
    let board = Board::new(10, 20);
    assert_eq!(board.rows_top_to_bottom().count(), 20);
}

#[test_log::test]
fn row_iter_count_matches_width() {
    let board = Board::new(10, 20);
    let row = board.rows_top_to_bottom().next().unwrap();
    assert_eq!(row.iter().count(), 10);
}

#[test_log::test]
fn rows_yields_correct_cells() {
    let mut board = Board::new(10, 20);
    board.cells[16][5] = BoardCell::Piece(Piece::T);
    let row: Vec<BoardCell> = board.rows_top_to_bottom().nth(3).unwrap().iter().collect();
    assert_eq!(row[5], BoardCell::Piece(Piece::T));
    assert_eq!(row[0], BoardCell::Empty);
}

#[test_log::test]
fn section_rows_respect_offsets() {
    let mut board = Board::new(10, 20);
    // Absolute (x=5, y=3) -> section origin (x=2, y=1) -> relative (3, 2)
    board.cells[3][5] = BoardCell::Piece(Piece::J);
    let section = board.section(2, 1, 5, 6).unwrap();
    assert_eq!(section.rows_top_to_bottom().count(), 5);
    let row: Vec<BoardCell> = section
        .rows_top_to_bottom()
        .nth(2)
        .unwrap()
        .iter()
        .collect();
    assert_eq!(row.len(), 6);
    assert_eq!(row[3], BoardCell::Piece(Piece::J));
}

// --- BoardSection::section (nested) ---

#[test_log::test]
fn nested_section_translates_coords() {
    let mut board = Board::new(10, 20);
    board.cells[5][7] = BoardCell::Piece(Piece::O);
    // outer origin (x=2, y=3); inner offset (x=3, y=1) -> absolute origin (x=5, y=4)
    // inner.read_cell(2, 1) -> absolute (x=7, y=5) ✓
    let outer = board.section(2, 3, 10, 8).unwrap();
    let inner = outer.section(3, 1, 5, 4);
    assert_eq!(inner.read_cell(2, 1).unwrap(), BoardCell::Piece(Piece::O));
}

#[test_log::test]
fn nested_section_out_of_bounds() {
    let board = Board::new(10, 20);
    let outer = board.section(0, 0, 10, 6).unwrap();
    let inner = outer.section(2, 2, 4, 4);
    assert!(matches!(
        inner.read_cell(4, 0),
        Err(BoardReadError::XDimensionOutOfBounds { .. })
    ));
}
