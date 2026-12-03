//! Benches the placement-reachability search.
//!
//! Three board fixtures cover the interesting cases: an empty board (widest
//! branching factor, deepest soft-drop chains), a mid-height flat stack
//! (typical mid-game — less soft-drop depth, same lateral fan-out), and a
//! "Tetris well" (one open column plus filled surface — narrow feasible
//! region but many rotation/kick attempts that all fail). All seven pieces
//! are exercised per fixture because rotation state count and kick tables
//! differ per piece.

use criterion::{Criterion, black_box, criterion_group, criterion_main};
use engine::board::{Board, BoardCell};
use engine::create_board;
use engine::game_state::search::{legal_placements, legal_placements_with_action};
use engine::piece::Piece;

fn empty_board() -> Board {
    Board::new(10, 24)
}

fn mid_stack_board() -> Board {
    create_board! {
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
        ++++++++++
        ++++++++++
        ++++++++++
        ++++++++++
        ++++x+++++
        +++xxx++++
        ++xx+xx+++
        +xxx+xxx++
        xxx+++xxxx
        xx+++++xxx
        x++++++xxx
        x+++++xxxx
        ++++xxxxxx
        +++xxxxxxx
    }
}

fn tetris_well_board() -> Board {
    create_board! {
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
        +xxxxxxxxx
        +xxxxxxxxx
    }
}

fn bench_legal_placements(c: &mut Criterion) {
    let fixtures: [(&str, Board); 3] = [
        ("empty", empty_board()),
        ("mid_stack", mid_stack_board()),
        ("tetris_well", tetris_well_board()),
    ];

    for (label, board) in &fixtures {
        let mut group = c.benchmark_group(format!("legal_placements/{label}"));
        for piece in Piece::ALL {
            group.bench_function(format!("{piece:?}"), |b| {
                b.iter(|| legal_placements(black_box(board), black_box(piece)));
            });
        }
        group.finish();
    }
}

fn bench_legal_placements_with_action(c: &mut Criterion) {
    let fixtures: [(&str, Board); 3] = [
        ("empty", empty_board()),
        ("mid_stack", mid_stack_board()),
        ("tetris_well", tetris_well_board()),
    ];

    for (label, board) in &fixtures {
        let mut group = c.benchmark_group(format!("legal_placements_with_action/{label}"));
        for piece in Piece::ALL {
            group.bench_function(format!("{piece:?}"), |b| {
                b.iter(|| legal_placements_with_action(black_box(board), black_box(piece)));
            });
        }
        group.finish();
    }
}

criterion_group!(
    benches,
    bench_legal_placements,
    bench_legal_placements_with_action,
);
criterion_main!(benches);
