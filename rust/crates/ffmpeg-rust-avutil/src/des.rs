//! DES and triple DES with ECB and CBC modes.
//!
//! Rust counterpart of `libavutil/des.c` and `libavutil/des.h`.
//!
//! The original files are licensed under the GNU Lesser General Public License;
//! see `libavutil/des.c` in the original tree for the full notice.
//!
//! [`Des::new`] replaces `av_des_alloc()` plus `av_des_init()`. The key length
//! selects DES (8 bytes) or triple DES (24 bytes). Dropping the context replaces
//! `av_free()`. The original `key_bits` check and the unused init `decrypt`
//! argument are replaced by the slice length and the per-call direction.
//! [`Des::crypt`] writes to a separate buffer, [`Des::crypt_in_place`] covers the
//! original `dst == src` case, and [`Des::mac`] is the CBC-MAC. An `iv` of
//! `None` selects ECB. Block counts must be whole and output buffers long
//! enough; otherwise the methods return `AVERROR(EINVAL)` instead of reading or
//! writing out of bounds. For zero blocks, `mac` returns `None`.

use crate::error::AVERROR_EINVAL;

const BLOCK_SIZE: usize = 8;

const IP: [u8; 64] = [
    58, 50, 42, 34, 26, 18, 10, 2, 60, 52, 44, 36, 28, 20, 12, 4, 62, 54, 46, 38, 30, 22, 14, 6,
    64, 56, 48, 40, 32, 24, 16, 8, 57, 49, 41, 33, 25, 17, 9, 1, 59, 51, 43, 35, 27, 19, 11, 3, 61,
    53, 45, 37, 29, 21, 13, 5, 63, 55, 47, 39, 31, 23, 15, 7,
];

const PC1: [u8; 56] = [
    57, 49, 41, 33, 25, 17, 9, 1, 58, 50, 42, 34, 26, 18, 10, 2, 59, 51, 43, 35, 27, 19, 11, 3, 60,
    52, 44, 36, 63, 55, 47, 39, 31, 23, 15, 7, 62, 54, 46, 38, 30, 22, 14, 6, 61, 53, 45, 37, 29,
    21, 13, 5, 28, 20, 12, 4,
];

const PC2: [u8; 48] = [
    14, 17, 11, 24, 1, 5, 3, 28, 15, 6, 21, 10, 23, 19, 12, 4, 26, 8, 16, 7, 27, 20, 13, 2, 41, 52,
    31, 37, 47, 55, 30, 40, 51, 45, 33, 48, 44, 49, 39, 56, 34, 53, 46, 42, 50, 36, 29, 32,
];

const E: [u8; 48] = [
    32, 1, 2, 3, 4, 5, 4, 5, 6, 7, 8, 9, 8, 9, 10, 11, 12, 13, 12, 13, 14, 15, 16, 17, 16, 17, 18,
    19, 20, 21, 20, 21, 22, 23, 24, 25, 24, 25, 26, 27, 28, 29, 28, 29, 30, 31, 32, 1,
];

const P: [u8; 32] = [
    16, 7, 20, 21, 29, 12, 28, 17, 1, 15, 23, 26, 5, 18, 31, 10, 2, 8, 24, 14, 32, 27, 3, 9, 19,
    13, 30, 6, 22, 11, 4, 25,
];

const SHIFTS: [u32; 16] = [1, 1, 2, 2, 2, 2, 2, 2, 1, 2, 2, 2, 2, 2, 2, 1];

