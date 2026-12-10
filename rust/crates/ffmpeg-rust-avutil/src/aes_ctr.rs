//! AES-128 CTR mode.
//!
//! Rust counterpart of `libavutil/aes_ctr.c` and `libavutil/aes_ctr.h`.
//!
//! The original files are licensed under the GNU Lesser General Public License;
//! see `libavutil/aes_ctr.c` in the original tree for the full notice.
//!
//! [`AesCtr::new`] replaces `av_aes_ctr_alloc()` plus `av_aes_ctr_init()`, and
//! dropping the context replaces `av_aes_ctr_free()`. The original's
//! `av_aes_ctr_set_random_iv()` is not ported; the caller supplies the IV.
//! [`AesCtr::crypt`] writes to a separate buffer, and
//! [`AesCtr::crypt_in_place`] covers the original's `dst == src` case.

use crate::aes::Aes;
use crate::error::AVERROR_EINVAL;

/// The AES-CTR key size, in bytes.
pub const KEY_SIZE: usize = 16;
/// The AES-CTR IV size, in bytes.
pub const IV_SIZE: usize = 8;
/// The AES block size, in bytes.
const BLOCK_SIZE: usize = 16;

/// `AVAESCTR`: an AES-128 CTR keystream and counter.
pub struct AesCtr {
    counter: [u8; BLOCK_SIZE],
    keystream: [u8; BLOCK_SIZE],
    block_offset: usize,
    aes: Aes,
}

impl AesCtr {
    /// `av_aes_ctr_alloc()` and `av_aes_ctr_init()`: make a context for `key`.
    ///
    /// The first [`KEY_SIZE`] bytes of `key` are used. A shorter key returns
    /// `AVERROR(EINVAL)`. The counter starts at zero.
    pub fn new(key: &[u8]) -> Result<Self, i32> {
        if key.len() < KEY_SIZE {
            return Err(AVERROR_EINVAL);
        }
        Ok(Self {
            counter: [0; BLOCK_SIZE],
            keystream: [0; BLOCK_SIZE],
            block_offset: 0,
            aes: Aes::new(&key[..KEY_SIZE], 128, false)?,
        })
    }

    /// `av_aes_ctr_set_iv()`: set the 8-byte IV and clear the block counter.
    pub fn set_iv(&mut self, iv: &[u8; IV_SIZE]) {
        self.counter[..IV_SIZE].copy_from_slice(iv);
        self.counter[IV_SIZE..].fill(0);
        self.block_offset = 0;
    }

    /// `av_aes_ctr_set_full_iv()`: set the full 16-byte counter.
    pub fn set_full_iv(&mut self, iv: &[u8; BLOCK_SIZE]) {
        self.counter = *iv;
        self.block_offset = 0;
    }

    /// `av_aes_ctr_get_iv()`: the current 16-byte counter.
    pub fn iv(&self) -> &[u8; BLOCK_SIZE] {
        &self.counter
    }

    /// `av_aes_ctr_increment_iv()`: increment the top 64 bits and clear the
    /// bottom 64 bits.
    pub fn increment_iv(&mut self) {
        increment_be64(&mut self.counter[..IV_SIZE]);
        self.counter[IV_SIZE..].fill(0);
        self.block_offset = 0;
    }

    /// `av_aes_ctr_crypt()`: XOR the keystream into `src` and write to `dst`.
    ///
    /// `dst` must be at least as long as `src`. The counter and a partial block
    /// carry over between calls, as in the original.
    pub fn crypt(&mut self, src: &[u8], dst: &mut [u8]) -> Result<(), i32> {
        if dst.len() < src.len() {
            return Err(AVERROR_EINVAL);
        }
        let dst = &mut dst[..src.len()];
        dst.copy_from_slice(src);
        self.crypt_in_place(dst);
        Ok(())
    }

    /// The `dst == src` form of [`AesCtr::crypt`].
    pub fn crypt_in_place(&mut self, mut data: &mut [u8]) {
        if self.block_offset != 0 && !data.is_empty() {
            let offset = self.block_offset;
            let left = core::cmp::min(data.len(), BLOCK_SIZE - offset);
            xor_keystream(&mut data[..left], &self.keystream[offset..offset + left]);
            self.block_offset = (offset + left) & (BLOCK_SIZE - 1);
            data = &mut data[left..];
        }
        while data.len() >= BLOCK_SIZE {
            self.next_keystream();
            xor_keystream(&mut data[..BLOCK_SIZE], &self.keystream);
            data = &mut data[BLOCK_SIZE..];
        }
        if !data.is_empty() {
            self.next_keystream();
            xor_keystream(data, &self.keystream);
            self.block_offset = data.len();
        }
    }

    fn next_keystream(&mut self) {
        let counter = self.counter;
        self.aes
            .crypt(&counter, &mut self.keystream, 1, None)
            .expect("AES block is 16 bytes");
        increment_be64(&mut self.counter[IV_SIZE..]);
    }
}

fn xor_keystream(data: &mut [u8], keystream: &[u8]) {
    for (byte, key) in data.iter_mut().zip(keystream) {
        *byte ^= key;
    }
}

