use super::*;
use crate::board::{Board, BoardCell};
use crate::piece::Piece;
use engine_macros::create_board;

fn k(piece: Piece, from: Orientation, to: Orientation) -> Vec<Kick> {
    kicks(piece, from, to).collect()
}

// --- Orientation transitions ---

#[test_log::test]
fn clockwise_cycle() {
    use Orientation::*;
    assert_eq!(North.clockwise(), East);
    assert_eq!(East.clockwise(), South);
    assert_eq!(South.clockwise(), West);
    assert_eq!(West.clockwise(), North);
}

#[test_log::test]
fn counter_clockwise_cycle() {
    use Orientation::*;
    assert_eq!(North.counter_clockwise(), West);
    assert_eq!(West.counter_clockwise(), South);
    assert_eq!(South.counter_clockwise(), East);
    assert_eq!(East.counter_clockwise(), North);
}

#[test_log::test]
fn cw_ccw_are_inverses() {
    for &o in &Orientation::ALL {
        assert_eq!(o.clockwise().counter_clockwise(), o);
        assert_eq!(o.counter_clockwise().clockwise(), o);
    }
}

#[test_log::test]
fn flip_is_involution() {
    for &o in &Orientation::ALL {
        assert_eq!(o.flip().flip(), o);
    }
}

#[test_log::test]
fn flip_matches_two_clockwise_rotations() {
    for &o in &Orientation::ALL {
        assert_eq!(o.clockwise().clockwise(), o.flip());
    }
}

// --- JLSTZ kicks (verified against the published SRS kick table) ---
//
// Derivation: from_offset[i] - to_offset[i].
// North and South offsets are all (0,0), so kicks to/from those states equal
// the negated East or West offset row directly.

#[test_log::test]
fn jlstz_north_to_east() {
    // North (0,0)×5  minus  East offsets
    assert_eq!(
        k(Piece::T, Orientation::North, Orientation::East),
        vec![(0, 0), (-1, 0), (-1, 1), (0, -2), (-1, -2)]
    );
}

#[test_log::test]
fn jlstz_east_to_north() {
    assert_eq!(
        k(Piece::T, Orientation::East, Orientation::North),
        vec![(0, 0), (1, 0), (1, -1), (0, 2), (1, 2)]
    );
}

#[test_log::test]
fn jlstz_east_to_south() {
    // South offsets are all (0,0), so this equals the East offset row.
    assert_eq!(
        k(Piece::T, Orientation::East, Orientation::South),
        vec![(0, 0), (1, 0), (1, -1), (0, 2), (1, 2)]
    );
}

#[test_log::test]
fn jlstz_south_to_east() {
    assert_eq!(
        k(Piece::T, Orientation::South, Orientation::East),
        vec![(0, 0), (-1, 0), (-1, 1), (0, -2), (-1, -2)]
    );
}

#[test_log::test]
fn jlstz_south_to_west() {
    // South (0,0)×5  minus  West offsets
    assert_eq!(
        k(Piece::T, Orientation::South, Orientation::West),
        vec![(0, 0), (1, 0), (1, 1), (0, -2), (1, -2)]
    );
}

#[test_log::test]
fn jlstz_west_to_south() {
    assert_eq!(
        k(Piece::T, Orientation::West, Orientation::South),
        vec![(0, 0), (-1, 0), (-1, -1), (0, 2), (-1, 2)]
    );
}

#[test_log::test]
fn jlstz_west_to_north() {
    // North and South offsets are identical, so West→North == West→South.
    assert_eq!(
        k(Piece::T, Orientation::West, Orientation::North),
        vec![(0, 0), (-1, 0), (-1, -1), (0, 2), (-1, 2)]
    );
}

#[test_log::test]
fn jlstz_north_to_west() {
    assert_eq!(
        k(Piece::T, Orientation::North, Orientation::West),
        vec![(0, 0), (1, 0), (1, 1), (0, -2), (1, -2)]
    );
}

// Same offset data for all JLSTZ pieces.
#[test_log::test]
fn jlstz_kicks_same_for_all_pieces() {
    for &o in &Orientation::ALL {
        let next = o.clockwise();
        for &piece in &[Piece::J, Piece::L, Piece::S, Piece::Z] {
            assert_eq!(k(Piece::T, o, next), k(piece, o, next));
        }
    }
}

// --- I piece kicks ---

#[test_log::test]
fn i_north_to_east() {
    // from North: (0,0),(-1,0),(2,0),(-1,0),(2,0)
    // to   East:  (-1,0),(0,0),(0,0),(0,1),(0,-2)
    // diff:        (1,0),(-1,0),(2,0),(-1,-1),(2,2)
    assert_eq!(
        k(Piece::I, Orientation::North, Orientation::East),
        vec![(1, 0), (-1, 0), (2, 0), (-1, -1), (2, 2)]
    );
}

#[test_log::test]
fn i_east_to_north() {
    assert_eq!(
        k(Piece::I, Orientation::East, Orientation::North),
        vec![(-1, 0), (1, 0), (-2, 0), (1, 1), (-2, -2)]
    );
}

