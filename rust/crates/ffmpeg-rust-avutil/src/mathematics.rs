//! Integer math, rescaling, timestamp comparison and the Bessel helper.
//!
//! Rust counterpart of `libavutil/mathematics.c` and `libavutil/mathematics.h`.
//!
//! The original files are licensed under the GNU Lesser General Public License;
//! see `libavutil/mathematics.c` in the original tree for the full notice.
//! `av_bessel_i0()` carries the Boost Software License notice reproduced in
//! that file.
//!
//! The original's `av_assert0()` is a hard abort and is kept as a panic.
//! `av_assert1()` and `av_assert2()` are compiled out by the recorded
//! `ASSERT_LEVEL` (0), so they are not reproduced. Where the C code relies on
//! signed overflow, which is undefined in C, the port uses wrapping arithmetic
//! so release and debug builds behave the same way as the optimized original.

use crate::common::{av_clip64, av_sat_add64, ffabs64u};
use crate::intmath::ff_ctzll;
use crate::rational::{Rational, make_q, mul_q};

/// `AV_NOPTS_VALUE` from `libavutil/avutil.h`: the "no timestamp" marker.
pub const AV_NOPTS_VALUE: i64 = i64::MIN;

// `enum AVRounding` from `libavutil/mathematics.h`.
pub const AV_ROUND_ZERO: i32 = 0;
pub const AV_ROUND_INF: i32 = 1;
pub const AV_ROUND_DOWN: i32 = 2;
pub const AV_ROUND_UP: i32 = 3;
pub const AV_ROUND_NEAR_INF: i32 = 5;
/// `AV_ROUND_PASS_MINMAX`: pass `INT64_MIN`/`INT64_MAX` through unchanged.
pub const AV_ROUND_PASS_MINMAX: i32 = 8192;

// The `M_*` constants `libavutil/mathematics.h` defines when the C library has
// not provided them. The Rust counterparts are the standard library constants
// with the same values.
pub const M_E: f64 = core::f64::consts::E;
pub const M_LN2: f64 = core::f64::consts::LN_2;
pub const M_LN10: f64 = core::f64::consts::LN_10;
pub const M_LOG2_10: f64 = core::f64::consts::LOG2_10;
pub const M_PHI: f64 = core::f64::consts::GOLDEN_RATIO;
pub const M_PI: f64 = core::f64::consts::PI;
pub const M_PI_2: f64 = core::f64::consts::FRAC_PI_2;
pub const M_PI_4: f64 = core::f64::consts::FRAC_PI_4;
pub const M_1_PI: f64 = core::f64::consts::FRAC_1_PI;
pub const M_2_PI: f64 = core::f64::consts::FRAC_2_PI;
pub const M_2_SQRTPI: f64 = core::f64::consts::FRAC_2_SQRT_PI;
pub const M_SQRT1_2: f64 = core::f64::consts::FRAC_1_SQRT_2;
pub const M_SQRT2: f64 = core::f64::consts::SQRT_2;

// The `float` variants; the original spells them with a trailing `f`.
pub const M_EF: f32 = core::f32::consts::E;
pub const M_LN2F: f32 = core::f32::consts::LN_2;
pub const M_LN10F: f32 = core::f32::consts::LN_10;
pub const M_LOG2_10F: f32 = core::f32::consts::LOG2_10;
pub const M_PHIF: f32 = core::f32::consts::GOLDEN_RATIO;
pub const M_PIF: f32 = core::f32::consts::PI;
pub const M_PI_2F: f32 = core::f32::consts::FRAC_PI_2;
pub const M_PI_4F: f32 = core::f32::consts::FRAC_PI_4;
pub const M_1_PIF: f32 = core::f32::consts::FRAC_1_PI;
pub const M_2_PIF: f32 = core::f32::consts::FRAC_2_PI;
pub const M_2_SQRTPIF: f32 = core::f32::consts::FRAC_2_SQRT_PI;
pub const M_SQRT1_2F: f32 = core::f32::consts::FRAC_1_SQRT_2;
pub const M_SQRT2F: f32 = core::f32::consts::SQRT_2;

