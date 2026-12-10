//! AES-128, AES-192 and AES-256 with ECB and CBC modes.
//!
//! Rust counterpart of `libavutil/aes.c` and `libavutil/aes.h`.
//!
//! The original files are licensed under the GNU Lesser General Public License;
//! see `libavutil/aes.c` in the original tree for the full notice.
//!
//! [`Aes::new`] replaces `av_aes_alloc()` plus `av_aes_init()` and takes the
//! key, the width and the direction; the original context stores the direction
//! at init, and `av_aes_crypt()`'s own `decrypt` argument is not used by the C
//! implementation. Dropping the context replaces `av_free()`.
//! [`Aes::crypt`] writes to a separate buffer, and [`Aes::crypt_in_place`]
//! covers the original's `dst == src` case. Both return `AVERROR(EINVAL)` for
//! buffers that are too short, where the original reads or writes out of
//! bounds.

use crate::error::AVERROR_EINVAL;

/// The AES block size, in bytes.
const BLOCK_SIZE: usize = 16;
/// The most rounds AES-256 uses.
const MAX_ROUNDS: usize = 14;

/// The FIPS-197 S-box.
const SBOX: [u8; 256] = [
    0x63, 0x7c, 0x77, 0x7b, 0xf2, 0x6b, 0x6f, 0xc5, 0x30, 0x01, 0x67, 0x2b, 0xfe, 0xd7, 0xab, 0x76,
    0xca, 0x82, 0xc9, 0x7d, 0xfa, 0x59, 0x47, 0xf0, 0xad, 0xd4, 0xa2, 0xaf, 0x9c, 0xa4, 0x72, 0xc0,
    0xb7, 0xfd, 0x93, 0x26, 0x36, 0x3f, 0xf7, 0xcc, 0x34, 0xa5, 0xe5, 0xf1, 0x71, 0xd8, 0x31, 0x15,
    0x04, 0xc7, 0x23, 0xc3, 0x18, 0x96, 0x05, 0x9a, 0x07, 0x12, 0x80, 0xe2, 0xeb, 0x27, 0xb2, 0x75,
    0x09, 0x83, 0x2c, 0x1a, 0x1b, 0x6e, 0x5a, 0xa0, 0x52, 0x3b, 0xd6, 0xb3, 0x29, 0xe3, 0x2f, 0x84,
    0x53, 0xd1, 0x00, 0xed, 0x20, 0xfc, 0xb1, 0x5b, 0x6a, 0xcb, 0xbe, 0x39, 0x4a, 0x4c, 0x58, 0xcf,
    0xd0, 0xef, 0xaa, 0xfb, 0x43, 0x4d, 0x33, 0x85, 0x45, 0xf9, 0x02, 0x7f, 0x50, 0x3c, 0x9f, 0xa8,
    0x51, 0xa3, 0x40, 0x8f, 0x92, 0x9d, 0x38, 0xf5, 0xbc, 0xb6, 0xda, 0x21, 0x10, 0xff, 0xf3, 0xd2,
    0xcd, 0x0c, 0x13, 0xec, 0x5f, 0x97, 0x44, 0x17, 0xc4, 0xa7, 0x7e, 0x3d, 0x64, 0x5d, 0x19, 0x73,
    0x60, 0x81, 0x4f, 0xdc, 0x22, 0x2a, 0x90, 0x88, 0x46, 0xee, 0xb8, 0x14, 0xde, 0x5e, 0x0b, 0xdb,
    0xe0, 0x32, 0x3a, 0x0a, 0x49, 0x06, 0x24, 0x5c, 0xc2, 0xd3, 0xac, 0x62, 0x91, 0x95, 0xe4, 0x79,
    0xe7, 0xc8, 0x37, 0x6d, 0x8d, 0xd5, 0x4e, 0xa9, 0x6c, 0x56, 0xf4, 0xea, 0x65, 0x7a, 0xae, 0x08,
    0xba, 0x78, 0x25, 0x2e, 0x1c, 0xa6, 0xb4, 0xc6, 0xe8, 0xdd, 0x74, 0x1f, 0x4b, 0xbd, 0x8b, 0x8a,
    0x70, 0x3e, 0xb5, 0x66, 0x48, 0x03, 0xf6, 0x0e, 0x61, 0x35, 0x57, 0xb9, 0x86, 0xc1, 0x1d, 0x9e,
    0xe1, 0xf8, 0x98, 0x11, 0x69, 0xd9, 0x8e, 0x94, 0x9b, 0x1e, 0x87, 0xe9, 0xce, 0x55, 0x28, 0xdf,
    0x8c, 0xa1, 0x89, 0x0d, 0xbf, 0xe6, 0x42, 0x68, 0x41, 0x99, 0x2d, 0x0f, 0xb0, 0x54, 0xbb, 0x16,
];