const SBOX: [[[u8; 16]; 4]; 8] = [
    [
        [14, 4, 13, 1, 2, 15, 11, 8, 3, 10, 6, 12, 5, 9, 0, 7],
        [0, 15, 7, 4, 14, 2, 13, 1, 10, 6, 12, 11, 9, 5, 3, 8],
        [4, 1, 14, 8, 13, 6, 2, 11, 15, 12, 9, 7, 3, 10, 5, 0],
        [15, 12, 8, 2, 4, 9, 1, 7, 5, 11, 3, 14, 10, 0, 6, 13],
    ],
    [
        [15, 1, 8, 14, 6, 11, 3, 4, 9, 7, 2, 13, 12, 0, 5, 10],
        [3, 13, 4, 7, 15, 2, 8, 14, 12, 0, 1, 10, 6, 9, 11, 5],
        [0, 14, 7, 11, 10, 4, 13, 1, 5, 8, 12, 6, 9, 3, 2, 15],
        [13, 8, 10, 1, 3, 15, 4, 2, 11, 6, 7, 12, 0, 5, 14, 9],
    ],
    [
        [10, 0, 9, 14, 6, 3, 15, 5, 1, 13, 12, 7, 11, 4, 2, 8],
        [13, 7, 0, 9, 3, 4, 6, 10, 2, 8, 5, 14, 12, 11, 15, 1],
        [13, 6, 4, 9, 8, 15, 3, 0, 11, 1, 2, 12, 5, 10, 14, 7],
        [1, 10, 13, 0, 6, 9, 8, 7, 4, 15, 14, 3, 11, 5, 2, 12],
    ],
    [
        [7, 13, 14, 3, 0, 6, 9, 10, 1, 2, 8, 5, 11, 12, 4, 15],
        [13, 8, 11, 5, 6, 15, 0, 3, 4, 7, 2, 12, 1, 10, 14, 9],
        [10, 6, 9, 0, 12, 11, 7, 13, 15, 1, 3, 14, 5, 2, 8, 4],
        [3, 15, 0, 6, 10, 1, 13, 8, 9, 4, 5, 11, 12, 7, 2, 14],
    ],
    [
        [2, 12, 4, 1, 7, 10, 11, 6, 8, 5, 3, 15, 13, 0, 14, 9],
        [14, 11, 2, 12, 4, 7, 13, 1, 5, 0, 15, 10, 3, 9, 8, 6],
        [4, 2, 1, 11, 10, 13, 7, 8, 15, 9, 12, 5, 6, 3, 0, 14],
        [11, 8, 12, 7, 1, 14, 2, 13, 6, 15, 0, 9, 10, 4, 5, 3],
    ],
    [
        [12, 1, 10, 15, 9, 2, 6, 8, 0, 13, 3, 4, 14, 7, 5, 11],
        [10, 15, 4, 2, 7, 12, 9, 5, 6, 1, 13, 14, 0, 11, 3, 8],
        [9, 14, 15, 5, 2, 8, 12, 3, 7, 0, 4, 10, 1, 13, 11, 6],
        [4, 3, 2, 12, 9, 5, 15, 10, 11, 14, 1, 7, 6, 0, 8, 13],
    ],
    [
        [4, 11, 2, 14, 15, 0, 8, 13, 3, 12, 9, 7, 5, 10, 6, 1],
        [13, 0, 11, 7, 4, 9, 1, 10, 14, 3, 5, 12, 2, 15, 8, 6],
        [1, 4, 11, 13, 12, 3, 7, 14, 10, 15, 6, 8, 0, 5, 9, 2],
        [6, 11, 13, 8, 1, 4, 10, 7, 9, 5, 0, 15, 14, 2, 3, 12],
    ],
    [
        [13, 2, 8, 4, 6, 15, 11, 1, 10, 9, 3, 14, 5, 0, 12, 7],
        [1, 15, 13, 8, 10, 3, 7, 4, 12, 5, 6, 11, 0, 14, 9, 2],
        [7, 11, 4, 1, 9, 12, 14, 2, 0, 6, 10, 13, 15, 3, 5, 8],
        [2, 1, 14, 7, 4, 10, 8, 13, 15, 12, 9, 0, 3, 5, 6, 11],
    ],
];

/// `AVDES`: a DES or triple DES key schedule.
pub struct Des {
    round_keys: [[u64; 16]; 3],
    triple: bool,
}

impl Des {
    /// `av_des_init()`: build a context from an 8-byte DES key or a 24-byte
    /// triple DES key.
    pub fn new(key: &[u8]) -> Result<Self, i32> {
        let triple = match key.len() {
            8 => false,
            24 => true,
            _ => return Err(AVERROR_EINVAL),
        };

        let mut round_keys = [[0u64; 16]; 3];
        round_keys[0] = gen_round_keys(read_be(key, 0));
        if triple {
            round_keys[1] = gen_round_keys(read_be(key, 8));
            round_keys[2] = gen_round_keys(read_be(key, 16));
        }

        Ok(Self { round_keys, triple })
    }