/// `av_gcd()`: Stein's binary GCD.
///
/// The result is the same as for `av_gcd()` in `libavutil/mathematics.c`,
/// including the sign rules: the magnitudes are combined, so the result is
/// non-negative unless it is `2^63`, which maps to `INT64_MIN`.
#[must_use]
pub fn gcd(a: i64, b: i64) -> i64 {
    if a == 0 {
        return b;
    }
    if b == 0 {
        return a;
    }

    let za = ff_ctzll(a) as u32;
    let zb = ff_ctzll(b) as u32;
    let k = za.min(zb);
    let mut u = (a >> za).unsigned_abs();
    let mut v = (b >> zb).unsigned_abs();

    while u != v {
        if u > v {
            core::mem::swap(&mut u, &mut v);
        }
        v -= u;
        // `v` is positive here, so the count is defined.
        v >>= v.trailing_zeros();
    }

    (u << k) as i64
}

/// `av_rescale_rnd()`: `a * b / c` with the requested rounding.
///
/// Invalid arguments (`c <= 0`, `b < 0`, an unknown rounding mode or
/// `AV_ROUND_INF` as the base mode) return `INT64_MIN`, as in the original.
/// The 128-bit product path is reproduced bit for bit with 64-bit arithmetic.
#[must_use]
pub fn rescale_rnd(a: i64, b: i64, c: i64, mut rnd: i32) -> i64 {
    let base = rnd & !AV_ROUND_PASS_MINMAX;
    if c <= 0 || b < 0 || !(0..=5).contains(&base) || base == 4 {
        return i64::MIN;
    }

    if rnd & AV_ROUND_PASS_MINMAX != 0 {
        if a == i64::MIN || a == i64::MAX {
            return a;
        }
        rnd -= AV_ROUND_PASS_MINMAX;
    }

    if a < 0 {
        // `-FFMAX(a, -INT64_MAX)` keeps `INT64_MIN` representable.
        let magnitude = if a == i64::MIN { i64::MAX } else { -a };
        let result = rescale_rnd(magnitude, b, c, rnd ^ ((rnd >> 1) & 1));
        return (result as u64).wrapping_neg() as i64;
    }

    let mut r = 0;
    if rnd == AV_ROUND_NEAR_INF {
        r = c / 2;
    } else if rnd & 1 != 0 {
        r = c - 1;
    }

    if b <= i64::from(i32::MAX) && c <= i64::from(i32::MAX) {
        if a <= i64::from(i32::MAX) {
            return (a * b + r) / c;
        }
        let ad = a / c;
        let a2 = (a % c * b + r) / c;
        if ad >= i64::from(i32::MAX) && b != 0 && ad > (i64::MAX - a2) / b {
            return i64::MIN;
        }
        return ad * b + a2;
    }

    // The original splits the product into 32-bit halves and divides the
    // resulting 128-bit value by `c` one bit at a time.
    let mut a0 = (a as u64) & 0xFFFF_FFFF;
    let mut a1 = (a as u64) >> 32;
    let b0 = (b as u64) & 0xFFFF_FFFF;
    let b1 = (b as u64) >> 32;
    let mut t1 = a0.wrapping_mul(b1).wrapping_add(a1.wrapping_mul(b0));
    let t1a = t1 << 32;

    a0 = a0.wrapping_mul(b0).wrapping_add(t1a);
    a1 = a1
        .wrapping_mul(b1)
        .wrapping_add(t1 >> 32)
        .wrapping_add(u64::from(a0 < t1a));
    a0 = a0.wrapping_add(r as u64);
    a1 = a1.wrapping_add(u64::from(a0 < r as u64));

    for i in (0..=63).rev() {
        a1 = a1.wrapping_add(a1).wrapping_add((a0 >> i) & 1);
        t1 = t1.wrapping_add(t1);
        if c as u64 <= a1 {
            a1 -= c as u64;
            t1 = t1.wrapping_add(1);
        }
    }

    if t1 > i64::MAX as u64 {
        i64::MIN
    } else {
        t1 as i64
    }
}

/// `av_rescale()`: `a * b / c`, rounding to nearest.
#[must_use]
pub fn rescale(a: i64, b: i64, c: i64) -> i64 {
    rescale_rnd(a, b, c, AV_ROUND_NEAR_INF)
}

/// `av_rescale_q_rnd()`: rescale between two rational time bases.
#[must_use]
pub fn rescale_q_rnd(a: i64, bq: Rational, cq: Rational, rnd: i32) -> i64 {
    let b = i64::from(bq.num) * i64::from(cq.den);
    let c = i64::from(cq.num) * i64::from(bq.den);
    rescale_rnd(a, b, c, rnd)
}

