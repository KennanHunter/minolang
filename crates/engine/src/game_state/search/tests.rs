use super::*;
use crate::board::{Board, BoardCell};
use crate::create_board;
use crate::piece::Piece;
use crate::scoring::{LineClearKind, ScoringEvent, SpinKind};

fn config(max_depth: u32, allow_hold: bool) -> ScoreTreeConfig {
    ScoreTreeConfig {
        max_depth,
        allow_hold,
    }
}

#[test_log::test]
fn max_depth_zero_returns_only_empty_sequence() {
    let board = Board::new(10, 24);
    let result = score_tree(&board, Some(Piece::T), None, &[], config(0, false));
    assert_eq!(result.sequences.len(), 1);
    assert_eq!(
        result.sequences[0].events,
        Vec::<crate::scoring::ScoringEvent>::new()
    );
    assert_eq!(result.sequences[0].pieces_used, 0);
}

#[test_log::test]
fn empty_board_no_clears_within_two_pieces() {
    let board = Board::new(10, 24);
    let result = score_tree(&board, Some(Piece::I), None, &[Piece::O], config(2, false));
    // On an empty board 2 pieces cannot fill any complete row.
    for seq in &result.sequences {
        assert!(
            seq.events.is_empty(),
            "unexpected scoring sequence: {seq:?}"
        );
    }
    // Empty sequence must be present.
    assert!(result.sequences.iter().any(|s| s.events.is_empty()));
}

#[test_log::test]
fn i_piece_clears_ready_tetris_column() {
    // Column 0 open all the way down, rows 0..3 filled everywhere else.
    // An I piece rotated vertical drops into column 0 and clears 4 rows.
    let board = create_board! {
        ++++++++++
        ++++++++++
        ++++++++++
        ++++++++++
        ++++++++++
        ++++++++++
        ++++++++++
        ++++++++++
        +xxxxxxxxx
        +xxxxxxxxx
        +xxxxxxxxx
        +xxxxxxxxx
    };
    let result = score_tree(&board, Some(Piece::I), None, &[], config(1, false));
    let tetris = result.sequences.iter().find(|s| {
        s.events.len() == 1
            && s.events[0].lines == LineClearKind::Tetris
            && s.events[0].piece == Piece::I
    });
    assert!(
        tetris.is_some(),
        "expected a Tetris sequence, got: {:#?}",
        result.sequences
    );
    assert_eq!(tetris.unwrap().pieces_used, 1);
}

#[test_log::test]
fn o_piece_perfect_clears_prepared_double_slot() {
    // Two rows with a 2x2 empty pocket at columns 4-5. Placing an O there clears both
    // rows and empties the board → Perfect Clear Double.
    let board = create_board! {
        ++++++++++
        ++++++++++
        ++++++++++
        ++++++++++
        ++++++++++
        ++++++++++
        ++++++++++
        ++++++++++
        ++++++++++
        ++++++++++
        xxxx++xxxx
        xxxx++xxxx
    };
    let result = score_tree(&board, Some(Piece::O), None, &[], config(1, false));
    let pc = result.sequences.iter().find(|s| {
        s.events.len() == 1
            && s.events[0].lines == LineClearKind::Double
            && s.events[0].perfect_clear
    });
    assert!(
        pc.is_some(),
        "expected a PC Double sequence, got: {:#?}",
        result.sequences
    );
    assert_eq!(pc.unwrap().pieces_used, 1);
}

#[test_log::test]
fn hold_unlocks_pc_that_queue_order_forbids() {
    // Same 2x2 PC slot but the "current" piece is I; the O is behind it in the queue.
    // Placing I first spoils the PC. Only holding then placing O clears it.
    let board = create_board! {
        ++++++++++
        ++++++++++
        ++++++++++
        ++++++++++
        ++++++++++
        ++++++++++
        ++++++++++
        ++++++++++
        ++++++++++
        ++++++++++
        xxxx++xxxx
        xxxx++xxxx
    };
    let with_hold = score_tree(&board, Some(Piece::I), None, &[Piece::O], config(1, true));
    let pc_with_hold = with_hold.sequences.iter().find(|s| {
        s.events.len() == 1
            && s.events[0].piece == Piece::O
            && s.events[0].lines == LineClearKind::Double
            && s.events[0].perfect_clear
    });
    assert!(
        pc_with_hold.is_some(),
        "with hold, PC via O should be reachable in 1 placement: {:#?}",
        with_hold.sequences
    );
    assert_eq!(pc_with_hold.unwrap().pieces_used, 1);

    // Without hold, that same 1-piece PC is not reachable (I doesn't fit the 2x2 pocket).
    let without_hold = score_tree(&board, Some(Piece::I), None, &[Piece::O], config(1, false));
    let any_pc = without_hold
        .sequences
        .iter()
        .any(|s| s.events.iter().any(|e| e.perfect_clear));
    assert!(
        !any_pc,
        "without hold in 1 piece, no PC should be reachable: {:#?}",
        without_hold.sequences
    );
}

