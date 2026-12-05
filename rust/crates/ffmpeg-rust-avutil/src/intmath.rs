//! Bit operations and integer logarithms.
//!
//! Rust counterpart of `libavutil/intmath.h` and the two wrappers in
//! `libavutil/intmath.c`.
//!
//! The original files are licensed under the GNU Lesser General Public License;
//! see `libavutil/intmath.h` in the original tree for the full notice.
//!
//! The recorded x86-64 build defines `HAVE_FAST_CLZ` and has the GCC builtins,
//! so `ff_log2()` is `31 - __builtin_clz(v | 1)`, the `ff_ctz*()` and `ff_clz()`
//! macros are the builtins, and `av_parity()` is `__builtin_parity`. The Rust
//! integer methods return the same values.
//!
//! `ff_ctz(0)`, `ff_ctzll(0)` and `ff_clz(0)` are undefined in the original:
//! the compiler builtins have no defined result for zero. The port returns the
//! type width (32, 64 and 32 respectively), which is also what the generic
//! `ff_clz_c()` fallback returns. No caller here passes zero.

/// `ff_log2_tab` from `libavutil/log2_tab.c`, which `intmath.h` declares.
///
/// Each entry is `floor(log2(i))`, so the table is generated instead of
/// repeating 256 literals. It is not used by the recorded `HAVE_FAST_CLZ`
/// build, but it is part of the header's interface.
pub const FF_LOG2_TAB: [u8; 256] = build_log2_table();

const fn build_log2_table() -> [u8; 256] {
    let mut table = [0u8; 256];
    let mut value = 2;
    while value < 256 {
        table[value] = table[value >> 1] + 1;
        value += 1;
    }
    table
}

/// `ff_log2()`: `floor(log2(value))`; zero maps to zero.
#[must_use]
pub const fn ff_log2(value: u32) -> i32 {
    (31 - (value | 1).leading_zeros()) as i32
}

/// `ff_log2_16bit()`: the 16-bit form of [`ff_log2`].
#[must_use]
pub const fn ff_log2_16bit(value: u32) -> i32 {
    ff_log2(value)
}

/// `av_log2()` from `libavutil/intmath.c`: the public name for [`ff_log2`].
#[must_use]
pub const fn av_log2(value: u32) -> i32 {
    ff_log2(value)
}

/// `av_log2_16bit()` from `libavutil/intmath.c`.
#[must_use]
pub const fn av_log2_16bit(value: u32) -> i32 {
    ff_log2_16bit(value)
}

/// `ff_ctz()`: trailing zero bit count. Zero is undefined in the original.
#[must_use]
pub const fn ff_ctz(value: i32) -> i32 {
    (value as u32).trailing_zeros() as i32
}

/// `ff_ctzll()`: trailing zero bit count of a 64-bit value. Zero is undefined
/// in the original.
#[must_use]
pub const fn ff_ctzll(value: i64) -> i32 {
    (value as u64).trailing_zeros() as i32
}

/// `ff_clz()`: leading zero bit count. Zero is undefined in the original.
#[must_use]
pub const fn ff_clz(value: u32) -> u32 {
    value.leading_zeros()
}

/// `av_parity()`: the parity of the set bits.
#[must_use]
pub const fn av_parity(value: u32) -> i32 {
    (value.count_ones() & 1) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logarithms_match_their_definition() {
        assert_eq!(FF_LOG2_TAB[0], 0);
        for value in 1..256u32 {
            assert_eq!(
                u32::from(FF_LOG2_TAB[value as usize]),
                value.ilog2(),
                "table entry {value}"
            );
            assert_eq!(ff_log2(value), value.ilog2() as i32);
        }

        assert_eq!(ff_log2(0), 0);
        assert_eq!(ff_log2(u32::MAX), 31);
        assert_eq!(ff_log2_16bit(0xffff), 15);
        assert_eq!(av_log2(1 << 31), 31);
        assert_eq!(av_log2_16bit(0x8000), 15);
    }

    #[test]
    fn bit_counts_match_the_builtins() {
        assert_eq!(ff_ctz(1), 0);
        assert_eq!(ff_ctz(0x8000_0000u32 as i32), 31);
        assert_eq!(ff_ctzll(1 << 40), 40);
        assert_eq!(ff_ctzll(i64::MIN), 63);
        assert_eq!(ff_clz(1), 31);
        assert_eq!(ff_clz(0), 32);
        assert_eq!(ff_clz(0x8000_0000), 0);

        for value in [0, 1, 2, 3, 7, 0xffff_ffff] {
            assert_eq!(av_parity(value), (value.count_ones() & 1) as i32);
        }
    }
}
