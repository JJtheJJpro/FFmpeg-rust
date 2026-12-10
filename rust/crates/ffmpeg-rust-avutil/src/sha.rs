//! SHA-1, SHA-224 and SHA-256 hashing.
//!
//! Rust counterpart of `libavutil/sha.c` and `libavutil/sha.h`.
//!
//! The original files are licensed under the GNU Lesser General Public License;
//! see `libavutil/sha.c` in the original tree for the full notice.
//!
//! [`Sha`] owns the hash context. [`Sha::finalize`] consumes it, where the
//! original lets the caller reuse or free an `AVSHA`; `av_sha_alloc()` and
//! `av_sha_size` therefore have no Rust equivalent. SHA-384 and SHA-512 live
//! in `sha512.c` and are not part of this module.

use crate::error::AVERROR_EINVAL;

/// The input block size of every hash here, in bytes.
const BLOCK_SIZE: usize = 64;

/// The `AVSHA` transform for one 512-bit input block.
type Transform = fn(&mut [u32; 8], &[u8; BLOCK_SIZE]);

/// `AVSHA`: a SHA-1, SHA-224 or SHA-256 hash context.
pub struct Sha {
    /// `digest_len`: digest length in 32-bit words.
    digest_words: usize,
    /// `count`: number of bytes fed so far.
    count: u64,
    /// `buffer`: partial 512-bit input block.
    buffer: [u8; BLOCK_SIZE],
    /// `state`: the current hash value.
    state: [u32; 8],
    /// `transform`: the block function for the selected width.
    transform: Transform,
}

impl Sha {
    /// `av_sha_init()`: make a context for a digest of `bits` bits.
    ///
    /// `bits` must be 160 (SHA-1), 224 (SHA-224) or 256 (SHA-256). Other widths
    /// return `AVERROR(EINVAL)`.
    pub fn new(bits: u32) -> Result<Self, i32> {
        let (digest_words, state, transform): (usize, [u32; 8], Transform) = match bits {
            160 => (
                5,
                [
                    0x6745_2301,
                    0xefcd_ab89,
                    0x98ba_dcfe,
                    0x1032_5476,
                    0xc3d2_e1f0,
                    0,
                    0,
                    0,
                ],
                sha1_transform,
            ),
            224 => (
                7,
                [
                    0xc105_9ed8,
                    0x367c_d507,
                    0x3070_dd17,
                    0xf70e_5939,
                    0xffc0_0b31,
                    0x6858_1511,
                    0x64f9_8fa7,
                    0xbefa_4fa4,
                ],
                sha256_transform,
            ),
            256 => (
                8,
                [
                    0x6a09_e667,
                    0xbb67_ae85,
                    0x3c6e_f372,
                    0xa54f_f53a,
                    0x510e_527f,
                    0x9b05_688c,
                    0x1f83_d9ab,
                    0x5be0_cd19,
                ],
                sha256_transform,
            ),
            _ => return Err(AVERROR_EINVAL),
        };

        Ok(Self {
            digest_words,
            count: 0,
            buffer: [0; BLOCK_SIZE],
            state,
            transform,
        })
    }

    /// `av_sha_update()`: add bytes to the hash.
    pub fn update(&mut self, mut data: &[u8]) {
        let mut buffered = (self.count & 63) as usize;
        self.count = self.count.wrapping_add(data.len() as u64);

        if data.len() >= BLOCK_SIZE - buffered {
            let take = BLOCK_SIZE - buffered;
            self.buffer[buffered..].copy_from_slice(&data[..take]);
            (self.transform)(&mut self.state, &self.buffer);
            data = &data[take..];

            let (blocks, remainder) = data.as_chunks::<BLOCK_SIZE>();
            for block in blocks {
                (self.transform)(&mut self.state, block);
            }
            data = remainder;
            buffered = 0;
        }

        self.buffer[buffered..buffered + data.len()].copy_from_slice(data);
    }

