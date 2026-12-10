//! RC4 stream cipher.
//!
//! Rust counterpart of `libavutil/rc4.c` and `libavutil/rc4.h`.
//!
//! The original files are licensed under the GNU Lesser General Public License;
//! see `libavutil/rc4.c` in the original tree for the full notice.
//!
//! [`Rc4::new`] replaces `av_rc4_alloc()` plus `av_rc4_init()`, and dropping the
//! context replaces `av_free()`. [`Rc4::crypt`] writes to a separate buffer,
//! [`Rc4::crypt_in_place`] covers the original `dst == src` case, and
//! [`Rc4::keystream`] covers the original `src == NULL` case. The original
//! `key_bits` argument is replaced by the slice length, so keys must be a whole
//! number of bytes. The unused `iv` and `decrypt` arguments are not exposed.
//! Empty keys return `AVERROR(EINVAL)`; the original would read past the key.

use crate::error::AVERROR_EINVAL;

/// `AVRC4`: an RC4 stream state.
pub struct Rc4 {
    state: [u8; 256],
    x: u8,
    y: u8,
}

impl Rc4 {
    /// `av_rc4_init()`: make a context from `key`.
    ///
    /// The key must not be empty.
    pub fn new(key: &[u8]) -> Result<Self, i32> {
        if key.is_empty() {
            return Err(AVERROR_EINVAL);
        }

        let mut state: [u8; 256] = core::array::from_fn(|i| i as u8);
        let mut y = 0u8;
        for i in 0..256 {
            y = y.wrapping_add(state[i]).wrapping_add(key[i % key.len()]);
            state.swap(i, usize::from(y));
        }
        let prga_y = state[1];

        Ok(Self {
            state,
            x: 1,
            y: prga_y,
        })
    }

    /// `av_rc4_crypt()` with a separate source and destination.
    ///
    /// The output uses the first `src.len()` bytes of `dst`. A short `dst`
    /// returns `AVERROR(EINVAL)` and leaves the stream state unchanged.
    pub fn crypt(&mut self, src: &[u8], dst: &mut [u8]) -> Result<(), i32> {
        let dst = dst.get_mut(..src.len()).ok_or(AVERROR_EINVAL)?;
        for (dst, src) in dst.iter_mut().zip(src) {
            *dst = *src ^ self.next_byte();
        }
        Ok(())
    }

    /// `av_rc4_crypt()` with `dst == src`.
    pub fn crypt_in_place(&mut self, data: &mut [u8]) {
        for byte in data {
            *byte ^= self.next_byte();
        }
    }

    /// `av_rc4_crypt()` with `src == NULL`: fill `dst` with keystream bytes.
    pub fn keystream(&mut self, dst: &mut [u8]) {
        for byte in dst {
            *byte = self.next_byte();
        }
    }

    /// One RC4 PRGA step.
    fn next_byte(&mut self) -> u8 {
        let x = usize::from(self.x);
        let y = usize::from(self.y);
        let sum = self.state[x].wrapping_add(self.state[y]);
        self.state.swap(x, y);
        let byte = self.state[usize::from(sum)];
        self.x = self.x.wrapping_add(1);
        self.y = self.y.wrapping_add(self.state[usize::from(self.x)]);
        byte
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: [u8; 16] = [
        0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d, 0x0e, 0x0f,
        0x10,
    ];

    #[test]
    fn rfc6229_keystream_matches() {
        let vectors = [
            (5, [0xb2, 0x39, 0x63, 0x05, 0xf0, 0x3d, 0xc0, 0x27]),
            (7, [0x29, 0x3f, 0x02, 0xd4, 0x7f, 0x37, 0xc9, 0xb6]),
            (8, [0x97, 0xab, 0x8a, 0x1b, 0xf0, 0xaf, 0xb9, 0x61]),
            (16, [0x9a, 0xc7, 0xcc, 0x9a, 0x60, 0x9d, 0x1e, 0xf7]),
        ];
        for (len, expected) in vectors {
            let mut rc4 = Rc4::new(&KEY[..len]).unwrap();
            let mut out = [0u8; 8];
            rc4.keystream(&mut out);
            assert_eq!(out, expected, "{len}-byte key");
        }
    }

    #[test]
    fn streaming_updates_match_one_shot_and_round_trip() {
        let plain: [u8; 128] = core::array::from_fn(|i| (i * 37 + 11) as u8);
        let mut one_shot = Rc4::new(&KEY).unwrap();
        let mut expected = [0u8; 128];
        one_shot.crypt(&plain, &mut expected).unwrap();

        for chunk in [1, 5, 15, 16, 17, 64] {
            let mut encrypt = Rc4::new(&KEY).unwrap();
            let mut out = [0u8; 128];
            let mut pos = 0;
            for part in plain.chunks(chunk) {
                encrypt
                    .crypt(part, &mut out[pos..pos + part.len()])
                    .unwrap();
                pos += part.len();
            }
            assert_eq!(out, expected, "chunk size {chunk}");

            let mut decrypt = Rc4::new(&KEY).unwrap();
            let mut back = [0u8; 128];
            pos = 0;
            for part in expected.chunks(chunk) {
                decrypt
                    .crypt(part, &mut back[pos..pos + part.len()])
                    .unwrap();
                pos += part.len();
            }
            assert_eq!(back, plain, "chunk size {chunk}");
        }
    }

    #[test]
    fn in_place_crypt_matches_separate_buffers() {
        let plain: [u8; 128] = core::array::from_fn(|i| (i * 37 + 11) as u8);
        let mut expected = [0u8; 128];
        let mut encrypt = Rc4::new(&KEY).unwrap();
        encrypt.crypt(&plain, &mut expected).unwrap();

        let mut buf = plain;
        let mut rc4 = Rc4::new(&KEY).unwrap();
        rc4.crypt_in_place(&mut buf);
        assert_eq!(buf, expected);

        let mut rc4 = Rc4::new(&KEY).unwrap();
        rc4.crypt_in_place(&mut buf);
        assert_eq!(buf, plain);
    }

    #[test]
    fn empty_keys_and_short_outputs_are_rejected() {
        assert_eq!(Rc4::new(&[]).err(), Some(AVERROR_EINVAL));

        let key = [1u8, 2, 3];
        let mut rc4 = Rc4::new(&key).unwrap();
        let mut short = [0u8; 2];
        assert_eq!(rc4.crypt(&[0u8; 3], &mut short).err(), Some(AVERROR_EINVAL));

        let mut fresh = Rc4::new(&key).unwrap();
        let mut first = [0u8; 8];
        let mut second = [0u8; 8];
        rc4.keystream(&mut first);
        fresh.keystream(&mut second);
        assert_eq!(first, second);
    }
}