/// `av_rescale_q()`: rescale between two rational time bases, to nearest.
#[must_use]
pub fn rescale_q(a: i64, bq: Rational, cq: Rational) -> i64 {
    rescale_q_rnd(a, bq, cq, AV_ROUND_NEAR_INF)
}

/// `av_compare_ts()`: compare two timestamps in their own time bases.
#[must_use]
pub fn compare_ts(ts_a: i64, tb_a: Rational, ts_b: i64, tb_b: Rational) -> i32 {
    let a = i64::from(tb_a.num) * i64::from(tb_b.den);
    let b = i64::from(tb_b.num) * i64::from(tb_a.den);

    if ffabs64u(ts_a) | (a as u64) | ffabs64u(ts_b) | (b as u64) <= i32::MAX as u64 {
        return i32::from(ts_a * a > ts_b * b) - i32::from(ts_a * a < ts_b * b);
    }
    if rescale_rnd(ts_a, a, b, AV_ROUND_DOWN) < ts_b {
        return -1;
    }
    if rescale_rnd(ts_b, b, a, AV_ROUND_DOWN) < ts_a {
        return 1;
    }
    0
}

/// `av_compare_mod()`: compare the low `log2(mod)` bits of two values.
#[must_use]
pub fn compare_mod(a: u64, b: u64, mod_: u64) -> i64 {
    let mut c = a.wrapping_sub(b) & mod_.wrapping_sub(1);
    if c > (mod_ >> 1) {
        c = c.wrapping_sub(mod_);
    }
    c as i64
}

/// `av_rescale_delta()`: rescale a timestamp while preserving known durations.
///
/// `last` is the per-stream state variable; initialize it to
/// [`AV_NOPTS_VALUE`] for the first call.
#[must_use]
pub fn rescale_delta(
    in_tb: Rational,
    in_ts: i64,
    fs_tb: Rational,
    duration: i32,
    last: &mut i64,
    out_tb: Rational,
) -> i64 {
    assert!(in_ts != AV_NOPTS_VALUE, "av_rescale_delta: no timestamp");
    assert!(duration >= 0, "av_rescale_delta: negative duration");

    let simple = *last == AV_NOPTS_VALUE
        || duration == 0
        || i64::from(in_tb.num) * i64::from(out_tb.den)
            <= i64::from(out_tb.num) * i64::from(in_tb.den);

    if !simple {
        let a = rescale_q_rnd(
            in_ts.wrapping_mul(2).wrapping_sub(1),
            in_tb,
            fs_tb,
            AV_ROUND_DOWN,
        ) >> 1;
        let b = rescale_q_rnd(
            in_ts.wrapping_mul(2).wrapping_add(1),
            in_tb,
            fs_tb,
            AV_ROUND_UP,
        )
        .wrapping_add(1)
            >> 1;

        if *last >= a.wrapping_mul(2).wrapping_sub(b) && *last <= b.wrapping_mul(2).wrapping_sub(a)
        {
            let this = av_clip64(*last, a, b);
            *last = this.wrapping_add(i64::from(duration));
            return rescale_q(this, fs_tb, out_tb);
        }
    }

    *last = rescale_q(in_ts, in_tb, fs_tb).wrapping_add(i64::from(duration));
    rescale_q(in_ts, in_tb, out_tb)
}

/// `av_add_stable()`: add `inc` to a timestamp without accumulating rounding
/// error.
#[must_use]
pub fn add_stable(ts_tb: Rational, ts: i64, inc_tb: Rational, inc: i64) -> i64 {
    let inc_tb = if inc != 1 {
        // The original builds the rational as `{ inc, 1 }`, which truncates to
        // the `int` numerator.
        mul_q(inc_tb, make_q(inc as i32, 1))
    } else {
        inc_tb
    };

    let m = i64::from(inc_tb.num) * i64::from(ts_tb.den);
    let d = i64::from(inc_tb.den) * i64::from(ts_tb.num);

    // `d` can only be zero for an invalid time base, where the C code divides
    // by zero; the guard keeps that undefined case from panicking.
    if d != 0 && m % d == 0 && ts <= i64::MAX.wrapping_sub(m / d) {
        return ts.wrapping_add(m / d);
    }
    if m < d {
        return ts;
    }

    let old = rescale_q(ts, ts_tb, inc_tb);
    let old_ts = rescale_q(old, inc_tb, ts_tb);
    if old == i64::MAX || old == AV_NOPTS_VALUE || old_ts == AV_NOPTS_VALUE {
        return ts;
    }

    av_sat_add64(
        rescale_q(old.wrapping_add(1), inc_tb, ts_tb),
        ts.wrapping_sub(old_ts),
    )
}

