//! MD5 hashing.
//!
//! Rust counterpart of `libavutil/md5.c` and `libavutil/md5.h`.
//!
//! The original files are licensed under the GNU Lesser General Public License;
//! see `libavutil/md5.c` in the original tree for the full notice.
//!
//! [`Md5`] owns the hash context. [`Md5::finalize`] consumes it, where the
//! original lets the caller reuse or free an `AVMD5`; `av_md5_alloc()` and
//! `av_md5_size` therefore have no Rust equivalent. The digest and buffering
//! follow RFC 1321 exactly.

const BLOCK_SIZE: usize = 64;

/// The per-round shift counts, from `md5.c`.
const SHIFTS: [u32; 64] = [
    7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9,
    14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10, 15,
    21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
];

/// `T[i] = floor(abs(sin(i + 1)) * 2^32)`, from `md5.c`.
const T: [u32; 64] = [
    0xd76a_a478,
    0xe8c7_b756,
    0x2420_70db,
    0xc1bd_ceee,
    0xf57c_0faf,
    0x4787_c62a,
    0xa830_4613,
    0xfd46_9501,
    0x6980_98d8,
    0x8b44_f7af,
    0xffff_5bb1,
    0x895c_d7be,
    0x6b90_1122,
    0xfd98_7193,
    0xa679_438e,
    0x49b4_0821,
    0xf61e_2562,
    0xc040_b340,
    0x265e_5a51,
    0xe9b6_c7aa,
    0xd62f_105d,
    0x0244_1453,
    0xd8a1_e681,
    0xe7d3_fbc8,
    0x21e1_cde6,
    0xc337_07d6,
    0xf4d5_0d87,
    0x455a_14ed,
    0xa9e3_e905,
    0xfcef_a3f8,
    0x676f_02d9,
    0x8d2a_4c8a,
    0xfffa_3942,
    0x8771_f681,
    0x6d9d_6122,
    0xfde5_380c,
    0xa4be_ea44,
    0x4bde_cfa9,
    0xf6bb_4b60,
    0xbebf_bc70,
    0x289b_7ec6,
    0xeaa1_27fa,
    0xd4ef_3085,
    0x0488_1d05,
    0xd9d4_d039,
    0xe6db_99e5,
    0x1fa2_7cf8,
    0xc4ac_5665,
    0xf429_2244,
    0x432a_ff97,
    0xab94_23a7,
    0xfc93_a039,
    0x655b_59c3,
    0x8f0c_cc92,
    0xffef_f47d,
    0x8584_5dd1,
    0x6fa8_7e4f,
    0xfe2c_e6e0,
    0xa301_4314,
    0x4e08_11a1,
    0xf753_7e82,
    0xbd3a_f235,
    0x2ad7_d2bb,
    0xeb86_d391,
];

/// `AVMD5`: an MD5 hash context.
pub struct Md5 {
    len: u64,
    block: [u8; BLOCK_SIZE],
    buffered: usize,
    state: [u32; 4],
}

impl Md5 {
    /// `av_md5_init()`: make a new context.
    #[must_use]
    pub fn new() -> Self {
        Self {
            len: 0,
            block: [0; BLOCK_SIZE],
            buffered: 0,
            state: [0x6745_2301, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476],
        }
    }

    /// `av_md5_update()`: add bytes to the hash.
    pub fn update(&mut self, mut data: &[u8]) {
        self.len = self.len.wrapping_add(data.len() as u64);

        if self.buffered > 0 {
            let take = (BLOCK_SIZE - self.buffered).min(data.len());
            self.block[self.buffered..self.buffered + take].copy_from_slice(&data[..take]);
            self.buffered += take;
            data = &data[take..];
            if self.buffered < BLOCK_SIZE {
                return;
            }
            body(&mut self.state, &self.block);
            self.buffered = 0;
        }

        while data.len() >= BLOCK_SIZE {
            body(&mut self.state, &data[..BLOCK_SIZE]);
            data = &data[BLOCK_SIZE..];
        }

        self.block[..data.len()].copy_from_slice(data);
        self.buffered = data.len();
    }

    /// `av_md5_final()`: finish the hash and return its 16-byte digest.
    #[must_use]
    pub fn finalize(mut self) -> [u8; 16] {
        let bit_len = self.len.wrapping_mul(8);
        let mut padding = [0u8; BLOCK_SIZE];
        padding[0] = 0x80;
        let pad_len = if self.buffered < 56 {
            56 - self.buffered
        } else {
            120 - self.buffered
        };
        self.update(&padding[..pad_len]);
        self.update(&bit_len.to_le_bytes());

        let mut digest = [0u8; 16];
        for (i, word) in self.state.iter().enumerate() {
            digest[i * 4..i * 4 + 4].copy_from_slice(&word.to_le_bytes());
        }
        digest
    }
}

impl Default for Md5 {
    fn default() -> Self {
        Self::new()
    }
}

/// `av_md5_sum()`: hash a whole buffer in one call.
#[must_use]
pub fn av_md5_sum(data: &[u8]) -> [u8; 16] {
    let mut md5 = Md5::new();
    md5.update(data);
    md5.finalize()
}

/// The 64-step compression function on one block.
fn body(state: &mut [u32; 4], block: &[u8]) {
    debug_assert_eq!(block.len(), BLOCK_SIZE);
    let mut words = [0u32; 16];
    for (i, word) in words.iter_mut().enumerate() {
        *word = u32::from_le_bytes(block[i * 4..i * 4 + 4].try_into().unwrap());
    }

    let [mut a, mut b, mut c, mut d] = *state;
    for i in 0..64 {
        let (f, g) = match i / 16 {
            0 => ((b & c) | (!b & d), i),
            1 => ((d & b) | (!d & c), (5 * i + 1) % 16),
            2 => (b ^ c ^ d, (3 * i + 5) % 16),
            _ => (c ^ (b | !d), (7 * i) % 16),
        };
        let sum = a.wrapping_add(f).wrapping_add(T[i]).wrapping_add(words[g]);
        let next_b = b.wrapping_add(sum.rotate_left(SHIFTS[i]));
        a = d;
        d = c;
        c = b;
        b = next_b;
    }

    state[0] = state[0].wrapping_add(a);
    state[1] = state[1].wrapping_add(b);
    state[2] = state[2].wrapping_add(c);
    state[3] = state[3].wrapping_add(d);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fmt::Write;

    fn hex(bytes: &[u8]) -> String {
        let mut text = String::new();
        for byte in bytes {
            write!(text, "{byte:02x}").unwrap();
        }
        text
    }

    #[test]
    fn rfc_vectors_match() {
        assert_eq!(hex(&av_md5_sum(b"")), "d41d8cd98f00b204e9800998ecf8427e");
        assert_eq!(hex(&av_md5_sum(b"abc")), "900150983cd24fb0d6963f7d28e17f72");
        assert_eq!(
            hex(&av_md5_sum(b"message digest")),
            "f96b697d7cb7938d525a2f31aaf161d0"
        );
    }

    #[test]
    fn chunked_updates_match_one_shot() {
        let data: Vec<u8> = (0..512).map(|i| (i * 37 + 11) as u8).collect();
        let expected = av_md5_sum(&data);
        for chunk in [1usize, 3, 7, 64, 100] {
            let mut md5 = Md5::new();
            for piece in data.chunks(chunk) {
                md5.update(piece);
            }
            assert_eq!(md5.finalize(), expected, "chunk {chunk}");
        }
    }
}