    /// `av_sha_final()`: finish the hash and return the digest.
    ///
    /// Only the first 20, 28 or 32 bytes are meaningful, depending on the
    /// width passed to [`Sha::new`]; the rest are zero.
    #[must_use]
    pub fn finalize(mut self) -> [u8; 32] {
        let bit_len = self.count.wrapping_mul(8);
        self.update(&[0x80]);
        while self.count & 63 != 56 {
            self.update(&[0]);
        }
        self.update(&bit_len.to_be_bytes());

        let mut digest = [0u8; 32];
        for (word, out) in self.state[..self.digest_words]
            .iter()
            .zip(digest.as_chunks_mut::<4>().0)
        {
            out.copy_from_slice(&word.to_be_bytes());
        }
        digest
    }
}

/// The 80-round SHA-1 compression function on one block.
fn sha1_transform(state: &mut [u32; 8], block: &[u8; BLOCK_SIZE]) {
    let mut words = [0u32; 80];
    for (i, word) in words[..16].iter_mut().enumerate() {
        *word = u32::from_be_bytes(block[i * 4..i * 4 + 4].try_into().unwrap());
    }
    for i in 16..80 {
        words[i] = (words[i - 3] ^ words[i - 8] ^ words[i - 14] ^ words[i - 16]).rotate_left(1);
    }

    let [mut a, mut b, mut c, mut d, mut e] = [state[0], state[1], state[2], state[3], state[4]];
    for (i, word) in words.iter().enumerate() {
        let (f, k) = match i / 20 {
            0 => ((b & (c ^ d)) ^ d, 0x5a82_7999),
            1 => (b ^ c ^ d, 0x6ed9_eba1),
            2 => (((b | c) & d) | (b & c), 0x8f1b_bcdc),
            _ => (b ^ c ^ d, 0xca62_c1d6),
        };
        let next = a
            .rotate_left(5)
            .wrapping_add(f)
            .wrapping_add(e)
            .wrapping_add(k)
            .wrapping_add(*word);
        e = d;
        d = c;
        c = b.rotate_left(30);
        b = a;
        a = next;
    }

    state[0] = state[0].wrapping_add(a);
    state[1] = state[1].wrapping_add(b);
    state[2] = state[2].wrapping_add(c);
    state[3] = state[3].wrapping_add(d);
    state[4] = state[4].wrapping_add(e);
}

/// The SHA-256 round constants, from `sha.c`.
const K256: [u32; 64] = [
    0x428a_2f98,
    0x7137_4491,
    0xb5c0_fbcf,
    0xe9b5_dba5,
    0x3956_c25b,
    0x59f1_11f1,
    0x923f_82a4,
    0xab1c_5ed5,
    0xd807_aa98,
    0x1283_5b01,
    0x2431_85be,
    0x550c_7dc3,
    0x72be_5d74,
    0x80de_b1fe,
    0x9bdc_06a7,
    0xc19b_f174,
    0xe49b_69c1,
    0xefbe_4786,
    0x0fc1_9dc6,
    0x240c_a1cc,
    0x2de9_2c6f,
    0x4a74_84aa,
    0x5cb0_a9dc,
    0x76f9_88da,
    0x983e_5152,
    0xa831_c66d,
    0xb003_27c8,
    0xbf59_7fc7,
    0xc6e0_0bf3,
    0xd5a7_9147,
    0x06ca_6351,
    0x1429_2967,
    0x27b7_0a85,
    0x2e1b_2138,
    0x4d2c_6dfc,
    0x5338_0d13,
    0x650a_7354,
    0x766a_0abb,
    0x81c2_c92e,
    0x9272_2c85,
    0xa2bf_e8a1,
    0xa81a_664b,
    0xc24b_8b70,
    0xc76c_51a3,
    0xd192_e819,
    0xd699_0624,
    0xf40e_3585,
    0x106a_a070,
    0x19a4_c116,
    0x1e37_6c08,
    0x2748_774c,
    0x34b0_bcb5,
    0x391c_0cb3,
    0x4ed8_aa4a,
    0x5b9c_ca4f,
    0x682e_6ff3,
    0x748f_82ee,
    0x78a5_636f,
    0x84c8_7814,
    0x8cc7_0208,
    0x90be_fffa,
    0xa450_6ceb,
    0xbef9_a3f7,
    0xc671_78f2,
];

