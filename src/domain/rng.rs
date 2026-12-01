use std::collections::VecDeque;

use rand::SeedableRng;
use rand::rngs::StdRng;
use rand::seq::SliceRandom;

use super::piece::PieceType;

pub trait PieceRng {
    fn next_piece(&mut self) -> PieceType;
}

/// A random generator that a copy of a game does not share.
///
/// `StdRng` cannot be cloned. A game is only copied to try a move out, where
/// the field and the visible queue matter and later random draws do not, so
/// the copy gets a fixed generator of its own.
#[derive(Debug)]
pub struct OwnRng(pub StdRng);

impl Clone for OwnRng {
    fn clone(&self) -> Self {
        Self(StdRng::seed_from_u64(0))
    }
}

#[derive(Debug, Clone)]
pub struct BagRng {
    rng: OwnRng,
    bag: VecDeque<PieceType>,
}

impl BagRng {
    pub fn new(seed: u64) -> Self {
        let mut rng = StdRng::seed_from_u64(seed);
        let mut bag = VecDeque::new();
        refill_bag(&mut rng, &mut bag);
        Self {
            rng: OwnRng(rng),
            bag,
        }
    }
}

impl PieceRng for BagRng {
    fn next_piece(&mut self) -> PieceType {
        if self.bag.is_empty() {
            refill_bag(&mut self.rng.0, &mut self.bag);
        }
        self.bag.pop_front().unwrap_or(PieceType::I)
    }
}

fn refill_bag(rng: &mut StdRng, bag: &mut VecDeque<PieceType>) {
    let mut pieces = PieceType::ALL;
    pieces.shuffle(rng);
    for p in pieces {
        bag.push_back(p);
    }
}

pub fn random_seed() -> u64 {
    rand::random::<u64>()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bag_contains_all_pieces() {
        let mut rng = BagRng::new(1234);
        let mut seen = std::collections::HashSet::new();
        for _ in 0..7 {
            seen.insert(rng.next_piece());
        }
        assert_eq!(seen.len(), 7);
    }
}
