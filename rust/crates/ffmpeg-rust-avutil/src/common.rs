//! Shared integer, floating point and UTF conversion helpers.
//!
//! Rust counterpart of `libavutil/common.h`.
//!
//! The original file is licensed under the GNU Lesser General Public License;
//! see `libavutil/common.h` in the original tree for the full notice.
//!
//! The header's type-generic macros are exposed as concrete functions: the
//! 32-bit signed forms of `RSHIFT`, `ROUNDED_DIV`, `AV_CEIL_RSHIFT`, `FFUDIV`,
//! `FFUMOD`, `FFABS`, `FFSIGN`, `FFNABS` and `FFABSU`, and the exact C return
//! types for the clipping functions. `FFABS64U` keeps its 64-bit form. Callers
//! that used another integer width in the original need the corresponding Rust
//! width; nothing in the port does yet.
//!
//! The recorded build has `ASSERT_LEVEL` 0, so the aborting range assertions in
//! `av_clip*()` and `av_zero_extend()` are not reproduced. Shift counts outside
//! the ranges the header documents are undefined in both implementations.
//! `FFABS(INT_MIN)` is undefined in C; the Rust function wraps like the
//! optimized original, so debug and release builds agree.

use crate::intmath::av_log2;

/// `RSHIFT()`: divide by `2^b` with rounding to nearest, for `b` in `0..=30`.
#[must_use]
pub fn rshift(a: i32, b: i32) -> i32 {
    let half = (1i32 << b) >> 1;
    if a > 0 {
        a.wrapping_add(half) >> b
    } else {
        a.wrapping_add(half).wrapping_sub(1) >> b
    }
}

/// `ROUNDED_DIV()`: divide by `b` with rounding to nearest, for `b > 0`.
#[must_use]
pub fn rounded_div(a: i32, b: i32) -> i32 {
    if a >= 0 {
        a.wrapping_add(b >> 1) / b
    } else {
        a.wrapping_sub(b >> 1) / b
    }
}

/// `AV_CEIL_RSHIFT()`: divide by `2^b` rounded toward `+inf`, for `b >= 0`.
///
/// The header has a faster expression for constant `b`, but both forms agree
/// for every value the runtime expression defines, including negative `a`.
#[must_use]
pub fn av_ceil_rshift(a: i32, b: i32) -> i32 {
    a.wrapping_neg().wrapping_shr(b as u32).wrapping_neg()
}

/// `FFUDIV()`: floor division, for `b > 0`.
#[must_use]
pub fn ffudiv(a: i32, b: i32) -> i32 {
    let dividend = if a > 0 {
        a
    } else {
        a.wrapping_sub(b).wrapping_add(1)
    };
    dividend / b
}

/// `FFUMOD()`: the non-negative remainder matching [`ffudiv`].
#[must_use]
pub fn ffumod(a: i32, b: i32) -> i32 {
    a.wrapping_sub(b.wrapping_mul(ffudiv(a, b)))
}

/// `FFABS()` for 32-bit values. `INT_MIN` wraps, as in the optimized original.
#[must_use]
pub fn ffabs(a: i32) -> i32 {
    if a >= 0 { a } else { a.wrapping_neg() }
}

/// `FFSIGN()`: `1` for positive values, `-1` otherwise (including zero).
#[must_use]
pub fn ffsign(a: i32) -> i32 {
    if a > 0 { 1 } else { -1 }
}

/// `FFNABS()`: negative absolute value; `INT_MIN` is already negative.
#[must_use]
pub fn ffnabs(a: i32) -> i32 {
    if a <= 0 { a } else { a.wrapping_neg() }
}

/// `FFABSU()`: the unsigned magnitude of an `int`, valid for `INT_MIN`.
#[must_use]
pub fn ffabsu(a: i32) -> u32 {
    if a <= 0 {
        (a as u32).wrapping_neg()
    } else {
        a as u32
    }
}

/// `FFABS64U()`: the unsigned magnitude of an `int64_t`, valid for
/// `INT64_MIN`.
#[must_use]
pub fn ffabs64u(a: i64) -> u64 {
    if a <= 0 {
        (a as u64).wrapping_neg()
    } else {
        a as u64
    }
}