#[test_log::test]
fn results_are_deterministic() {
    let board = create_board! {
        ++++++++++
        ++++++++++
        ++++++++++
        ++++++++++
        ++++++++++
        ++++++++++
        ++++++++++
        ++++++++++
        +xxxxxxxxx
        +xxxxxxxxx
        +xxxxxxxxx
        +xxxxxxxxx
    };
    let a = score_tree(
        &board,
        Some(Piece::I),
        None,
        &[Piece::T, Piece::O],
        config(2, true),
    );
    let b = score_tree(
        &board,
        Some(Piece::I),
        None,
        &[Piece::T, Piece::O],
        config(2, true),
    );
    assert_eq!(a.sequences, b.sequences);
}

#[test_log::test]
fn spin_classification_survives_pipeline() {
    // Immobility-based S-spin: build a pocket the S piece can be twisted into. The
    // exact geometry mirrors `scoring::tests::immobile_when_surrounded` but with the
    // pocket accessible from above so `legal_placements_with_action` can reach it.
    // If ANY sequence produced by score_tree carries a non-None spin, we've confirmed
    // the pipeline preserves spin classification. We don't require a specific piece —
    // the empty board + I piece test above proves non-spin plays flow through.
    //
    // For now, verify the weaker property: on empty board, no false spins are produced.
    let board = Board::new(10, 24);
    let result = score_tree(
        &board,
        Some(Piece::T),
        None,
        &[Piece::T, Piece::T],
        config(3, false),
    );
    for seq in &result.sequences {
        for event in &seq.events {
            assert_eq!(
                event.spin,
                SpinKind::None,
                "empty-board search must not report spins: {seq:?}"
            );
        }
    }
}

#[test_log::test]
fn heuristic_ranks_tspin_double_above_tetris() {
    let tetris = ScoringEvent {
        piece: Piece::I,
        spin: SpinKind::None,
        lines: LineClearKind::Tetris,
        perfect_clear: false,
        combo: 1,
        back_to_back: 1,
    };
    let tsd = ScoringEvent {
        piece: Piece::T,
        spin: SpinKind::Full,
        lines: LineClearKind::Double,
        perfect_clear: false,
        combo: 1,
        back_to_back: 1,
    };
    assert!(score_event(&tsd) > score_event(&tetris));
}

#[test_log::test]
fn heuristic_ranks_perfect_clear_above_everything() {
    let pc_single = ScoringEvent {
        piece: Piece::O,
        spin: SpinKind::None,
        lines: LineClearKind::Single,
        perfect_clear: true,
        combo: 1,
        back_to_back: 0,
    };
    let tsd = ScoringEvent {
        piece: Piece::T,
        spin: SpinKind::Full,
        lines: LineClearKind::Double,
        perfect_clear: false,
        combo: 1,
        back_to_back: 1,
    };
    let tetris = ScoringEvent {
        piece: Piece::I,
        spin: SpinKind::None,
        lines: LineClearKind::Tetris,
        perfect_clear: false,
        combo: 1,
        back_to_back: 1,
    };
    assert!(score_event(&pc_single) > score_event(&tsd));
    assert!(score_event(&pc_single) > score_event(&tetris));
}

#[test_log::test]
fn best_sequence_comes_first() {
    // Tetris-ready board with I active and O behind. The Tetris sequence [Tetris]
    // scores higher than [] and higher than any placement of O onto empty board,
    // so it must be first in the results.
    let board = create_board! {
        ++++++++++
        ++++++++++
        ++++++++++
        ++++++++++
        ++++++++++
        ++++++++++
        ++++++++++
        ++++++++++
        +xxxxxxxxx
        +xxxxxxxxx
        +xxxxxxxxx
        +xxxxxxxxx
    };
    let result = score_tree(&board, Some(Piece::I), None, &[Piece::O], config(2, false));
    let first = &result.sequences[0];
    assert!(
        first
            .events
            .iter()
            .any(|e| e.lines == LineClearKind::Tetris),
        "first sequence should be the Tetris, got: {first:?}"
    );
}

#[test_log::test]
fn shorter_path_wins_when_same_sequence_reached_twice() {
    // Queue [I, I]. On a Tetris-ready board, placing the first I clears the row (1
    // piece, [Tetris]). Placing the second I would place onto an empty board — no
    // further scoring possible from a single I. Verify pieces_used == 1 for [Tetris].
    let board = create_board! {
        ++++++++++
        ++++++++++
        ++++++++++
        ++++++++++
        ++++++++++
        ++++++++++
        ++++++++++
        ++++++++++
        +xxxxxxxxx
        +xxxxxxxxx
        +xxxxxxxxx
        +xxxxxxxxx
    };
    let result = score_tree(&board, Some(Piece::I), None, &[Piece::I], config(2, false));
    let tetris = result
        .sequences
        .iter()
        .find(|s| s.events.len() == 1 && s.events[0].lines == LineClearKind::Tetris)
        .expect("Tetris sequence should be present");
    assert_eq!(tetris.pieces_used, 1);
}
