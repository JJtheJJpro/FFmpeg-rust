//! Byte swapping and native-endian conversion.
//!
//! Rust counterpart of `libavutil/bswap.h`.
//!
//! The original file is licensed under the GNU Lesser General Public License;
//! see `libavutil/bswap.h` in the original tree for the full notice.
//!
//! The header has inline functions and constant-expression macros. Rust const
//! functions cover both forms: `AV_BSWAP16C()` uses [`av_bswap16`], and the
//! `AV_BE2NE*C()`/`AV_LE2NE*C()` macros use the conversion functions below.

/// `av_bswap16()` and `AV_BSWAP16C()`: reverse the two bytes.
#[must_use]
pub const fn av_bswap16(value: u16) -> u16 {
    value.swap_bytes()
}

/// `av_bswap32()` and `AV_BSWAP32C()`: reverse the four bytes.
#[must_use]
pub const fn av_bswap32(value: u32) -> u32 {
    value.swap_bytes()
}

/// `av_bswap64()` and `AV_BSWAP64C()`: reverse the eight bytes.
#[must_use]
pub const fn av_bswap64(value: u64) -> u64 {
    value.swap_bytes()
}

/// `av_be2ne16()` and `AV_BE2NE16C()`: big-endian to native-endian.
#[must_use]
pub const fn av_be2ne16(value: u16) -> u16 {
    u16::from_be(value)
}

/// `av_be2ne32()` and `AV_BE2NE32C()`: big-endian to native-endian.
#[must_use]
pub const fn av_be2ne32(value: u32) -> u32 {
    u32::from_be(value)
}

/// `av_be2ne64()` and `AV_BE2NE64C()`: big-endian to native-endian.
#[must_use]
pub const fn av_be2ne64(value: u64) -> u64 {
    u64::from_be(value)
}

/// `av_le2ne16()` and `AV_LE2NE16C()`: little-endian to native-endian.
#[must_use]
pub const fn av_le2ne16(value: u16) -> u16 {
    u16::from_le(value)
}

/// `av_le2ne32()` and `AV_LE2NE32C()`: little-endian to native-endian.
#[must_use]
pub const fn av_le2ne32(value: u32) -> u32 {
    u32::from_le(value)
}

/// `av_le2ne64()` and `AV_LE2NE64C()`: little-endian to native-endian.
#[must_use]
pub const fn av_le2ne64(value: u64) -> u64 {
    u64::from_le(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swaps_and_native_conversions_match_the_header() {
        assert_eq!(av_bswap16(0x1234), 0x3412);
        assert_eq!(av_bswap32(0x1234_5678), 0x7856_3412);
        assert_eq!(av_bswap64(0x0123_4567_89ab_cdef), 0xefcd_ab89_6745_2301);

        let big = cfg!(target_endian = "big");
        assert_eq!(av_be2ne16(0x1234), if big { 0x1234 } else { 0x3412 });
        assert_eq!(
            av_be2ne32(0x1234_5678),
            if big { 0x1234_5678 } else { 0x7856_3412 }
        );
        assert_eq!(
            av_be2ne64(0x0123_4567_89ab_cdef),
            if big {
                0x0123_4567_89ab_cdef
            } else {
                0xefcd_ab89_6745_2301
            }
        );
        assert_eq!(av_le2ne16(0x1234), if big { 0x3412 } else { 0x1234 });
        assert_eq!(
            av_le2ne32(0x1234_5678),
            if big { 0x7856_3412 } else { 0x1234_5678 }
        );
        assert_eq!(
            av_le2ne64(0x0123_4567_89ab_cdef),
            if big {
                0xefcd_ab89_6745_2301
            } else {
                0x0123_4567_89ab_cdef
            }
        );
    }
}