/// `INV_SBOX`, derived from [`SBOX`] at compile time.
const INV_SBOX: [u8; 256] = invert_sbox();

const fn invert_sbox() -> [u8; 256] {
    let mut inverse = [0u8; 256];
    let mut i = 0;
    while i < 256 {
        inverse[SBOX[i] as usize] = i as u8;
        i += 1;
    }
    inverse
}

/// Multiplication in the AES field, modulo `x^8 + x^4 + x^3 + x + 1`.
fn gf_mul(mut a: u8, mut b: u8) -> u8 {
    let mut product = 0u8;
    for _ in 0..8 {
        if b & 1 != 0 {
            product ^= a;
        }
        let high = a & 0x80;
        a <<= 1;
        if high != 0 {
            a ^= 0x1b;
        }
        b >>= 1;
    }
    product
}

fn sub_bytes(state: &mut [u8; BLOCK_SIZE]) {
    for byte in state {
        *byte = SBOX[*byte as usize];
    }
}

fn inv_sub_bytes(state: &mut [u8; BLOCK_SIZE]) {
    for byte in state {
        *byte = INV_SBOX[*byte as usize];
    }
}

fn shift_rows(state: &mut [u8; BLOCK_SIZE]) {
    let source = *state;
    for row in 0..4 {
        for column in 0..4 {
            state[row + 4 * column] = source[row + 4 * ((column + row) % 4)];
        }
    }
}

fn inv_shift_rows(state: &mut [u8; BLOCK_SIZE]) {
    let source = *state;
    for row in 0..4 {
        for column in 0..4 {
            state[row + 4 * column] = source[row + 4 * ((column + 4 - row) % 4)];
        }
    }
}

fn mix_columns(state: &mut [u8; BLOCK_SIZE]) {
    for column in 0..4 {
        let i = column * 4;
        let [a, b, c, d] = [state[i], state[i + 1], state[i + 2], state[i + 3]];
        state[i] = gf_mul(a, 2) ^ gf_mul(b, 3) ^ c ^ d;
        state[i + 1] = a ^ gf_mul(b, 2) ^ gf_mul(c, 3) ^ d;
        state[i + 2] = a ^ b ^ gf_mul(c, 2) ^ gf_mul(d, 3);
        state[i + 3] = gf_mul(a, 3) ^ b ^ c ^ gf_mul(d, 2);
    }
}

fn inv_mix_columns(state: &mut [u8; BLOCK_SIZE]) {
    for column in 0..4 {
        let i = column * 4;
        let [a, b, c, d] = [state[i], state[i + 1], state[i + 2], state[i + 3]];
        state[i] = gf_mul(a, 14) ^ gf_mul(b, 11) ^ gf_mul(c, 13) ^ gf_mul(d, 9);
        state[i + 1] = gf_mul(a, 9) ^ gf_mul(b, 14) ^ gf_mul(c, 11) ^ gf_mul(d, 13);
        state[i + 2] = gf_mul(a, 13) ^ gf_mul(b, 9) ^ gf_mul(c, 14) ^ gf_mul(d, 11);
        state[i + 3] = gf_mul(a, 11) ^ gf_mul(b, 13) ^ gf_mul(c, 9) ^ gf_mul(d, 14);
    }
}