fn increment_be64(bytes: &mut [u8]) {
    for byte in bytes.iter_mut().rev() {
        let (value, carry) = byte.overflowing_add(1);
        *byte = value;
        if !carry {
            break;
        }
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

    const NIST_KEY: &str = "2b7e151628aed2a6abf7158809cf4f3c";
    const NIST_COUNTER: &str = "f0f1f2f3f4f5f6f7f8f9fafbfcfdfeff";
    const NIST_PLAIN: &str = "6bc1bee22e409f96e93d7e117393172a\
                              ae2d8a571e03ac9c9eb76fac45af8e51\
                              30c81c46a35ce411e5fbc1191a0a52ef\
                              f69f2445df4f9b17ad2b417be66c3710";
    const NIST_CIPHER: &str = "874d6191b620e3261bef6864990db6ce\
                               9806f66b7970fdff8617187bb9fffdff\
                               5ae4df3edbd5d35e5b4f09020db03eab\
                               1e031dda2fbe03d1792170a0f3009cee";

    #[test]
    fn nist_ctr_vector_matches() {
        let key = hex_decode(NIST_KEY);
        let counter: [u8; BLOCK_SIZE] = hex_decode(NIST_COUNTER).try_into().unwrap();
        let plain = hex_decode(NIST_PLAIN);
        let expected = hex_decode(NIST_CIPHER);

        let mut ctr = AesCtr::new(&key).unwrap();
        ctr.set_full_iv(&counter);
        let mut out = [0u8; 64];
        ctr.crypt(&plain, &mut out).unwrap();
        assert_eq!(out.as_slice(), expected.as_slice(), "CTR encrypt");
        assert_eq!(
            ctr.iv().as_slice(),
            hex_decode("f0f1f2f3f4f5f6f7f8f9fafbfcfdff03").as_slice(),
            "counter after four blocks"
        );

        let mut ctr = AesCtr::new(&key).unwrap();
        ctr.set_full_iv(&counter);
        let mut back = [0u8; 64];
        ctr.crypt(&expected, &mut back).unwrap();
        assert_eq!(back.as_slice(), plain.as_slice(), "CTR decrypt");
    }

    #[test]
    fn chunked_and_in_place_match_one_shot() {
        let key = hex_decode(NIST_KEY);
        let counter: [u8; BLOCK_SIZE] = hex_decode(NIST_COUNTER).try_into().unwrap();
        let plain = hex_decode(NIST_PLAIN);

        let mut one = AesCtr::new(&key).unwrap();
        one.set_full_iv(&counter);
        let mut expected = [0u8; 64];
        one.crypt(&plain, &mut expected).unwrap();

        let mut chunked = AesCtr::new(&key).unwrap();
        chunked.set_full_iv(&counter);
        let mut out = [0u8; 64];
        let mut pos = 0;
        for len in [5, 11, 20, 28] {
            chunked
                .crypt(&plain[pos..pos + len], &mut out[pos..pos + len])
                .unwrap();
            pos += len;
        }
        assert_eq!(out.as_slice(), expected.as_slice(), "chunked crypt");
        assert_eq!(chunked.iv(), one.iv(), "chunked counter");

        let mut in_place = AesCtr::new(&key).unwrap();
        in_place.set_full_iv(&counter);
        let mut data = plain;
        in_place.crypt_in_place(&mut data);
        assert_eq!(data.as_slice(), expected.as_slice(), "in-place crypt");
        assert_eq!(in_place.iv(), one.iv(), "in-place counter");
    }

    #[test]
    fn iv_setters_and_increments_match() {
        let mut ctr = AesCtr::new(&[0u8; KEY_SIZE]).unwrap();
        assert_eq!(ctr.iv(), &[0u8; BLOCK_SIZE]);

        let iv = [1, 2, 3, 4, 5, 6, 7, 8];
        ctr.set_iv(&iv);
        assert_eq!(&ctr.iv()[..IV_SIZE], iv.as_slice());
        assert_eq!(&ctr.iv()[IV_SIZE..], [0u8; IV_SIZE].as_slice());

        let full = [0x11; BLOCK_SIZE];
        ctr.set_full_iv(&full);
        assert_eq!(ctr.iv(), &full);

        ctr.increment_iv();
        let mut expected = full;
        expected[..IV_SIZE].copy_from_slice(&[0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x12]);
        expected[IV_SIZE..].fill(0);
        assert_eq!(ctr.iv(), &expected);

        ctr.set_full_iv(&[0xff; BLOCK_SIZE]);
        ctr.increment_iv();
        assert_eq!(ctr.iv(), &[0u8; BLOCK_SIZE], "top counter wraps");

        let mut low = [0u8; BLOCK_SIZE];
        low[IV_SIZE..].fill(0xff);
        ctr.set_full_iv(&low);
        let mut out = [0u8; BLOCK_SIZE];
        ctr.crypt(&[0u8; BLOCK_SIZE], &mut out).unwrap();
        assert_eq!(&ctr.iv()[..IV_SIZE], [0u8; IV_SIZE].as_slice());
        assert_eq!(
            &ctr.iv()[IV_SIZE..],
            [0u8; IV_SIZE].as_slice(),
            "low counter wraps"
        );
    }

    #[test]
    fn invalid_keys_and_short_outputs_are_rejected() {
        let err = AesCtr::new(&[0u8; KEY_SIZE - 1])
            .err()
            .expect("short key accepted");
        assert_eq!(err, AVERROR_EINVAL);

        let mut ctr = AesCtr::new(&[0u8; KEY_SIZE]).unwrap();
        let err = ctr
            .crypt(&[0u8; BLOCK_SIZE], &mut [0u8; BLOCK_SIZE - 1])
            .expect_err("short output accepted");
        assert_eq!(err, AVERROR_EINVAL);

        let before = *ctr.iv();
        ctr.crypt(&[], &mut []).unwrap();
        assert_eq!(ctr.iv(), &before, "empty crypt changes the counter");
    }
}
