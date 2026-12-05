//! Adler-32 checksum.
//!
//! Rust counterpart of `libavutil/adler32.c` and `libavutil/adler32.h`.
//!
//! Copyright (C) 1995 Mark Adler
//!
//! This software is provided 'as-is', without any express or implied
//! warranty.  In no event will the authors be held liable for any damages
//! arising from the use of this software.
//!
//! Permission is granted to anyone to use this software for any purpose,
//! including commercial applications, and to alter it and redistribute it
//! freely, subject to the following restrictions:
//!
//! 1. The origin of this software must not be misrepresented; you must not
//!    claim that you wrote the original software. If you use this software
//!    in a product, an acknowledgment in the product documentation would be
//!    appreciated but is not required.
//! 2. Altered source versions must be plainly marked as such, and must not be
//!    misrepresented as being the original software.
//! 3. This notice may not be removed or altered from any source distribution.

/// Adler-32 checksum value.
pub type AvAdler = u32;

/// Largest prime smaller than 65536.
const BASE: u32 = 65521;

/// Calculate the Adler-32 checksum of a buffer.
///
/// Passing the return value to a subsequent call allows the checksum of
/// several buffers to be calculated as though they were concatenated.
///
/// The original also has an eight-way interleaved 64-bit inner loop, selected
/// at build time by `HAVE_FAST_64BIT`, `HAVE_FAST_UNALIGNED` and
/// `CONFIG_SMALL`. It is a pure optimization: it produces the same checksum as
/// the generic loop implemented here, which is the one FFmpeg compiles when
/// those conditions do not hold.
pub fn adler32_update(adler: AvAdler, buf: &[u8]) -> AvAdler {
    let mut s1 = adler & 0xffff;
    let mut s2 = adler >> 16;
    let mut rest = buf;

    while !rest.is_empty() {
        // Unroll by four while enough data remains and s2 cannot overflow.
        while rest.len() > 4 && s2 < (1u32 << 31) {
            for _ in 0..4 {
                s1 += u32::from(rest[0]);
                s2 += s1;
                rest = &rest[1..];
            }
        }

        s1 += u32::from(rest[0]);
        s2 += s1;
        rest = &rest[1..];

        s1 %= BASE;
        s2 %= BASE;
    }

    (s2 << 16) | s1
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Straightforward reference implementation of Adler-32.
    fn reference(adler: AvAdler, buf: &[u8]) -> AvAdler {
        let mut s1 = adler & 0xffff;
        let mut s2 = adler >> 16;
        for &b in buf {
            s1 = (s1 + u32::from(b)) % BASE;
            s2 = (s2 + s1) % BASE;
        }
        (s2 << 16) | s1
    }

    #[test]
    fn empty_input_keeps_the_low_words() {
        assert_eq!(adler32_update(1, &[]), 1);
        assert_eq!(adler32_update(0, &[]), 0);
    }

    #[test]
    fn known_vector() {
        // The example from the Adler-32 specification.
        assert_eq!(adler32_update(1, b"Wikipedia"), 0x11E6_0398);
    }

    #[test]
    fn incremental_matches_one_shot() {
        let one_shot = adler32_update(1, b"Wikipedia");
        let split = adler32_update(adler32_update(1, b"Wiki"), b"pedia");
        assert_eq!(one_shot, split);
    }

    #[test]
    fn matches_reference_including_block_boundaries() {
        // Lengths around the four-byte unroll boundary and the 5552-byte
        // block size at which zlib-style implementations start reducing.
        let data: Vec<u8> = (0..10_000u32).map(|i| (i * 31 + 7) as u8).collect();
        for len in [
            0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 15, 16, 17, 4095, 5552, 5553, 9999,
        ] {
            let slice = &data[..len];
            assert_eq!(
                adler32_update(1, slice),
                reference(1, slice),
                "length {len} disagrees with the reference implementation"
            );
        }
    }

    #[test]
    fn chained_updates_match_reference_for_all_single_byte_splits() {
        let data = b"abcdefghijklmnopqrstuvwxyz0123456789";
        for split in 0..=data.len() {
            let chained = adler32_update(adler32_update(1, &data[..split]), &data[split..]);
            assert_eq!(chained, reference(1, data), "split at {split}");
        }
    }
}