#[test_log::test]
fn i_east_to_south() {
    // from East:  (-1,0),(0,0),(0,0),(0,1),(0,-2)
    // to   South: (-1,1),(1,1),(-2,1),(1,0),(-2,0)
    // diff:        (0,-1),(-1,-1),(2,-1),(-1,1),(2,-2)
    assert_eq!(
        k(Piece::I, Orientation::East, Orientation::South),
        vec![(0, -1), (-1, -1), (2, -1), (-1, 1), (2, -2)]
    );
}

#[test_log::test]
fn i_south_to_east() {
    assert_eq!(
        k(Piece::I, Orientation::South, Orientation::East),
        vec![(0, 1), (1, 1), (-2, 1), (1, -1), (-2, 2)]
    );
}

#[test_log::test]
fn i_south_to_west() {
    // from South: (-1,1),(1,1),(-2,1),(1,0),(-2,0)
    // to   West:  (0,1),(0,1),(0,1),(0,-1),(0,2)
    // diff:        (-1,0),(1,0),(-2,0),(1,1),(-2,-2)
    assert_eq!(
        k(Piece::I, Orientation::South, Orientation::West),
        vec![(-1, 0), (1, 0), (-2, 0), (1, 1), (-2, -2)]
    );
}

#[test_log::test]
fn i_west_to_south() {
    assert_eq!(
        k(Piece::I, Orientation::West, Orientation::South),
        vec![(1, 0), (-1, 0), (2, 0), (-1, -1), (2, 2)]
    );
}

#[test_log::test]
fn i_west_to_north() {
    // from West:  (0,1),(0,1),(0,1),(0,-1),(0,2)
    // to   North: (0,0),(-1,0),(2,0),(-1,0),(2,0)
    // diff:        (0,1),(1,1),(-2,1),(1,-1),(-2,2)
    assert_eq!(
        k(Piece::I, Orientation::West, Orientation::North),
        vec![(0, 1), (1, 1), (-2, 1), (1, -1), (-2, 2)]
    );
}

#[test_log::test]
fn i_north_to_west() {
    assert_eq!(
        k(Piece::I, Orientation::North, Orientation::West),
        vec![(0, -1), (-1, -1), (2, -1), (-1, 1), (2, -2)]
    );
}

// --- O piece kicks (one kick per rotation, used to correct the spawn wobble) ---

#[test_log::test]
fn o_has_exactly_one_kick_per_rotation() {
    for &from in &Orientation::ALL {
        for &to in &Orientation::ALL {
            assert_eq!(kicks(Piece::O, from, to).count(), 1);
        }
    }
}

#[test_log::test]
fn o_north_to_east() {
    // (0,0) - (0,-1) = (0,1)
    assert_eq!(
        k(Piece::O, Orientation::North, Orientation::East),
        vec![(0, 1)]
    );
}

#[test_log::test]
fn o_east_to_south() {
    // (0,-1) - (-1,-1) = (1,0)
    assert_eq!(
        k(Piece::O, Orientation::East, Orientation::South),
        vec![(1, 0)]
    );
}

#[test_log::test]
fn o_south_to_west() {
    // (-1,-1) - (-1,0) = (0,-1)
    assert_eq!(
        k(Piece::O, Orientation::South, Orientation::West),
        vec![(0, -1)]
    );
}

#[test_log::test]
fn o_west_to_north() {
    // (-1,0) - (0,0) = (-1,0)
    assert_eq!(
        k(Piece::O, Orientation::West, Orientation::North),
        vec![(-1, 0)]
    );
}

#[test_log::test]
fn o_clockwise_roundtrip_sums_to_zero() {
    let rotations = [
        (Orientation::North, Orientation::East),
        (Orientation::East, Orientation::South),
        (Orientation::South, Orientation::West),
        (Orientation::West, Orientation::North),
    ];
    let sum = rotations
        .iter()
        .map(|&(from, to)| k(Piece::O, from, to)[0])
        .fold((0, 0), |(ax, ay), (x, y)| (ax + x, ay + y));
    assert_eq!(sum, (0, 0));
}

// --- Symmetry: rotating back cancels the forward kick ---

#[test_log::test]
fn forward_and_back_kicks_are_negatives() {
    let pairs = [
        (Orientation::North, Orientation::East),
        (Orientation::East, Orientation::South),
        (Orientation::South, Orientation::West),
    ];
    for piece in Piece::ALL {
        for &(a, b) in &pairs {
            let fwd: Vec<_> = kicks(piece, a, b).collect();
            let rev: Vec<_> = kicks(piece, b, a).collect();
            assert_eq!(fwd.len(), rev.len());
            for (&(fx, fy), (rx, ry)) in fwd.iter().zip(rev) {
                assert_eq!((-fx, -fy), (rx, ry));
            }
        }
    }
}

// TODO: move this to be a test of game state?
// #[test_log::test]
// fn simple_t_spin() {
//     let a: Board = create_board! {
//         ++++++;
//         +ss++j;
//         ss+++j;
//         iii+jj;
//     };

//     eprintln!("Display board:\n{}", a.to_string());

//     let a_section = a
//         .section(0, 0, 3, 3)
//         .expect("Should be able to take section of board");

//     eprintln!("Display section:\n{}", a_section.to_string());

//     todo!(
//         "spawn t piece with center (3, 1) orientation east, rotate clockwise, and check if the lines have cleared"
//     )
// }
