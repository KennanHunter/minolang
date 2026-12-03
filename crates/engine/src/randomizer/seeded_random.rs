use rand::RngCore;
use rapidhash::v3::{RapidSecrets, rapidhash_v3_seeded};

pub struct SeededRandom {
    secrets: RapidSecrets,
    counter: u64,
}

impl SeededRandom {
    pub fn new(seed: impl Into<String>) -> Self {
        Self {
            secrets: Self::secret_from_seed(seed),
            counter: 0,
        }
    }

    fn secret_from_seed(seed: impl Into<String>) -> RapidSecrets {
        let s: String = seed.into();

        // https://en.wikipedia.org/wiki/Fowler%E2%80%93Noll%E2%80%93Vo_hash_function
        let seed_u64 = s.as_bytes().iter().fold(0xcbf29ce484222325u64, |h, &b| {
            (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3)
        });

        RapidSecrets::seed(seed_u64)
    }

    pub fn set_seed(&mut self, seed: impl Into<String>) {
        self.secrets = Self::secret_from_seed(seed);
    }

    fn next_block(&mut self) -> u64 {
        let hash = rapidhash_v3_seeded(&self.counter.to_le_bytes(), &self.secrets);
        self.counter = self.counter.wrapping_add(1);
        hash
    }
}

impl RngCore for SeededRandom {
    fn next_u32(&mut self) -> u32 {
        self.next_block() as u32
    }

    fn next_u64(&mut self) -> u64 {
        self.next_block()
    }

    fn fill_bytes(&mut self, dst: &mut [u8]) {
        let mut remaining = dst;

        while !remaining.is_empty() {
            let block = self.next_block().to_le_bytes();
            let n = remaining.len().min(8);

            remaining[..n].copy_from_slice(&block[..n]);
            remaining = &mut remaining[n..];
        }
    }
}
