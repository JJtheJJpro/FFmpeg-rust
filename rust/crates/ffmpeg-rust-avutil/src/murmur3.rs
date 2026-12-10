//! MurmurHash3, 128-bit x64 variant.
//!
//! Rust counterpart of `libavutil/murmur3.c` and `libavutil/murmur3.h`.
//!
//! The original files are licensed under the GNU Lesser General Public License;
//! see `libavutil/murmur3.c` in the original tree for the full notice.
//!
//! [`Murmur3::new`] replaces `av_murmur3_alloc()` plus `av_murmur3_init()`;
//! [`Murmur3::new_seeded`] is the seeded form. [`Murmur3::update`] streams
//! bytes, and [`Murmur3::finalize`] consumes the context and returns the
//! 16-byte digest, where the original lets the caller reuse or free the
//! context. The digest is little-endian, as in the original.

const BLOCK_SIZE: usize = 16;
const HASH_SIZE: usize = 16;

/// The arbitrary seed `av_murmur3_init()` uses.
const DEFAULT_SEED: u64 = 0x725a_cc55_dadd_ca55;

const C1: u64 = 0x87c3_7b91_1142_53d5;
const C2: u64 = 0x4cf5_ad43_2745_937f;

/// `AVMurMur3`: a streaming MurmurHash3 context.
pub struct Murmur3 {
    h1: u64,
    h2: u64,
    state: [u8; BLOCK_SIZE],
    state_pos: usize,
    len: u64,
}

impl Murmur3 {
    /// `av_murmur3_init()`: make a context with the original default seed.
    #[must_use]
    pub fn new() -> Self {
        Self::new_seeded(DEFAULT_SEED)
    }

    /// `av_murmur3_init_seeded()`: make a context with `seed`.
    #[must_use]
    pub fn new_seeded(seed: u64) -> Self {
        Self {
            h1: seed,
            h2: seed,
            state: [0; BLOCK_SIZE],
            state_pos: 0,
            len: 0,
        }
    }

    /// `av_murmur3_update()`: add bytes to the hash.
    pub fn update(&mut self, mut data: &[u8]) {
        if data.is_empty() {
            return;
        }
        self.len = self.len.wrapping_add(data.len() as u64);

        if self.state_pos > 0 {
            let take = (BLOCK_SIZE - self.state_pos).min(data.len());
            self.state[self.state_pos..self.state_pos + take].copy_from_slice(&data[..take]);
            self.state_pos += take;
            data = &data[take..];
            if self.state_pos < BLOCK_SIZE {
                return;
            }
            let block = self.state;
            self.process(&block);
            self.state_pos = 0;
        }

        let (blocks, tail) = data.as_chunks::<BLOCK_SIZE>();
        for block in blocks {
            self.process(block);
        }
        if !tail.is_empty() {
            self.state[..tail.len()].copy_from_slice(tail);
            self.state_pos = tail.len();
        }
    }

    /// `av_murmur3_final()`: finish the hash and return its 16-byte digest.
    ///
    /// Unlike the original, this consumes the context.
    #[must_use]
    pub fn finalize(mut self) -> [u8; HASH_SIZE] {
        self.state[self.state_pos..].fill(0);

        let mut h1 = self.h1 ^ get_k1(&self.state) ^ self.len;
        let mut h2 = self.h2 ^ get_k2(&self.state) ^ self.len;
        h1 = h1.wrapping_add(h2);
        h2 = h2.wrapping_add(h1);
        h1 = fmix(h1);
        h2 = fmix(h2);
        h1 = h1.wrapping_add(h2);
        h2 = h2.wrapping_add(h1);

        let mut digest = [0; HASH_SIZE];
        digest[..8].copy_from_slice(&h1.to_le_bytes());
        digest[8..].copy_from_slice(&h2.to_le_bytes());
        digest
    }