    /// Encrypt one 8-byte block with ECB.
    #[must_use]
    pub fn encrypt_block(&self, block: [u8; BLOCK_SIZE]) -> [u8; BLOCK_SIZE] {
        self.encrypt_u64(u64::from_be_bytes(block)).to_be_bytes()
    }

    /// Decrypt one 8-byte block with ECB.
    #[must_use]
    pub fn decrypt_block(&self, block: [u8; BLOCK_SIZE]) -> [u8; BLOCK_SIZE] {
        self.decrypt_u64(u64::from_be_bytes(block)).to_be_bytes()
    }

    /// `av_des_crypt()`: encrypt or decrypt whole blocks.
    ///
    /// A `Some` IV selects CBC and is updated to the last cipher block. A
    /// `None` IV selects ECB. `src` must be a multiple of 8 bytes.
    pub fn crypt(
        &self,
        src: &[u8],
        dst: &mut [u8],
        iv: Option<&mut [u8; BLOCK_SIZE]>,
        decrypt: bool,
    ) -> Result<(), i32> {
        if !src.len().is_multiple_of(BLOCK_SIZE) {
            return Err(AVERROR_EINVAL);
        }
        let dst = dst.get_mut(..src.len()).ok_or(AVERROR_EINVAL)?;
        let cbc = iv.is_some();
        let mut iv_value = iv
            .as_deref()
            .map(|value| u64::from_be_bytes(*value))
            .unwrap_or(0);

        let (src_blocks, _) = src.as_chunks::<BLOCK_SIZE>();
        let (dst_blocks, _) = dst.as_chunks_mut::<BLOCK_SIZE>();
        for (src, dst) in src_blocks.iter().zip(dst_blocks) {
            let out = self.cbc_step(u64::from_be_bytes(*src), &mut iv_value, cbc, decrypt);
            *dst = out.to_be_bytes();
        }

        if let Some(iv) = iv {
            *iv = iv_value.to_be_bytes();
        }
        Ok(())
    }

    /// `av_des_crypt()` with `dst == src`.
    pub fn crypt_in_place(
        &self,
        data: &mut [u8],
        iv: Option<&mut [u8; BLOCK_SIZE]>,
        decrypt: bool,
    ) -> Result<(), i32> {
        if !data.len().is_multiple_of(BLOCK_SIZE) {
            return Err(AVERROR_EINVAL);
        }
        let cbc = iv.is_some();
        let mut iv_value = iv
            .as_deref()
            .map(|value| u64::from_be_bytes(*value))
            .unwrap_or(0);

        let (blocks, _) = data.as_chunks_mut::<BLOCK_SIZE>();
        for block in blocks {
            let out = self.cbc_step(u64::from_be_bytes(*block), &mut iv_value, cbc, decrypt);
            *block = out.to_be_bytes();
        }

        if let Some(iv) = iv {
            *iv = iv_value.to_be_bytes();
        }
        Ok(())
    }

    /// `av_des_mac()`: calculate the CBC-MAC with a zero IV.
    ///
    /// Returns `None` for zero blocks, where the original writes no output.
    /// `data` must be a multiple of 8 bytes.
    pub fn mac(&self, data: &[u8]) -> Result<Option<[u8; BLOCK_SIZE]>, i32> {
        if !data.len().is_multiple_of(BLOCK_SIZE) {
            return Err(AVERROR_EINVAL);
        }
        if data.is_empty() {
            return Ok(None);
        }

        let mut chain = 0u64;
        let (blocks, _) = data.as_chunks::<BLOCK_SIZE>();
        for block in blocks {
            chain = self.encrypt_u64(u64::from_be_bytes(*block) ^ chain);
        }
        Ok(Some(chain.to_be_bytes()))
    }

    fn cbc_step(&self, src: u64, iv: &mut u64, cbc: bool, decrypt: bool) -> u64 {
        if decrypt {
            let plain = self.decrypt_u64(src) ^ *iv;
            *iv = if cbc { src } else { 0 };
            plain
        } else {
            let cipher = self.encrypt_u64(src ^ *iv);
            *iv = if cbc { cipher } else { 0 };
            cipher
        }
    }

