pub mod seeded_random;

use crate::piece::Piece;
use crate::randomizer::seeded_random::SeededRandom;
use rand::seq::SliceRandom;

/// Something that produces a stream of pieces.
pub trait Randomizer: Send + Sync {
    /// Take the next piece out of the queue.
    fn next_piece(&mut self) -> Piece;

    /// Look at the pieces currently queued up, in the order they will appear.
    fn peek_pieces(&self) -> Box<dyn Iterator<Item = &Piece> + '_>;
}

/// each bag contains every piece exactly once, shuffled
pub struct SevenBag {
    randomizer: SeededRandom,
    current_bag: [Piece; 7],
    next_bag: [Piece; 7],
    index: usize,
}

impl SevenBag {
    pub fn new_with_seed(seed: impl Into<String>) -> Self {
        let mut bag = SevenBag {
            randomizer: SeededRandom::new(seed),
            current_bag: Piece::ALL,
            next_bag: Piece::ALL,
            index: 0,
        };
        bag.generate_new_next_bag();

        bag.current_bag.shuffle(&mut bag.randomizer);

        bag
    }

    pub fn generate_new_next_bag(&mut self) {
        self.current_bag = self.next_bag;
        self.next_bag = Piece::ALL;
        // TODO: use proper seeded random
        self.next_bag.shuffle(&mut self.randomizer);
    }
}

impl Randomizer for SevenBag {
    fn next_piece(&mut self) -> Piece {
        if self.index >= self.current_bag.len() {
            self.generate_new_next_bag();
            self.index = 0;
        }

        let res: Piece = *self
            .current_bag
            .get(self.index)
            .expect("7 bag index should not be able to exceed bag size");

        self.index += 1;

        res
    }

    fn peek_pieces(&self) -> Box<dyn Iterator<Item = &Piece> + '_> {
        Box::new(core::iter::Iterator::chain(
            self.current_bag.iter().skip(self.index),
            self.next_bag.iter(),
        ))
    }
}