/// `av_clip()`: clip into `amin..=amax`.
#[must_use]
pub fn av_clip(a: i32, amin: i32, amax: i32) -> i32 {
    if a < amin {
        amin
    } else if a > amax {
        amax
    } else {
        a
    }
}

/// `av_clip64()`: clip a 64-bit value into `amin..=amax`.
#[must_use]
pub fn av_clip64(a: i64, amin: i64, amax: i64) -> i64 {
    if a < amin {
        amin
    } else if a > amax {
        amax
    } else {
        a
    }
}

/// `av_clip_uint8()`: clip into `0..=255`.
#[must_use]
pub fn av_clip_uint8(a: i32) -> u8 {
    if a & !0xFF != 0 {
        (!a >> 31) as u8
    } else {
        a as u8
    }
}

/// `av_clip_int8()`: clip into `-128..=127`.
#[must_use]
pub fn av_clip_int8(a: i32) -> i8 {
    if a.wrapping_add(0x80) & !0xFF != 0 {
        ((a >> 31) ^ 0x7F) as i8
    } else {
        a as i8
    }
}

/// `av_clip_uint16()`: clip into `0..=65535`.
#[must_use]
pub fn av_clip_uint16(a: i32) -> u16 {
    if a & !0xFFFF != 0 {
        (!a >> 31) as u16
    } else {
        a as u16
    }
}

/// `av_clip_int16()`: clip into `-32768..=32767`.
#[must_use]
pub fn av_clip_int16(a: i32) -> i16 {
    if a.wrapping_add(0x8000) & !0xFFFF != 0 {
        ((a >> 31) ^ 0x7FFF) as i16
    } else {
        a as i16
    }
}

/// `av_clipl_int32()`: clip a 64-bit value into the `int32_t` range.
#[must_use]
pub fn av_clipl_int32(a: i64) -> i32 {
    if a.wrapping_add(0x8000_0000) & !0xFFFF_FFFF != 0 {
        ((a >> 63) as i32) ^ 0x7FFF_FFFF
    } else {
        a as i32
    }
}

/// `av_clip_intp2()`: clip into `-(2^p)..=(2^p - 1)`, for `p` in `0..=30`.
#[must_use]
pub fn av_clip_intp2(a: i32, p: i32) -> i32 {
    let mask = (1i32 << p).wrapping_sub(1);
    let range_mask = (2u32 << p).wrapping_sub(1);
    if (a as u32).wrapping_add(1u32 << p) & !range_mask != 0 {
        (a >> 31) ^ mask
    } else {
        a
    }
}

/// `av_clip_uintp2()`: clip into `0..=(2^p - 1)`, for `p` in `0..=31`.
#[must_use]
pub fn av_clip_uintp2(a: i32, p: i32) -> u32 {
    let mask = (1u32 << p).wrapping_sub(1);
    if a as u32 & !mask != 0 {
        ((!a >> 31) as u32) & mask
    } else {
        a as u32
    }
}

/// `av_zero_extend()`: clear the bits above position `p`, for `p` in `0..=31`.
#[must_use]
pub fn av_zero_extend(a: u32, p: u32) -> u32 {
    a & (1u32 << p).wrapping_sub(1)
}

/// `av_sat_add32()`: add with signed saturation.
#[must_use]
pub fn av_sat_add32(a: i32, b: i32) -> i32 {
    av_clipl_int32(i64::from(a) + i64::from(b))
}

/// `av_sat_dadd32()`: `a + sat(2 * b)` with saturation at both stages.
#[must_use]
pub fn av_sat_dadd32(a: i32, b: i32) -> i32 {
    av_sat_add32(a, av_sat_add32(b, b))
}

/// `av_sat_sub32()`: subtract with signed saturation.
#[must_use]
pub fn av_sat_sub32(a: i32, b: i32) -> i32 {
    av_clipl_int32(i64::from(a) - i64::from(b))
}

/// `av_sat_dsub32()`: `a - sat(2 * b)` with saturation at both stages.
#[must_use]
pub fn av_sat_dsub32(a: i32, b: i32) -> i32 {
    av_sat_sub32(a, av_sat_add32(b, b))
}

/// `av_sat_add64()`: 64-bit addition with signed saturation.
#[must_use]
pub fn av_sat_add64(a: i64, b: i64) -> i64 {
    match a.checked_add(b) {
        Some(sum) => sum,
        None if b < 0 => i64::MIN,
        None => i64::MAX,
    }
}