    fn encrypt_u64(&self, block: u64) -> u64 {
        if self.triple {
            let block = des_block(block, &self.round_keys[0], false);
            let block = des_block(block, &self.round_keys[1], true);
            des_block(block, &self.round_keys[2], false)
        } else {
            des_block(block, &self.round_keys[0], false)
        }
    }

    fn decrypt_u64(&self, block: u64) -> u64 {
        if self.triple {
            let block = des_block(block, &self.round_keys[2], true);
            let block = des_block(block, &self.round_keys[1], false);
            des_block(block, &self.round_keys[0], true)
        } else {
            des_block(block, &self.round_keys[0], true)
        }
    }
}

fn read_be(key: &[u8], offset: usize) -> u64 {
    u64::from_be_bytes(key[offset..offset + 8].try_into().unwrap())
}

fn gen_round_keys(key: u64) -> [u64; 16] {
    let cd = permute(key, 64, &PC1);
    let mut c = ((cd >> 28) & 0x0fff_ffff) as u32;
    let mut d = (cd & 0x0fff_ffff) as u32;
    let mut round_keys = [0u64; 16];

    for (i, round_key) in round_keys.iter_mut().enumerate() {
        let shift = SHIFTS[i];
        c = rotate_28(c, shift);
        d = rotate_28(d, shift);
        *round_key = permute((u64::from(c) << 28) | u64::from(d), 56, &PC2);
    }
    round_keys
}

fn rotate_28(value: u32, shift: u32) -> u32 {
    ((value << shift) | (value >> (28 - shift))) & 0x0fff_ffff
}

fn des_block(input: u64, round_keys: &[u64; 16], decrypt: bool) -> u64 {
    let block = permute(input, 64, &IP);
    let mut left = (block >> 32) as u32;
    let mut right = block as u32;

    for i in 0..16 {
        let key = round_keys[if decrypt { 15 - i } else { i }];
        let next = left ^ f(right, key);
        left = right;
        right = next;
    }

    permute_inv((u64::from(right) << 32) | u64::from(left), 64, &IP)
}

fn f(right: u32, key: u64) -> u32 {
    let expanded = permute(u64::from(right), 32, &E) ^ key;
    let mut out = 0u32;

    for (i, sbox) in SBOX.iter().enumerate() {
        let six = ((expanded >> (42 - 6 * i)) & 0x3f) as usize;
        let row = ((six & 0x20) >> 4) | (six & 1);
        let col = (six >> 1) & 0xf;
        out = (out << 4) | u32::from(sbox[row][col]);
    }

    permute(u64::from(out), 32, &P) as u32
}

/// Apply a DES permutation table, whose positions start at 1 from the MSB.
fn permute(input: u64, input_bits: u32, table: &[u8]) -> u64 {
    let mut out = 0;
    for &position in table {
        out = (out << 1) | ((input >> (input_bits - u32::from(position))) & 1);
    }
    out
}