/// The 64-round SHA-224/SHA-256 compression function on one block.
fn sha256_transform(state: &mut [u32; 8], block: &[u8; BLOCK_SIZE]) {
    let mut words = [0u32; 64];
    for (i, word) in words[..16].iter_mut().enumerate() {
        *word = u32::from_be_bytes(block[i * 4..i * 4 + 4].try_into().unwrap());
    }
    for i in 16..64 {
        let s0 =
            words[i - 15].rotate_right(7) ^ words[i - 15].rotate_right(18) ^ (words[i - 15] >> 3);
        let s1 =
            words[i - 2].rotate_right(17) ^ words[i - 2].rotate_right(19) ^ (words[i - 2] >> 10);
        words[i] = words[i - 16]
            .wrapping_add(s0)
            .wrapping_add(words[i - 7])
            .wrapping_add(s1);
    }

    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
    for (i, word) in words.iter().enumerate() {
        let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
        let ch = (e & f) ^ (!e & g);
        let t1 = h
            .wrapping_add(s1)
            .wrapping_add(ch)
            .wrapping_add(K256[i])
            .wrapping_add(*word);
        let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
        let maj = (a & b) ^ (a & c) ^ (b & c);
        let t2 = s0.wrapping_add(maj);
        h = g;
        g = f;
        f = e;
        e = d.wrapping_add(t1);
        d = c;
        c = b;
        b = a;
        a = t1.wrapping_add(t2);
    }

    state[0] = state[0].wrapping_add(a);
    state[1] = state[1].wrapping_add(b);
    state[2] = state[2].wrapping_add(c);
    state[3] = state[3].wrapping_add(d);
    state[4] = state[4].wrapping_add(e);
    state[5] = state[5].wrapping_add(f);
    state[6] = state[6].wrapping_add(g);
    state[7] = state[7].wrapping_add(h);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sum(bits: u32, data: &[u8]) -> Vec<u8> {
        let mut sha = Sha::new(bits).unwrap();
        sha.update(data);
        sha.finalize()[..bits as usize / 8].to_vec()
    }

    #[test]
    fn rfc_vectors_match() {
        const BOUNDARY: &str = "abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";
        let vectors = [
            (160, "", "da39a3ee5e6b4b0d3255bfef95601890afd80709"),
            (160, "abc", "a9993e364706816aba3e25717850c26c9cd0d89d"),
            (
                224,
                "",
                "d14a028c2a3a2bc9476102bb288234c415a2b01f828ea62ac5b3e42f",
            ),
            (
                224,
                "abc",
                "23097d223405d8228642a477bda255b32aadbce4bda0b3f7e36c9da7",
            ),
            (
                256,
                "",
                "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
            ),
            (
                256,
                "abc",
                "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
            ),
            (160, BOUNDARY, "84983e441c3bd26ebaae4aa1f95129e5e54670f1"),
            (
                224,
                BOUNDARY,
                "75388b16512776cc5dba5da1fd890150b0c6455cb4f58b1952522525",
            ),
            (
                256,
                BOUNDARY,
                "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1",
            ),
        ];
        for (bits, input, expected) in vectors {
            assert_eq!(
                sum(bits, input.as_bytes()),
                hex_decode(expected),
                "SHA-{bits} of {input:?}"
            );
        }
    }

    #[test]
    fn chunked_updates_match_one_shot() {
        let data: Vec<u8> = (0..512).map(|i| (i * 37 + 11) as u8).collect();
        for bits in [160, 224, 256] {
            let expected = sum(bits, &data);
            for chunk in [1usize, 3, 7, 64, 100] {
                let mut sha = Sha::new(bits).unwrap();
                for piece in data.chunks(chunk) {
                    sha.update(piece);
                }
                let digest = sha.finalize();
                assert_eq!(
                    &digest[..expected.len()],
                    expected.as_slice(),
                    "SHA-{bits} in {chunk}-byte chunks"
                );
            }
        }
    }

    #[test]
    fn invalid_bits_are_rejected() {
        for bits in [0, 128, 512] {
            let err = Sha::new(bits).err().expect("invalid width accepted");
            assert_eq!(err, AVERROR_EINVAL, "SHA-{bits}");
        }
    }

    /// Decode a hex string in the test vectors.
    fn hex_decode(text: &str) -> Vec<u8> {
        text.as_bytes()
            .chunks(2)
            .map(|pair| u8::from_str_radix(core::str::from_utf8(pair).unwrap(), 16).unwrap())
            .collect()
    }
}