/// `av_sat_sub64()`: 64-bit subtraction with signed saturation.
#[must_use]
pub fn av_sat_sub64(a: i64, b: i64) -> i64 {
    match a.checked_sub(b) {
        Some(difference) => difference,
        None if b < 0 => i64::MAX,
        None => i64::MIN,
    }
}

/// `av_clipf()`: clip a float into `amin..=amax`.
///
/// As documented in the header, a NaN or `-inf` becomes `amin` and `+inf`
/// becomes `amax`.
#[must_use]
pub fn av_clipf(a: f32, amin: f32, amax: f32) -> f32 {
    let max = if a > amin { a } else { amin };
    if max > amax { amax } else { max }
}

/// `av_clipd()`: clip a double into `amin..=amax`, with the same NaN and
/// infinity behavior as [`av_clipf`].
#[must_use]
pub fn av_clipd(a: f64, amin: f64, amax: f64) -> f64 {
    let max = if a > amin { a } else { amin };
    if max > amax { amax } else { max }
}

/// `av_ceil_log2()`: `ceil(log2(x))` for signed `x`.
///
/// The original converts `x` to unsigned before subtracting and shifting, so
/// `av_ceil_log2(0)` is 31.
#[must_use]
pub fn av_ceil_log2(x: i32) -> i32 {
    av_log2((x as u32).wrapping_sub(1) << 1)
}

/// `av_popcount()`: number of set bits.
#[must_use]
pub fn av_popcount(value: u32) -> i32 {
    value.count_ones() as i32
}

/// `av_popcount64()`: number of set bits in a 64-bit value.
#[must_use]
pub fn av_popcount64(value: u64) -> i32 {
    value.count_ones() as i32
}

/// `av_parity()`: the parity of the set bits.
///
/// `intmath.h` defines the same public name as a compiler builtin; this is the
/// `common.h` fallback spelling, and it delegates so there is one implementation.
#[must_use]
pub fn av_parity(value: u32) -> i32 {
    crate::intmath::av_parity(value)
}

fn next_byte(input: &mut &[u8]) -> Option<u32> {
    let (&byte, rest) = input.split_first()?;
    *input = rest;
    Some(u32::from(byte))
}

/// `GET_UTF8()`: decode one UTF-8 sequence from `input`.
///
/// The function consumes the bytes it reads, including a bad continuation
/// byte, and leaves the rest of `input` for the caller. It returns `None` for
/// an invalid lead byte, a bad continuation, or a truncated sequence. The
/// original performs the same checks; it does not reject overlong forms.
#[must_use]
pub fn get_utf8(input: &mut &[u8]) -> Option<u32> {
    let mut value = next_byte(input)?;
    let mut top = (value & 128) >> 1;
    if value & 0xc0 == 0x80 || value >= 0xfe {
        return None;
    }
    while value & top != 0 {
        let tmp = next_byte(input)?.wrapping_sub(128);
        if tmp >> 6 != 0 {
            return None;
        }
        value = (value << 6).wrapping_add(tmp);
        top <<= 5;
    }
    value &= (top << 1).wrapping_sub(1);
    Some(value)
}

fn next_word(input: &mut &[u16]) -> Option<u32> {
    let (&word, rest) = input.split_first()?;
    *input = rest;
    Some(u32::from(word))
}

/// `GET_UTF16()`: decode one UTF-16 value from `input`.
///
/// A high surrogate must be followed by a low surrogate; either half alone is
/// an error. The function consumes the words it reads.
#[must_use]
pub fn get_utf16(input: &mut &[u16]) -> Option<u32> {
    let value = next_word(input)?;
    let hi = value.wrapping_sub(0xD800);
    if hi < 0x800 {
        let lo = next_word(input)?.wrapping_sub(0xDC00);
        if lo > 0x3FF || hi > 0x3FF {
            return None;
        }
        return Some((hi << 10) + 0x10000 + lo);
    }
    Some(value)
}

/// `PUT_UTF8()`: emit the UTF-8 encoding of `value` through `put`.
///
/// The original accepts values beyond the Unicode range and encodes them in up
/// to 7 bytes; the port keeps that behavior for values whose highest byte fits
/// the macro's shifts.
pub fn put_utf8(value: u32, mut put: impl FnMut(u8)) {
    if value < 0x80 {
        put(value as u8);
        return;
    }

    let bytes = (av_log2(value) + 4) / 5;
    let mut shift = (bytes - 1) * 6;
    put(((256 - (256 >> bytes)) | (value >> shift)) as u8);
    while shift >= 6 {
        shift -= 6;
        put((0x80 | ((value >> shift) & 0x3F)) as u8);
    }
}