/// `eval_poly()`: Horner evaluation of the polynomial coefficients.
fn eval_poly(coeff: &[f64], x: f64) -> f64 {
    let mut sum = coeff[coeff.len() - 1];
    for &coefficient in coeff[..coeff.len() - 1].iter().rev() {
        sum = sum * x + coefficient;
    }
    sum
}

// The minimax coefficients of `av_bessel_i0()`, transcribed from
// `libavutil/mathematics.c`. Each literal is the shortest form that round-trips
// to the same `f64`.
const P1: [f64; 15] = [
    -2233558263947437.5,
    -550503696730184.25,
    -32940087627407.75,
    -849251012471.1416,
    -11912746104.985237,
    -103130667.08737981,
    -595456.2601984789,
    -2412.51958760419,
    -7.093534744921055,
    -0.01545397779178685,
    -2.5172644670688976e-05,
    -3.051722645045107e-08,
    -2.6843448573468484e-11,
    -1.5982226675653185e-14,
    -5.24878666279457e-18,
];
const Q1: [f64; 6] = [
    -2233558263947437.5,
    7885869256675.101,
    -12207067397.808979,
    10377081.058062166,
    -4852.7560179962775,
    1.0,
];
const P2: [f64; 7] = [
    -0.00022210262233306573,
    0.013067392038106924,
    -0.4470080572117445,
    5.567451837124076,
    -23.51794567923948,
    31.61132281870113,
    -9.609002196865617,
];
const Q2: [f64; 8] = [
    -0.0005519433023100548,
    0.03254769759481962,
    -1.1151759188741313,
    13.982595353892851,
    -60.22800206674334,
    85.53956325801293,
    -31.44669027513549,
    1.0,
];