fn add_round_key(state: &mut [u8; BLOCK_SIZE], round_key: &[u8; BLOCK_SIZE]) {
    for (byte, key) in state.iter_mut().zip(round_key.iter()) {
        *byte ^= key;
    }
}

/// `AVAES`: an AES key schedule and direction.
pub struct Aes {
    round_keys: [[u8; BLOCK_SIZE]; MAX_ROUNDS + 1],
    rounds: usize,
    decrypt: bool,
}

impl Aes {
    /// `av_aes_alloc()` and `av_aes_init()`: make a context for `key`.
    ///
    /// `key_bits` must be 128, 192 or 256. Other widths, and a key shorter than
    /// the width needs, return `AVERROR(EINVAL)`.
    pub fn new(key: &[u8], key_bits: u32, decrypt: bool) -> Result<Self, i32> {
        if !matches!(key_bits, 128 | 192 | 256) {
            return Err(AVERROR_EINVAL);
        }
        let key_words = (key_bits / 32) as usize;
        if key.len() < key_words * 4 {
            return Err(AVERROR_EINVAL);
        }
        let rounds = key_words + 6;

        let mut words = [[0u8; 4]; 60];
        let (key_chunks, _) = key.as_chunks::<4>();
        for (word, chunk) in words.iter_mut().zip(key_chunks).take(key_words) {
            word.copy_from_slice(chunk);
        }
        let mut rcon = 1u8;
        for i in key_words..4 * (rounds + 1) {
            let mut temp = words[i - 1];
            if i % key_words == 0 {
                temp = [
                    SBOX[temp[1] as usize] ^ rcon,
                    SBOX[temp[2] as usize],
                    SBOX[temp[3] as usize],
                    SBOX[temp[0] as usize],
                ];
                rcon = gf_mul(rcon, 2);
            } else if key_words == 8 && i % key_words == 4 {
                temp = [
                    SBOX[temp[0] as usize],
                    SBOX[temp[1] as usize],
                    SBOX[temp[2] as usize],
                    SBOX[temp[3] as usize],
                ];
            }
            for (j, byte) in temp.iter().enumerate() {
                words[i][j] = words[i - key_words][j] ^ byte;
            }
        }

        let mut round_keys = [[0u8; BLOCK_SIZE]; MAX_ROUNDS + 1];
        for (round, key) in round_keys.iter_mut().enumerate().take(rounds + 1) {
            for (column, word) in words[round * 4..round * 4 + 4].iter().enumerate() {
                key[column * 4..column * 4 + 4].copy_from_slice(word);
            }
        }

        Ok(Self {
            round_keys,
            rounds,
            decrypt,
        })
    }

    /// `av_aes_crypt()`: encrypt or decrypt `count` blocks from `src` to `dst`.
    ///
    /// The direction comes from [`Aes::new`]. `iv` selects CBC mode and is
    /// updated in place; pass `None` for ECB.
    pub fn crypt(
        &self,
        src: &[u8],
        dst: &mut [u8],
        count: usize,
        mut iv: Option<&mut [u8; BLOCK_SIZE]>,
    ) -> Result<(), i32> {
        let len = count.checked_mul(BLOCK_SIZE).ok_or(AVERROR_EINVAL)?;
        if src.len() < len || dst.len() < len {
            return Err(AVERROR_EINVAL);
        }
        for i in 0..count {
            let start = i * BLOCK_SIZE;
            let mut block = [0u8; BLOCK_SIZE];
            block.copy_from_slice(&src[start..start + BLOCK_SIZE]);
            self.crypt_block(&mut block, iv.as_deref_mut());
            dst[start..start + BLOCK_SIZE].copy_from_slice(&block);
        }
        Ok(())
    }

