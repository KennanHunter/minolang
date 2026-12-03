use crate::events::{OutputEvent, RecordedEvent};
use crate::piece::Piece;
use crate::randomizer::{Randomizer, SevenBag};

pub trait PieceSource: Send + Sync {
    fn next_piece(&mut self) -> Piece;
    fn peek_pieces(&self) -> Box<dyn Iterator<Item = &Piece> + '_>;
}

/// Live-play source: wraps any `Randomizer` (typically `SevenBag`).
pub struct RandomizerSource(pub Box<dyn Randomizer>);

impl PieceSource for RandomizerSource {
    fn next_piece(&mut self) -> Piece {
        self.0.next_piece()
    }

    fn peek_pieces(&self) -> Box<dyn Iterator<Item = &Piece> + '_> {
        self.0.peek_pieces()
    }
}

/// Scripted source: hands out a pre-authored piece sequence in order.
/// Used by lessons that want a deterministic queue.
///
/// When the sequence runs out, keeps producing the last piece so the
/// game keeps running rather than panicking; lesson scripts typically
/// finish before the sequence is exhausted.
pub struct ScriptedSource {
    pieces: Vec<Piece>,
    index: usize,
}

impl ScriptedSource {
    pub fn new(pieces: Vec<Piece>) -> Self {
        ScriptedSource { pieces, index: 0 }
    }
}

impl PieceSource for ScriptedSource {
    fn next_piece(&mut self) -> Piece {
        let p = self
            .pieces
            .get(self.index)
            .copied()
            .or_else(|| self.pieces.last().copied())
            .unwrap_or(Piece::I);
        if self.index < self.pieces.len() {
            self.index += 1;
        }
        p
    }

    fn peek_pieces(&self) -> Box<dyn Iterator<Item = &Piece> + '_> {
        Box::new(self.pieces[self.index.min(self.pieces.len())..].iter())
    }
}

/// Replay source: piece sequence pre-extracted from a recorded event log.
/// Used for the replay queue display; does not drive board state directly.
pub struct ReplaySource {
    pieces: Vec<Piece>,
    index: usize,
}

impl ReplaySource {
    pub fn from_events(events: &[(u128, u8, RecordedEvent)], discriminant: u8) -> Self {
        let pieces = events
            .iter()
            .filter_map(|(_, d, e)| match e {
                RecordedEvent::OutputEvent(OutputEvent::PieceSpawn(p)) if *d == discriminant => {
                    Some(*p)
                }
                _ => None,
            })
            .collect();
        ReplaySource { pieces, index: 0 }
    }

    /// Advance the internal cursor to stay in sync after a piece is consumed.
    pub fn advance(&mut self) {
        if self.index < self.pieces.len() {
            self.index += 1;
        }
    }

    pub fn new_from_seed_advanced(seed: &str, pieces_consumed: usize) -> Self {
        let mut rng = SevenBag::new_with_seed(seed);
        let mut pieces = Vec::new();
        // Discard consumed pieces then collect the rest for peeking.
        for _ in 0..pieces_consumed {
            rng.next_piece();
        }
        // Collect enough for a reasonable queue display.
        let mut iter = rng.peek_pieces();
        for _ in 0..14 {
            if let Some(&p) = iter.next() {
                pieces.push(p);
            }
        }
        ReplaySource { pieces, index: 0 }
    }
}

impl PieceSource for ReplaySource {
    fn next_piece(&mut self) -> Piece {
        let p = self.pieces.get(self.index).copied().unwrap_or(Piece::I);
        self.index += 1;
        p
    }

    fn peek_pieces(&self) -> Box<dyn Iterator<Item = &Piece> + '_> {
        Box::new(self.pieces[self.index.min(self.pieces.len())..].iter())
    }
}
