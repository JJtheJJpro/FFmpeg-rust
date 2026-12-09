//! Bit reinterpretation between integers and floating point.
//!
//! Rust counterpart of `libavutil/intfloat.h`.
//!
//! The original file is licensed under the GNU Lesser General Public License;
//! see `libavutil/intfloat.h` in the original tree for the full notice.
//!
//! The C header type-puns through unions. [`f32::from_bits`], [`f32::to_bits`],
//! [`f64::from_bits`] and [`f64::to_bits`] do the same operation, so NaN
//! payloads and negative zero keep their exact bits.

/// `av_int2float()`: reinterpret a 32-bit integer as a float.
#[must_use]
pub const fn av_int2float(i: u32) -> f32 {
    f32::from_bits(i)
}

/// `av_float2int()`: reinterpret a float as a 32-bit integer.
#[must_use]
pub const fn av_float2int(f: f32) -> u32 {
    f.to_bits()
}

/// `av_int2double()`: reinterpret a 64-bit integer as a double.
#[must_use]
pub const fn av_int2double(i: u64) -> f64 {
    f64::from_bits(i)
}

/// `av_double2int()`: reinterpret a double as a 64-bit integer.
#[must_use]
pub const fn av_double2int(f: f64) -> u64 {
    f.to_bits()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_patterns_convert_both_ways() {
        assert_eq!(av_int2float(0x3f80_0000), 1.0);
        assert_eq!(av_int2float(0xbf80_0000), -1.0);
        assert_eq!(av_float2int(-0.0), 0x8000_0000);
        assert_eq!(av_int2float(0x7f80_0000), f32::INFINITY);
        assert_eq!(av_float2int(f32::NEG_INFINITY), 0xff80_0000);
        assert_eq!(av_int2double(0x3ff0_0000_0000_0000), 1.0);
        assert_eq!(av_double2int(-0.0), 0x8000_0000_0000_0000);
        assert_eq!(av_double2int(f64::INFINITY), 0x7ff0_0000_0000_0000);
    }

    #[test]
    fn sampled_patterns_round_trip() {
        let mut bits = 0x1234_5678u32;
        for _ in 0..4096 {
            assert_eq!(av_float2int(av_int2float(bits)), bits);
            bits = bits.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        }

        let mut bits = 0x0123_4567_89ab_cdefu64;
        for _ in 0..4096 {
            assert_eq!(av_double2int(av_int2double(bits)), bits);
            bits = bits
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
        }
    }
}