/// Apply the inverse of a DES permutation table.
fn permute_inv(input: u64, input_bits: u32, table: &[u8]) -> u64 {
    let mut out = 0;
    for (i, &position) in table.iter().rev().enumerate() {
        out |= ((input >> i) & 1) << (input_bits - u32::from(position));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: [u8; 8] = [0x12, 0x34, 0x56, 0x78, 0x9a, 0xbc, 0xde, 0xf0];
    const PLAIN: [u8; 8] = [0xfe, 0xdc, 0xba, 0x98, 0x76, 0x54, 0x32, 0x10];
    const CIPHER: [u8; 8] = [0x4a, 0xb6, 0x5b, 0x3d, 0x4b, 0x06, 0x15, 0x18];

    fn triple_key() -> [u8; 24] {
        core::array::from_fn(|i| (i * 7 + 3) as u8)
    }

    #[test]
    fn known_des_vector_matches() {
        let des = Des::new(&KEY).unwrap();
        assert_eq!(des.encrypt_block(PLAIN), CIPHER);
        assert_eq!(des.decrypt_block(CIPHER), PLAIN);
    }

    #[test]
    fn ecb_round_trip_matches() {
        let data: Vec<u8> = (0..64).map(|i| (i * 37 + 11) as u8).collect();
        let triple = triple_key();
        for key in [&KEY[..], &triple[..]] {
            let des = Des::new(key).unwrap();
            let mut cipher = vec![0u8; data.len()];
            des.crypt(&data, &mut cipher, None, false).unwrap();
            let mut plain = vec![0u8; data.len()];
            des.crypt(&cipher, &mut plain, None, true).unwrap();
            assert_eq!(plain, data);
        }
    }

    #[test]
    fn cbc_chunks_and_iv_match() {
        let data: Vec<u8> = (0..64).map(|i| (i * 37 + 11) as u8).collect();
        let mut iv = [0u8; BLOCK_SIZE];
        let mut one_iv = [0u8; BLOCK_SIZE];
        for (i, byte) in one_iv.iter_mut().enumerate() {
            *byte = (i * 5 + 2) as u8;
        }
        iv.copy_from_slice(&one_iv);

        let des = Des::new(&triple_key()).unwrap();
        let mut one_shot = vec![0u8; data.len()];
        des.crypt(&data, &mut one_shot, Some(&mut one_iv), false)
            .unwrap();

        let mut chunks = vec![0u8; data.len()];
        let mut pos = 0;
        for len in [8, 16, 40] {
            des.crypt(
                &data[pos..pos + len],
                &mut chunks[pos..pos + len],
                Some(&mut iv),
                false,
            )
            .unwrap();
            pos += len;
        }
        assert_eq!(chunks, one_shot);
        assert_eq!(iv, one_iv);

        let mut decrypted = vec![0u8; data.len()];
        let mut decrypt_iv = [0u8; BLOCK_SIZE];
        for (i, byte) in decrypt_iv.iter_mut().enumerate() {
            *byte = (i * 5 + 2) as u8;
        }
        des.crypt(&one_shot, &mut decrypted, Some(&mut decrypt_iv), true)
            .unwrap();
        assert_eq!(decrypted, data);
    }

    #[test]
    fn in_place_and_mac_match() {
        let data: Vec<u8> = (0..64).map(|i| (i * 37 + 11) as u8).collect();
        let des = Des::new(&KEY).unwrap();
        let mut separate = vec![0u8; data.len()];
        let mut separate_iv = [0u8; BLOCK_SIZE];
        des.crypt(&data, &mut separate, Some(&mut separate_iv), false)
            .unwrap();

        let mut in_place = data.clone();
        let mut in_place_iv = [0u8; BLOCK_SIZE];
        des.crypt_in_place(&mut in_place, Some(&mut in_place_iv), false)
            .unwrap();
        assert_eq!(in_place, separate);
        assert_eq!(in_place_iv, separate_iv);

        let mut mac_cbc = vec![0u8; data.len()];
        let mut mac_iv = [0u8; BLOCK_SIZE];
        des.crypt(&data, &mut mac_cbc, Some(&mut mac_iv), false)
            .unwrap();
        let expected: [u8; BLOCK_SIZE] = mac_cbc[56..].try_into().unwrap();
        assert_eq!(des.mac(&data).unwrap().unwrap(), expected);
        assert_eq!(des.mac(&[]).unwrap(), None);
    }

    #[test]
    fn invalid_keys_and_lengths_are_rejected() {
        let key = [0x11u8; 32];
        for len in [0, 7, 9, 16, 32] {
            assert_eq!(Des::new(&key[..len]).err(), Some(AVERROR_EINVAL));
        }

        let des = Des::new(&KEY).unwrap();
        let mut out = [0u8; 8];
        assert_eq!(
            des.crypt(&[0u8; 7], &mut out, None, false).err(),
            Some(AVERROR_EINVAL)
        );
        assert_eq!(
            des.crypt(&[0u8; 8], &mut out[..4], None, false).err(),
            Some(AVERROR_EINVAL)
        );
        assert_eq!(des.mac(&[0u8; 7]).err(), Some(AVERROR_EINVAL));
    }
}