    fn process(&mut self, block: &[u8; BLOCK_SIZE]) {
        let k1 = get_k1(block);
        let k2 = get_k2(block);
        self.h1 = update_h1(k1, self.h1, self.h2);
        self.h2 = update_h2(k2, self.h1, self.h2);
    }
}

impl Default for Murmur3 {
    fn default() -> Self {
        Self::new()
    }
}

fn get_k1(block: &[u8; BLOCK_SIZE]) -> u64 {
    let k = u64::from_le_bytes(block[..8].try_into().unwrap());
    k.wrapping_mul(C1).rotate_left(31).wrapping_mul(C2)
}

fn get_k2(block: &[u8; BLOCK_SIZE]) -> u64 {
    let k = u64::from_le_bytes(block[8..16].try_into().unwrap());
    k.wrapping_mul(C2).rotate_left(33).wrapping_mul(C1)
}

fn update_h1(k: u64, h1: u64, h2: u64) -> u64 {
    let k = (k ^ h1).rotate_left(27).wrapping_add(h2);
    k.wrapping_mul(5).wrapping_add(0x52dc_e729)
}

fn update_h2(k: u64, h1: u64, h2: u64) -> u64 {
    let k = (k ^ h2).rotate_left(31).wrapping_add(h1);
    k.wrapping_mul(5).wrapping_add(0x3849_5ab5)
}

fn fmix(mut k: u64) -> u64 {
    k ^= k >> 33;
    k = k.wrapping_mul(0xff51_afd7_ed55_8ccd);
    k ^= k >> 33;
    k = k.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
    k ^ (k >> 33)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ffmpeg_self_test_matches() {
        let mut input = [0u8; 256];
        let mut hashes = [0u8; 256 * HASH_SIZE];
        for i in 0..256 {
            input[i] = i as u8;
            let mut hash = Murmur3::new_seeded((256 - i) as u64);
            hash.update(&input[..i]);
            hashes[i * HASH_SIZE..(i + 1) * HASH_SIZE].copy_from_slice(&hash.finalize());
        }

        let mut hash = Murmur3::new_seeded(0);
        hash.update(&hashes);
        let digest = hash.finalize();
        assert_eq!(
            u32::from_le_bytes(digest[..4].try_into().unwrap()),
            0x6384_ba69
        );
    }

    #[test]
    fn streaming_updates_match_one_shot() {
        let data: [u8; 512] = core::array::from_fn(|i| (i * 37 + 11) as u8);
        let seed = 0xdead_beef_u64;
        let mut one_shot = Murmur3::new_seeded(seed);
        one_shot.update(&data);
        let expected = one_shot.finalize();

        for chunk in [1, 2, 3, 7, 15, 16, 17, 31, 64, 255] {
            let mut hash = Murmur3::new_seeded(seed);
            hash.update(&[]);
            for part in data.chunks(chunk) {
                hash.update(part);
            }
            hash.update(&[]);
            assert_eq!(hash.finalize(), expected, "chunk size {chunk}");
        }
    }

    #[test]
    fn block_boundaries_match_one_shot() {
        let seed = 0x725a_cc55_dadd_ca55_u64;
        for len in [0, 1, 15, 16, 17, 31, 32, 33, 64] {
            let data: [u8; 64] = core::array::from_fn(|i| (i * 37 + 11) as u8);
            let mut one_shot = Murmur3::new_seeded(seed);
            one_shot.update(&data[..len]);
            let expected = one_shot.finalize();

            let mut split = Murmur3::new_seeded(seed);
            let split_at = len.min(15);
            split.update(&data[..split_at]);
            split.update(&data[split_at..len]);
            assert_eq!(split.finalize(), expected, "{len} bytes");
        }
    }

    #[test]
    fn empty_input_is_stable() {
        let expected = Murmur3::new().finalize();
        let mut hash = Murmur3::new();
        hash.update(&[]);
        assert_eq!(hash.finalize(), expected);
        assert_eq!(Murmur3::default().finalize(), expected);
    }
}