    /// The `dst == src` form of [`Aes::crypt`].
    pub fn crypt_in_place(
        &self,
        data: &mut [u8],
        count: usize,
        mut iv: Option<&mut [u8; BLOCK_SIZE]>,
    ) -> Result<(), i32> {
        let len = count.checked_mul(BLOCK_SIZE).ok_or(AVERROR_EINVAL)?;
        if data.len() < len {
            return Err(AVERROR_EINVAL);
        }
        for i in 0..count {
            let start = i * BLOCK_SIZE;
            let mut block = [0u8; BLOCK_SIZE];
            block.copy_from_slice(&data[start..start + BLOCK_SIZE]);
            self.crypt_block(&mut block, iv.as_deref_mut());
            data[start..start + BLOCK_SIZE].copy_from_slice(&block);
        }
        Ok(())
    }

    fn crypt_block(&self, block: &mut [u8; BLOCK_SIZE], mut iv: Option<&mut [u8; BLOCK_SIZE]>) {
        if self.decrypt {
            let cipher = *block;
            self.decrypt_block(block);
            if let Some(iv) = iv.as_deref_mut() {
                for (byte, chain) in block.iter_mut().zip(iv.iter()) {
                    *byte ^= chain;
                }
                *iv = cipher;
            }
        } else {
            if let Some(iv) = iv.as_deref_mut() {
                for (byte, chain) in block.iter_mut().zip(iv.iter()) {
                    *byte ^= chain;
                }
            }
            self.encrypt_block(block);
            if let Some(iv) = iv {
                *iv = *block;
            }
        }
    }

    fn encrypt_block(&self, state: &mut [u8; BLOCK_SIZE]) {
        add_round_key(state, &self.round_keys[0]);
        for round_key in self.round_keys.iter().take(self.rounds).skip(1) {
            sub_bytes(state);
            shift_rows(state);
            mix_columns(state);
            add_round_key(state, round_key);
        }
        sub_bytes(state);
        shift_rows(state);
        add_round_key(state, &self.round_keys[self.rounds]);
    }

