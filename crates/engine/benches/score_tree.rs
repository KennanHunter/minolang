//! Benches the sequence-BFS search.
//!
//! The doc comment on `ScoreTreeConfig` calls out `max_depth`: 3 is snappy,
//! 4 is seconds-slow, 5+ is offline-only. We bench depths 1–3 with and
//! without hold across two starting boards. Depth-4 is included without
//! hold on an empty board only — enough to guard the "seconds-slow" upper
//! bound from regressing to minutes-slow without exploding CI time.

use criterion::{Criterion, black_box, criterion_group, criterion_main};
use engine::board::{Board, BoardCell};
use engine::create_board;
use engine::game_state::search::{ScoreTreeConfig, score_tree};
use engine::piece::Piece;

fn empty_board() -> Board {
    Board::new(10, 24)
}

// Two rows partially filled — enough surface variation to steer the BFS but
// still leaves plenty of empty space above so most placements are legal.
fn shallow_stack_board() -> Board {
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
        ++++++++++
        ++++++++++
        ++++++++++
        ++++++++++
        xx+xxxxxxx
        xxxxx+xxxx
    }
}

const QUEUE_LZS: [Piece; 5] = [Piece::L, Piece::Z, Piece::S, Piece::J, Piece::T];

fn bench_score_tree_by_depth(c: &mut Criterion) {
    let fixtures: [(&str, Board); 2] = [
        ("empty", empty_board()),
        ("shallow_stack", shallow_stack_board()),
    ];

    for (label, board) in &fixtures {
        for allow_hold in [false, true] {
            let hold_tag = if allow_hold { "hold" } else { "no_hold" };
            let mut group = c.benchmark_group(format!("score_tree/{label}/{hold_tag}"));
            // Depths 4+ are only meaningful without hold on an empty board (see
            // the module doc). Cap this loop at 3 to keep every configuration
            // finishing well under a second per iteration.
            for depth in [1u32, 2, 3] {
                group.bench_function(format!("depth_{depth}"), |b| {
                    b.iter(|| {
                        score_tree(
                            black_box(board),
                            black_box(Some(Piece::I)),
                            black_box(None),
                            black_box(&QUEUE_LZS),
                            black_box(ScoreTreeConfig {
                                max_depth: depth,
                                allow_hold,
                            }),
                        )
                    });
                });
            }
            group.finish();
        }
    }
}

fn bench_score_tree_upper_bound(c: &mut Criterion) {
    // Guards the "seconds-slow" ceiling for depth 4 on an empty board with
    // no hold — the configuration the doc comment calls out as the practical
    // native limit. Sample size dropped to 10 so wall-clock stays bounded.
    let board = empty_board();
    let mut group = c.benchmark_group("score_tree/upper_bound");
    group.sample_size(10);
    group.bench_function("empty/no_hold/depth_4", |b| {
        b.iter(|| {
            score_tree(
                black_box(&board),
                black_box(Some(Piece::I)),
                black_box(None),
                black_box(&QUEUE_LZS),
                black_box(ScoreTreeConfig {
                    max_depth: 4,
                    allow_hold: false,
                }),
            )
        });
    });
    group.finish();
}

criterion_group!(
    benches,
    bench_score_tree_by_depth,
    bench_score_tree_upper_bound,
);
criterion_main!(benches);