/// `PUT_UTF16()`: emit the UTF-16 encoding of `value` through `put`.
pub fn put_utf16(value: u32, mut put: impl FnMut(u16)) {
    if value < 0x10000 {
        put(value as u16);
    } else {
        let value = value - 0x10000;
        put((0xD800 | (value >> 10)) as u16);
        put((0xDC00 | (value & 0x3FF)) as u16);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shifts_and_divisions_round_like_the_macros() {
        assert_eq!(rshift(7, 1), 4);
        assert_eq!(rshift(3, 1), 2);
        assert_eq!(rshift(-3, 1), -2);
        assert_eq!(rshift(-4, 1), -2);
        // The header's expression subtracts one for negative values even at
        // `b == 0`.
        assert_eq!(rshift(-7, 0), -8);

        assert_eq!(rounded_div(7, 2), 4);
        assert_eq!(rounded_div(-7, 2), -4);
        assert_eq!(av_ceil_rshift(7, 1), 4);
        assert_eq!(av_ceil_rshift(-7, 1), -3);
        assert_eq!(ffudiv(-5, 3), -2);
        assert_eq!(ffumod(-5, 3), 1);
        assert_eq!(ffudiv(5, 3), 1);
        assert_eq!(ffumod(5, 3), 2);
    }

    #[test]
    fn absolute_values_and_signs_match_the_macros() {
        assert_eq!(ffabs(-7), 7);
        assert_eq!(ffabs(0), 0);
        assert_eq!(ffsign(1), 1);
        assert_eq!(ffsign(0), -1);
        assert_eq!(ffnabs(7), -7);
        assert_eq!(ffnabs(0), 0);
        assert_eq!(ffnabs(i32::MIN), i32::MIN);
        assert_eq!(ffabsu(-7), 7);
        assert_eq!(ffabsu(i32::MIN), 1 << 31);
        assert_eq!(ffabs64u(-7), 7);
        assert_eq!(ffabs64u(i64::MIN), 1 << 63);
    }

    #[test]
    fn clipping_matches_the_c_boundaries() {
        assert_eq!(av_clip(-20, -10, 10), -10);
        assert_eq!(av_clip(20, -10, 10), 10);
        assert_eq!(av_clip(5, -10, 10), 5);
        assert_eq!(av_clip64(i64::MIN, -10, 10), -10);

        assert_eq!(av_clip_uint8(-1), 0);
        assert_eq!(av_clip_uint8(255), 255);
        assert_eq!(av_clip_uint8(256), 255);
        assert_eq!(av_clip_int8(200), 127);
        assert_eq!(av_clip_int8(-200), -128);
        assert_eq!(av_clip_uint16(-1), 0);
        assert_eq!(av_clip_uint16(65536), 65535);
        assert_eq!(av_clip_int16(40000), 32767);
        assert_eq!(av_clip_int16(-40000), -32768);

        assert_eq!(av_clipl_int32(1 << 40), i32::MAX);
        assert_eq!(av_clipl_int32(-(1i64 << 40)), i32::MIN);
        assert_eq!(av_clipl_int32(-1), -1);
        assert_eq!(av_clip_intp2(-9, 3), -8);
        assert_eq!(av_clip_intp2(8, 3), 7);
        assert_eq!(av_clip_uintp2(-1, 3), 0);
        assert_eq!(av_clip_uintp2(8, 3), 7);
        assert_eq!(av_zero_extend(0xffff, 8), 0xff);

        assert_eq!(av_clipf(f32::NAN, -1.0, 1.0), -1.0);
        assert_eq!(av_clipf(f32::INFINITY, -1.0, 1.0), 1.0);
        assert_eq!(av_clipd(f64::NEG_INFINITY, -1.0, 1.0), -1.0);
    }

    #[test]
    fn saturation_stops_at_the_type_limits() {
        assert_eq!(av_sat_add32(i32::MAX, 1), i32::MAX);
        assert_eq!(av_sat_add32(i32::MIN, -1), i32::MIN);
        assert_eq!(av_sat_dadd32(0, i32::MAX), i32::MAX);
        assert_eq!(av_sat_sub32(i32::MIN, 1), i32::MIN);
        assert_eq!(av_sat_sub32(i32::MAX, -1), i32::MAX);
        assert_eq!(av_sat_dsub32(0, i32::MIN), i32::MAX);

        assert_eq!(av_sat_add64(i64::MAX, 1), i64::MAX);
        assert_eq!(av_sat_add64(i64::MIN, -1), i64::MIN);
        assert_eq!(av_sat_sub64(i64::MAX, -1), i64::MAX);
        assert_eq!(av_sat_sub64(i64::MIN, 1), i64::MIN);
        assert_eq!(av_sat_add64(-1, 1), 0);
    }

    #[test]
    fn logarithms_and_bit_counts_match() {
        assert_eq!(av_ceil_log2(0), 31);
        assert_eq!(av_ceil_log2(1), 0);
        assert_eq!(av_ceil_log2(2), 1);
        assert_eq!(av_ceil_log2(3), 2);
        assert_eq!(av_ceil_log2(1024), 10);
        assert_eq!(av_ceil_log2(1025), 11);

        assert_eq!(av_popcount(0), 0);
        assert_eq!(av_popcount(0xffff_ffff), 32);
        assert_eq!(av_popcount64(0x8000_0000_0000_0001), 2);
        assert_eq!(av_parity(3), 0);
        assert_eq!(av_parity(7), 1);
    }

    #[test]
    fn utf8_decoding_matches_the_macro() {
        fn decode(bytes: &[u8]) -> (Option<u32>, usize) {
            let mut input = bytes;
            let value = get_utf8(&mut input);
            (value, bytes.len() - input.len())
        }

        assert_eq!(decode(&[0x41]), (Some(0x41), 1));
        assert_eq!(decode(&[0xC3, 0xA9]), (Some(0xE9), 2));
        assert_eq!(decode(&[0xE2, 0x82, 0xAC]), (Some(0x20AC), 3));
        assert_eq!(decode(&[0xF0, 0x9F, 0x98, 0x80]), (Some(0x1F600), 4));
        assert_eq!(decode(&[0x80]), (None, 1));
        assert_eq!(decode(&[0xFE]), (None, 1));
        assert_eq!(decode(&[0xC3, 0x28]), (None, 2));
        assert_eq!(decode(&[0xE2, 0x82]), (None, 2));
        assert_eq!(decode(&[0xC0, 0x80]), (Some(0), 2));
    }

    #[test]
    fn utf16_decoding_matches_the_macro() {
        assert_eq!(get_utf16(&mut &[0x0041u16][..]), Some(0x41));
        assert_eq!(get_utf16(&mut &[0xD83D, 0xDE00][..]), Some(0x1F600));
        assert_eq!(get_utf16(&mut &[0xD800][..]), None);
        assert_eq!(get_utf16(&mut &[0xDC00][..]), None);
        assert_eq!(get_utf16(&mut &[0xD800, 0x0041][..]), None);
    }

    #[test]
    fn utf8_and_utf16_encoders_emit_the_expected_bytes() {
        fn encode8(value: u32) -> Vec<u8> {
            let mut out = Vec::new();
            put_utf8(value, |byte| out.push(byte));
            out
        }
        fn encode16(value: u32) -> Vec<u16> {
            let mut out = Vec::new();
            put_utf16(value, |word| out.push(word));
            out
        }

        assert_eq!(encode8(0x41), [0x41]);
        assert_eq!(encode8(0x7F), [0x7F]);
        assert_eq!(encode8(0x80), [0xC2, 0x80]);
        assert_eq!(encode8(0xE9), [0xC3, 0xA9]);
        assert_eq!(encode8(0x20AC), [0xE2, 0x82, 0xAC]);
        assert_eq!(encode8(0x1F600), [0xF0, 0x9F, 0x98, 0x80]);
        assert_eq!(encode8(0x10FFFF), [0xF4, 0x8F, 0xBF, 0xBF]);

        assert_eq!(encode16(0x41), [0x41]);
        assert_eq!(encode16(0xFFFF), [0xFFFF]);
        assert_eq!(encode16(0x1F600), [0xD83D, 0xDE00]);
    }
}