/// `av_bessel_i0()`: the 0th order modified Bessel function of the first kind.
#[must_use]
pub fn bessel_i0(x: f64) -> f64 {
    if x == 0.0 {
        return 1.0;
    }
    let x = x.abs();
    if x <= 15.0 {
        let y = x * x;
        eval_poly(&P1, y) / eval_poly(&Q1, y)
    } else {
        let y = 1.0 / x - 1.0 / 15.0;
        let r = eval_poly(&P2, y) / eval_poly(&Q2, y);
        let factor = x.exp() / x.sqrt();
        factor * r
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gcd_handles_zero_negatives_and_powers_of_two() {
        assert_eq!(gcd(0, 0), 0);
        assert_eq!(gcd(0, 7), 7);
        assert_eq!(gcd(7, 0), 7);
        assert_eq!(gcd(12, 18), 6);
        assert_eq!(gcd(-12, 18), 6);
        assert_eq!(gcd(12, -18), 6);
        assert_eq!(gcd(-12, -18), 6);
        assert_eq!(gcd(1 << 40, 1 << 20), 1 << 20);
        assert_eq!(gcd(i64::MIN, 1), 1);
        assert_eq!(gcd(i64::MIN, i64::MIN), i64::MIN);
    }

    #[test]
    fn rescalling_rounds_each_mode() {
        assert_eq!(rescale_rnd(3, 1, 2, AV_ROUND_ZERO), 1);
        assert_eq!(rescale_rnd(3, 1, 2, AV_ROUND_INF), 2);
        assert_eq!(rescale_rnd(3, 1, 2, AV_ROUND_DOWN), 1);
        assert_eq!(rescale_rnd(3, 1, 2, AV_ROUND_UP), 2);
        assert_eq!(rescale_rnd(3, 1, 2, AV_ROUND_NEAR_INF), 2);

        // The negative path flips the rounding direction.
        assert_eq!(rescale_rnd(-3, 1, 2, AV_ROUND_DOWN), -2);
        assert_eq!(rescale_rnd(-3, 1, 2, AV_ROUND_UP), -1);
        assert_eq!(rescale_rnd(-3, 1, 2, AV_ROUND_ZERO), -1);

        // PASS_MINMAX returns the sentinels untouched.
        assert_eq!(
            rescale_rnd(
                AV_NOPTS_VALUE,
                1,
                2,
                AV_ROUND_NEAR_INF | AV_ROUND_PASS_MINMAX
            ),
            AV_NOPTS_VALUE
        );
        assert_eq!(
            rescale_rnd(i64::MAX, 1, 2, AV_ROUND_ZERO | AV_ROUND_PASS_MINMAX),
            i64::MAX
        );

        // Invalid arguments.
        assert_eq!(rescale_rnd(1, 1, 0, AV_ROUND_NEAR_INF), i64::MIN);
        assert_eq!(rescale_rnd(1, 1, 1, 4), i64::MIN);
        assert_eq!(rescale_rnd(1, 1, 1, 6), i64::MIN);
        assert_eq!(rescale_rnd(1, -1, 1, AV_ROUND_ZERO), i64::MIN);
    }

    #[test]
    fn rescaling_uses_the_same_paths_for_large_values() {
        // `a > INT_MAX` with small `b` and `c`.
        assert_eq!(rescale(5_000_000_000, 3, 7), 2_142_857_143);

        // The 128-bit path (`b` and `c` above `INT_MAX`), cross-checked with
        // 128-bit arithmetic here.
        let a = 123_456_789_012_345i64;
        let b = 4_000_000_007i64;
        let c = 4_000_000_000i64;
        let expected = ((a as i128 * b as i128) + c as i128 / 2) / c as i128;
        assert_eq!(rescale(a, b, c), expected as i64);

        // A result that does not fit in 64 bits is reported as INT64_MIN.
        assert_eq!(rescale(i64::MAX, i64::MAX, 1), i64::MIN);
    }

    #[test]
    fn compare_ts_and_compare_mod_follow_the_original() {
        assert_eq!(compare_ts(1, make_q(1, 1000), 1, make_q(1, 1000)), 0);
        assert_eq!(compare_ts(1, make_q(1, 1000), 2, make_q(1, 1000)), -1);
        assert_eq!(compare_ts(2, make_q(1, 1000), 1, make_q(1, 1000)), 1);
        assert_eq!(
            compare_ts(30000, make_q(1, 30000), 1000, make_q(1, 1000)),
            0
        );

        // The examples from `libavutil/mathematics.h`.
        assert!(compare_mod(0x11, 0x02, 0x10) < 0);
        assert!(compare_mod(0x11, 0x02, 0x20) > 0);
        assert_eq!(compare_mod(7, 7, 0x10), 0);
    }

    #[test]
    fn rescale_delta_models_a_monotonic_audio_clock() {
        let in_tb = make_q(1, 48000);
        let fs_tb = make_q(1, 48000);
        let out_tb = make_q(1, 1000);
        let mut last = AV_NOPTS_VALUE;

        assert_eq!(rescale_delta(in_tb, 0, fs_tb, 480, &mut last, out_tb), 0);
        assert_eq!(last, 480);
        assert_eq!(rescale_delta(in_tb, 480, fs_tb, 480, &mut last, out_tb), 10);
        assert_eq!(last, 960);
    }

    #[test]
    fn add_stable_avoids_accumulated_rounding() {
        let tb = make_q(1, 1000);
        assert_eq!(add_stable(tb, 0, make_q(1, 3), 1), 333);
        assert_eq!(add_stable(tb, 333, make_q(1, 3), 1), 667);
        assert_eq!(add_stable(tb, 667, make_q(1, 3), 1), 1000);
        assert_eq!(add_stable(tb, 0, make_q(1, 1000), 7), 7);
    }

    #[test]
    fn bessel_i0_starts_at_one_and_grows() {
        assert_eq!(bessel_i0(0.0), 1.0);
        assert!((bessel_i0(1.0) - 1.266_065_877_752_008_4).abs() < 1e-9);
        assert!(bessel_i0(20.0) > 1.0e7);
        assert_eq!(bessel_i0(-0.0), 1.0);
    }

    #[test]
    fn constants_match_the_header_values() {
        assert_eq!(M_PI, core::f64::consts::PI);
        assert!((M_SQRT2 - core::f64::consts::SQRT_2).abs() == 0.0);
        assert!((M_PIF - core::f32::consts::PI).abs() == 0.0);
    }
}
