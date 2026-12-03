use crate::board::pattern::parse_board_rows;
use crate::board::{BoardCell, ReadBoard};
use crate::events::{InputEvent, Metadata, MovementEvent, OutputEvent, RecordedEvent};
use crate::game_state::GameSession;
use crate::piece::Piece;

#[test_log::test]
fn game_state_hard_drop() {
    let mut game = GameSession::new_live(0);

    game.spawn_next_piece(0);
    assert!(game.active_piece().is_some());

    game.handle_input(0, InputEvent::Movement(MovementEvent::HardDrop));
    assert!(game.active_piece().is_none());
}

#[test_log::test]
fn game_state_movement() {
    let mut game = GameSession::new_live(0);
    game.spawn_next_piece(0);

    game.handle_input(0, InputEvent::Movement(MovementEvent::Left));
    game.handle_input(0, InputEvent::Movement(MovementEvent::Right));
    game.handle_input(0, InputEvent::Movement(MovementEvent::Clockwise));
    game.handle_input(0, InputEvent::Movement(MovementEvent::Counterclockwise));
    game.handle_input(0, InputEvent::Movement(MovementEvent::SoftDrop));
    game.handle_input(0, InputEvent::Movement(MovementEvent::HardDrop));
}

#[test_log::test]
fn game_state_hold() {
    let mut game = GameSession::new_live(0);
    game.spawn_next_piece(0);

    game.handle_input(0, InputEvent::Movement(MovementEvent::SwapHold));
    assert!(game.active_piece().is_some());

    game.handle_input(0, InputEvent::Movement(MovementEvent::HardDrop));
}

#[test_log::test]
fn new_lesson_prefills_board_and_scripts_queue() {
    let board = parse_board_rows(&[
        "..........",
        "..........",
        "..........",
        "xxxxxx.xxx",
    ])
    .expect("pattern parses");
    let sequence = vec![Piece::L, Piece::J, Piece::T];

    let mut game = GameSession::new_lesson(board, sequence);

    // Board is preserved: bottom row has garbage everywhere except column 6.
    let b = game.board();
    assert_eq!(b.read_cell(0, 0).unwrap(), BoardCell::Garbage);
    assert_eq!(b.read_cell(6, 0).unwrap(), BoardCell::Empty);
    assert_eq!(b.read_cell(9, 0).unwrap(), BoardCell::Garbage);

    // Queue hands out the scripted sequence in order.
    game.spawn_next_piece(0);
    assert_eq!(game.active_piece().map(|s| s.piece), Some(Piece::L));

    game.handle_input(0, InputEvent::Movement(MovementEvent::HardDrop));
    game.spawn_next_piece(0);
    assert_eq!(game.active_piece().map(|s| s.piece), Some(Piece::J));

    game.handle_input(0, InputEvent::Movement(MovementEvent::HardDrop));
    game.spawn_next_piece(0);
    assert_eq!(game.active_piece().map(|s| s.piece), Some(Piece::T));
}

#[test_log::test]
fn record_remote_event_back_inserts_by_timestamp() {
    // Local seat 0, remote seat 1. Between two local inputs at t=100 and
    // t=300, the remote's own events arrive with older origin timestamps
    // (t=50, t=200) — record_remote_event must slot them into the sorted
    // position, not append at the tail.
    let mut game = GameSession::new_live(0);

    game.record_handling(100, 8, 0, 0, 0);

    game.record_remote_event(
        50,
        1,
        RecordedEvent::Metadata(Metadata::GameInitInfo {
            game_client: "test".to_owned(),
            game_version: "0.0".to_owned(),
            seed: "abcdefghijklmnop".to_owned(),
        }),
    );
    game.record_remote_event(
        200,
        1,
        RecordedEvent::OutputEvent(OutputEvent::PieceSpawn(Piece::I)),
    );
    game.record_handling(300, 8, 0, 0, 0);

    let timeline: Vec<(u128, u8)> = game
        .events()
        .iter()
        .map(|(t, d, _)| (*t, *d))
        .collect();
    // Local's GameInitInfo at t=0, then remote's at t=50, then local's
    // handling at t=100, remote's PieceSpawn at t=200, local's second
    // handling at t=300 — all sorted by timestamp.
    assert_eq!(
        timeline,
        vec![(0, 0), (50, 1), (100, 0), (200, 1), (300, 0)]
    );
}