    fn decrypt_block(&self, state: &mut [u8; BLOCK_SIZE]) {
        add_round_key(state, &self.round_keys[self.rounds]);
        for round_key in self.round_keys[1..self.rounds].iter().rev() {
            inv_shift_rows(state);
            inv_sub_bytes(state);
            add_round_key(state, round_key);
            inv_mix_columns(state);
        }
        inv_shift_rows(state);
        inv_sub_bytes(state);
        add_round_key(state, &self.round_keys[0]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex_decode(text: &str) -> Vec<u8> {
        text.as_bytes()
            .chunks(2)
            .map(|pair| u8::from_str_radix(core::str::from_utf8(pair).unwrap(), 16).unwrap())
            .collect()
    }

    #[test]
    fn fips197_vectors_match() {
        let plain = hex_decode("00112233445566778899aabbccddeeff");
        let vectors = [
            (
                128,
                "000102030405060708090a0b0c0d0e0f",
                "69c4e0d86a7b0430d8cdb78070b4c55a",
            ),
            (
                192,
                "000102030405060708090a0b0c0d0e0f1011121314151617",
                "dda97ca4864cdfe06eaf70a0ec0d7191",
            ),
            (
                256,
                "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
                "8ea2b7ca516745bfeafc49904b496089",
            ),
        ];
        for (bits, key, expected) in vectors {
            let key = hex_decode(key);
            let mut out = [0u8; BLOCK_SIZE];
            Aes::new(&key, bits, false)
                .unwrap()
                .crypt(&plain, &mut out, 1, None)
                .unwrap();
            assert_eq!(out.as_slice(), hex_decode(expected), "AES-{bits} encrypt");
            let mut back = [0u8; BLOCK_SIZE];
            Aes::new(&key, bits, true)
                .unwrap()
                .crypt(&out, &mut back, 1, None)
                .unwrap();
            assert_eq!(back.as_slice(), plain, "AES-{bits} decrypt");
        }
    }

    #[test]
    fn cbc_vectors_match() {
        let key = hex_decode("2b7e151628aed2a6abf7158809cf4f3c");
        let iv_initial: [u8; BLOCK_SIZE] = hex_decode("000102030405060708090a0b0c0d0e0f")
            .try_into()
            .unwrap();
        let plain = hex_decode(
            "6bc1bee22e409f96e93d7e117393172a\
             ae2d8a571e03ac9c9eb76fac45af8e51\
             30c81c46a35ce411e5fbc1191a0a52ef\
             f69f2445df4f9b17ad2b417be66c3710",
        );
        let expected = hex_decode(
            "7649abac8119b246cee98e9b12e9197d\
             5086cb9b507219ee95db113a917678b2\
             73bed6b8e3c1743b7116e69e22229516\
             3ff1caa1681fac09120eca307586e1a7",
        );
        let mut iv = iv_initial;
        let mut out = [0u8; 64];
        Aes::new(&key, 128, false)
            .unwrap()
            .crypt(&plain, &mut out, 4, Some(&mut iv))
            .unwrap();
        assert_eq!(out.as_slice(), expected, "CBC encrypt");
        assert_eq!(iv.as_slice(), &expected[48..], "CBC encrypt IV");

        let mut iv = iv_initial;
        let mut back = [0u8; 64];
        Aes::new(&key, 128, true)
            .unwrap()
            .crypt(&expected, &mut back, 4, Some(&mut iv))
            .unwrap();
        assert_eq!(back.as_slice(), plain, "CBC decrypt");
        assert_eq!(iv.as_slice(), &expected[48..], "CBC decrypt IV");
    }

    #[test]
    fn in_place_matches_separate_buffers() {
        let key = hex_decode("2b7e151628aed2a6abf7158809cf4f3c");
        let iv_initial: [u8; BLOCK_SIZE] = hex_decode("000102030405060708090a0b0c0d0e0f")
            .try_into()
            .unwrap();
        let plain = hex_decode(
            "6bc1bee22e409f96e93d7e117393172a\
             ae2d8a571e03ac9c9eb76fac45af8e51\
             30c81c46a35ce411e5fbc1191a0a52ef\
             f69f2445df4f9b17ad2b417be66c3710",
        );
        let mut iv = iv_initial;
        let mut expected = [0u8; 64];
        Aes::new(&key, 128, false)
            .unwrap()
            .crypt(&plain, &mut expected, 4, Some(&mut iv))
            .unwrap();

        let mut iv = iv_initial;
        let mut data = [0u8; 64];
        data.copy_from_slice(&plain);
        Aes::new(&key, 128, false)
            .unwrap()
            .crypt_in_place(&mut data, 4, Some(&mut iv))
            .unwrap();
        assert_eq!(data, expected, "in-place encrypt");
        assert_eq!(iv.as_slice(), &expected[48..], "in-place encrypt IV");

        let mut iv = iv_initial;
        Aes::new(&key, 128, true)
            .unwrap()
            .crypt_in_place(&mut data, 4, Some(&mut iv))
            .unwrap();
        assert_eq!(data.as_slice(), plain, "in-place decrypt");
    }

    #[test]
    fn invalid_widths_and_short_keys_are_rejected() {
        for bits in [0, 64, 512] {
            let err = Aes::new(&[0u8; 32], bits, false)
                .err()
                .expect("invalid width accepted");
            assert_eq!(err, AVERROR_EINVAL, "AES-{bits}");
        }
        let err = Aes::new(&[0u8; 15], 128, false)
            .err()
            .expect("short key accepted");
        assert_eq!(err, AVERROR_EINVAL);
    }
}
