//! Fixed-size sample block feeding for streaming recognition.

/// Sample rate expected by the streaming recognizer.
pub const SAMPLE_RATE_HZ: u32 = 16_000;

/// Samples in one 640 ms recognition block at [`SAMPLE_RATE_HZ`].
pub const BLOCK_SAMPLES: usize = 10_240;

/// Regroups arbitrary 16 kHz sample chunks into fixed [`BLOCK_SAMPLES`] blocks.
#[derive(Debug, Default)]
pub struct BlockFeeder {
    pending: Vec<f32>,
}

impl BlockFeeder {
    /// Creates an empty feeder.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Appends `samples` and passes every complete block to `on_block`, in order.
    ///
    /// A trailing partial block is kept for the next call; at most
    /// [`BLOCK_SAMPLES`] minus one samples stay pending.
    pub fn push(&mut self, samples: &[f32], mut on_block: impl FnMut(&[f32])) {
        let mut rest = samples;
        let needed = BLOCK_SAMPLES - self.pending.len();
        if rest.len() < needed {
            self.pending.extend_from_slice(rest);
            return;
        }
        self.pending.extend_from_slice(&rest[..needed]);
        rest = &rest[needed..];
        on_block(&self.pending);
        self.pending.clear();
        let (blocks, remainder) = rest.as_chunks::<BLOCK_SAMPLES>();
        for block in blocks {
            on_block(block);
        }
        self.pending.extend_from_slice(remainder);
    }

    /// Emits the non-empty trailing remainder as the last block and clears state.
    pub fn finish(&mut self, mut on_block: impl FnMut(&[f32])) {
        if self.pending.is_empty() {
            return;
        }
        on_block(&self.pending);
        self.pending.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn samples(len: usize) -> Vec<f32> {
        (0..len).map(|index| index as f32).collect()
    }

    fn feed_in_chunks(input: &[f32], sizes: &[usize]) -> Vec<Vec<f32>> {
        let mut feeder = BlockFeeder::new();
        let mut blocks = Vec::new();
        let mut offset = 0;
        let mut index = 0;
        while offset < input.len() {
            let step = sizes[index % sizes.len()];
            let end = (offset + step).min(input.len());
            feeder.push(&input[offset..end], |block| blocks.push(block.to_vec()));
            offset = end;
            index += 1;
        }
        feeder.finish(|block| blocks.push(block.to_vec()));
        blocks
    }

    #[test]
    fn arbitrary_chunk_splits_match_one_shot() {
        let input = samples(3 * BLOCK_SAMPLES + 500);
        let one_shot = feed_in_chunks(&input, &[input.len()]);
        for sizes in [
            &[1][..],
            &[7, 100, 1_023, 4_096][..],
            &[BLOCK_SAMPLES - 1, 1][..],
            &[15_000, 333][..],
        ] {
            let chunked = feed_in_chunks(&input, sizes);
            assert_eq!(chunked, one_shot, "sizes {sizes:?}");
        }
        let flat: Vec<f32> = one_shot.into_iter().flatten().collect();
        assert_eq!(flat, input);
        assert_eq!(flat.len(), 3 * BLOCK_SAMPLES + 500);
    }

    #[test]
    fn exact_multiple_leaves_no_remainder() {
        let input = samples(2 * BLOCK_SAMPLES);
        let mut feeder = BlockFeeder::new();
        let mut blocks = Vec::new();
        feeder.push(&input, |block| blocks.push(block.to_vec()));
        feeder.finish(|block| blocks.push(block.to_vec()));
        assert_eq!(blocks.len(), 2);
        assert!(blocks.iter().all(|block| block.len() == BLOCK_SAMPLES));
    }

    #[test]
    fn remainder_is_flushed_once_and_state_is_cleared() {
        let input = samples(BLOCK_SAMPLES + 123);
        let mut feeder = BlockFeeder::new();
        let mut blocks = Vec::new();
        feeder.push(&input, |block| blocks.push(block.to_vec()));
        assert_eq!(blocks.len(), 1);
        feeder.finish(|block| blocks.push(block.to_vec()));
        assert_eq!(blocks.len(), 2);
        assert_eq!(blocks[1], input[BLOCK_SAMPLES..]);
        feeder.finish(|block| blocks.push(block.to_vec()));
        assert_eq!(blocks.len(), 2, "second finish must emit nothing");

        let fresh = samples(5);
        feeder.push(&fresh, |block| blocks.push(block.to_vec()));
        feeder.finish(|block| blocks.push(block.to_vec()));
        assert_eq!(blocks.len(), 3);
        assert_eq!(blocks[2], fresh, "cleared feeder starts a new block");
    }

    #[test]
    fn empty_input_emits_nothing() {
        let mut feeder = BlockFeeder::new();
        let mut count = 0;
        feeder.push(&[], |_| count += 1);
        feeder.finish(|_| count += 1);
        assert_eq!(count, 0);
    }
}
