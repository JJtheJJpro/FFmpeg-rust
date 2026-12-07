//! Rational numbers and time bases.
//!
//! Rust counterpart of `libavutil/rational.c` and `libavutil/rational.h`.
//!
//! The original files are licensed under the GNU Lesser General Public License;
//! see `libavutil/rational.c` in the original tree for the full notice.
//!
//! `av_assert1()` and `av_assert2()` are compiled out by the recorded
//! `ASSERT_LEVEL` (0), so the bounds assertions in `av_reduce()` are not
//! reproduced. Computations where the C code can overflow, which is undefined
//! in C, use wrapping arithmetic so debug and release builds agree with the
//! optimized original.

use crate::intmath::av_log2;
use crate::mathematics::{AV_ROUND_DOWN, AV_ROUND_UP, gcd, rescale, rescale_rnd};

/// `AVRational`: an exact rational number.
///
/// The layout is the C one; `av_q2d()`, `av_make_q()` and the `_q` arithmetic
/// keep the same fields.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rational {
    pub num: i32,
    pub den: i32,
}

/// `av_make_q()`: build an unreduced rational.
#[must_use]
pub const fn make_q(num: i32, den: i32) -> Rational {
    Rational { num, den }
}

/// `av_cmp_q()`: compare two rationals.
///
/// Returns 0, 1 or -1, and `i32::MIN` when either value is `0/0`.
#[must_use]
pub fn cmp_q(a: Rational, b: Rational) -> i32 {
    let tmp = i64::from(a.num) * i64::from(b.den) - i64::from(b.num) * i64::from(a.den);

    if tmp != 0 {
        (((tmp ^ i64::from(a.den) ^ i64::from(b.den)) >> 63) | 1) as i32
    } else if b.den != 0 && a.den != 0 {
        0
    } else if a.num != 0 && b.num != 0 {
        (a.num >> 31) - (b.num >> 31)
    } else {
        i32::MIN
    }
}

/// `av_q2d()`: convert to `double`.
#[must_use]
pub fn q2d(a: Rational) -> f64 {
    f64::from(a.num) / f64::from(a.den)
}

/// `av_inv_q()`: invert a rational.
#[must_use]
pub const fn inv_q(q: Rational) -> Rational {
    Rational {
        num: q.den,
        den: q.num,
    }
}

fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let remainder = a % b;
        a = b;
        b = remainder;
    }
    a
}

/// `av_reduce()`: reduce `num/den` with numerator and denominator at most
/// `max`.
///
/// Searches the continued fraction for the best approximation within the
/// bounds, which is what makes it useful for frame-rate conversions. Returns
/// true when the result is exact.
pub fn reduce(dst_num: &mut i32, dst_den: &mut i32, mut num: i64, mut den: i64, max: i64) -> bool {
    let mut a0 = Rational { num: 0, den: 1 };
    let mut a1 = Rational { num: 1, den: 0 };
    let sign = (num < 0) ^ (den < 0);
    let mut abs_num = num.unsigned_abs();
    let mut abs_den = den.unsigned_abs();
    let divisor = gcd_u64(abs_num, abs_den);

    abs_num = abs_num.checked_div(divisor).unwrap_or(abs_num);
    abs_den = abs_den.checked_div(divisor).unwrap_or(abs_den);
    num = i64::try_from(abs_num).unwrap_or(i64::MAX);
    den = i64::try_from(abs_den).unwrap_or(i64::MAX);
    if num <= max && den <= max {
        a1 = Rational {
            num: num as i32,
            den: den as i32,
        };
        den = 0;
    }

    while den != 0 {
        let mut x = (num / den) as u64;
        let next_den = num - den * x as i64;
        let a2n = (x as i64)
            .wrapping_mul(i64::from(a1.num))
            .wrapping_add(i64::from(a0.num));
        let a2d = (x as i64)
            .wrapping_mul(i64::from(a1.den))
            .wrapping_add(i64::from(a0.den));

        if a2n > max || a2d > max {
            if a1.num != 0 {
                x = ((max - i64::from(a0.num)) / i64::from(a1.num)) as u64;
            }
            if a1.den != 0 {
                x = x.min(((max - i64::from(a0.den)) / i64::from(a1.den)) as u64);
            }

            let lhs = (den as u64).wrapping_mul(
                2u64.wrapping_mul(x)
                    .wrapping_mul(a1.den as u64)
                    .wrapping_add(a0.den as u64),
            );
            let rhs = (num as u64).wrapping_mul(a1.den as u64);
            if lhs > rhs {
                a1 = Rational {
                    num: x.wrapping_mul(a1.num as u64).wrapping_add(a0.num as u64) as i32,
                    den: x.wrapping_mul(a1.den as u64).wrapping_add(a0.den as u64) as i32,
                };
            }
            break;
        }

        a0 = a1;
        a1 = Rational {
            num: a2n as i32,
            den: a2d as i32,
        };
        num = den;
        den = next_den;
    }

    *dst_num = if sign { a1.num.wrapping_neg() } else { a1.num };
    *dst_den = a1.den;

    den == 0
}

/// `av_mul_q()`: multiply two rationals, reduced to `INT_MAX`.
#[must_use]
pub fn mul_q(b: Rational, c: Rational) -> Rational {
    let mut result = b;
    reduce(
        &mut result.num,
        &mut result.den,
        i64::from(b.num) * i64::from(c.num),
        i64::from(b.den) * i64::from(c.den),
        i64::from(i32::MAX),
    );
    result
}

/// `av_div_q()`: divide one rational by another.
#[must_use]
pub fn div_q(b: Rational, c: Rational) -> Rational {
    mul_q(
        b,
        Rational {
            num: c.den,
            den: c.num,
        },
    )
}

/// `av_add_q()`: add two rationals.
#[must_use]
pub fn add_q(b: Rational, c: Rational) -> Rational {
    let mut result = b;
    reduce(
        &mut result.num,
        &mut result.den,
        i64::from(b.num) * i64::from(c.den) + i64::from(c.num) * i64::from(b.den),
        i64::from(b.den) * i64::from(c.den),
        i64::from(i32::MAX),
    );
    result
}

/// `av_sub_q()`: subtract one rational from another.
#[must_use]
pub fn sub_q(b: Rational, c: Rational) -> Rational {
    let mut result = b;
    reduce(
        &mut result.num,
        &mut result.den,
        i64::from(b.num) * i64::from(c.den) - i64::from(c.num) * i64::from(b.den),
        i64::from(b.den) * i64::from(c.den),
        i64::from(i32::MAX),
    );
    result
}

/// `frexp()`'s exponent minus one, clamped at zero, which is how `av_d2q()`
/// sizes its denominator.
///
/// Only values with magnitude at least one produce a non-zero result; smaller
/// values (including subnormals and zero) clamp to zero, so the bit pattern of
/// the exponent field is enough here.
fn frexp_exponent_minus_one(value: f64) -> i32 {
    let exponent_field = ((value.to_bits() >> 52) & 0x7ff) as i32;
    (exponent_field - 1023).max(0)
}

/// `av_d2q()`: convert a `double` to a rational bounded by `max`.
///
/// NaN becomes `0/0`; infinities become `1/0` or `-1/0`.
#[must_use]
pub fn d2q(d: f64, max: i32) -> Rational {
    if d.is_nan() {
        return make_q(0, 0);
    }
    if d.abs() > f64::from(i32::MAX) + 3.0 {
        return make_q(if d < 0.0 { -1 } else { 1 }, 0);
    }

    let exponent = frexp_exponent_minus_one(d);
    let den = 1i64 << (62 - exponent);
    let mut a = make_q(0, 1);
    reduce(
        &mut a.num,
        &mut a.den,
        (d * den as f64 + 0.5).floor() as i64,
        den,
        i64::from(max),
    );
    a
}

/// `av_nearer_q()`: which of `q1` and `q2` is nearer to `q`.
///
/// Returns 1 when `q1` is nearer, -1 when `q2` is, and 0 for a tie.
#[must_use]
pub fn nearer_q(q: Rational, q1: Rational, q2: Rational) -> i32 {
    let a = i64::from(q1.num) * i64::from(q2.den) + i64::from(q2.num) * i64::from(q1.den);
    let b = 2 * i64::from(q1.den) * i64::from(q2.den);

    let x_up = rescale_rnd(a, i64::from(q.den), b, AV_ROUND_UP);
    let x_down = rescale_rnd(a, i64::from(q.den), b, AV_ROUND_DOWN);

    (i32::from(x_up > i64::from(q.num)) - i32::from(x_down < i64::from(q.num))) * cmp_q(q2, q1)
}

/// `av_find_nearest_q_idx()`: index of the list entry nearest to `q`.
///
/// The list is terminated by an entry with `den == 0`, as in the original.
#[must_use]
pub fn find_nearest_q_idx(q: Rational, q_list: &[Rational]) -> usize {
    let mut nearest = 0;
    for (i, &candidate) in q_list.iter().enumerate() {
        if candidate.den == 0 {
            break;
        }
        if nearer_q(q, candidate, q_list[nearest]) > 0 {
            nearest = i;
        }
    }
    nearest
}

/// `av_q2intfloat()`: the platform-independent IEEE-754 bit pattern of `q`.
#[must_use]
pub fn q2intfloat(q: Rational) -> u32 {
    let mut num = i64::from(q.num);
    let mut den = i64::from(q.den);
    let mut sign = 0u32;

    if den < 0 {
        den = -den;
        num = -num;
    }
    if num < 0 {
        num = -num;
        sign = 1 << 31;
    }

    if num == 0 && den == 0 {
        return 0xFFC0_0000;
    }
    if num == 0 {
        return 0;
    }
    if den == 0 {
        return sign | 0x7F80_0000;
    }

    let scaled = |shift: i32| {
        if shift >= 0 {
            rescale(num, 1i64 << shift, den)
        } else {
            rescale(num, 1, den << -shift)
        }
    };

    let mut shift = 23 + av_log2(den as u32) - av_log2(num as u32);
    let mut n = scaled(shift);

    shift -= i32::from(n >= (1i64 << 24));
    shift += i32::from(n < (1i64 << 23));

    n = scaled(shift);

    sign | ((150 - shift) as u32) << 23 | (n as u32 - (1 << 23))
}

/// `av_gcd_q()`: the best rational that divides both `a` and `b`.
///
/// Returns `def` when the least common multiple would exceed `max_den`.
#[must_use]
pub fn gcd_q(a: Rational, b: Rational, max_den: i32, def: Rational) -> Rational {
    let divisor = gcd(i64::from(a.den), i64::from(b.den));
    let lcm = (i64::from(a.den) / divisor) * i64::from(b.den);

    if lcm < i64::from(max_den) {
        make_q(gcd(i64::from(a.num), i64::from(b.num)) as i32, lcm as i32)
    } else {
        def
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mathematics::{AV_ROUND_PASS_MINMAX, AV_ROUND_ZERO, rescale_q, rescale_q_rnd};

    #[test]
    fn reduction_is_exact_only_when_it_can_be() {
        let mut num = 0;
        let mut den = 0;

        assert!(reduce(&mut num, &mut den, 2, 4, i64::from(i32::MAX)));
        assert_eq!((num, den), (1, 2));

        assert!(reduce(&mut num, &mut den, 1, 3, i64::from(i32::MAX)));
        assert_eq!((num, den), (1, 3));

        // The nearest value within `max = 1` is `0/1`, not `1/1`.
        assert!(!reduce(&mut num, &mut den, 1, 3, 1));
        assert_eq!((num, den), (0, 1));

        assert!(reduce(&mut num, &mut den, 0, 0, i64::from(i32::MAX)));
        assert_eq!((num, den), (0, 0));

        assert!(reduce(&mut num, &mut den, -1, 2, 100));
        assert_eq!((num, den), (-1, 2));

        assert!(!reduce(
            &mut num,
            &mut den,
            i64::MIN,
            1,
            i64::from(i32::MAX)
        ));
        assert_eq!((num, den), (-i32::MAX, 1));

        assert!(reduce(
            &mut num,
            &mut den,
            i64::MIN,
            i64::MIN,
            i64::from(i32::MAX)
        ));
        assert_eq!((num, den), (1, 1));
    }

    #[test]
    fn rational_arithmetic_reduces() {
        assert_eq!(mul_q(make_q(1, 2), make_q(2, 3)), make_q(1, 3));
        assert_eq!(div_q(make_q(1, 2), make_q(3, 4)), make_q(2, 3));
        assert_eq!(add_q(make_q(1, 2), make_q(1, 3)), make_q(5, 6));
        assert_eq!(sub_q(make_q(1, 2), make_q(1, 3)), make_q(1, 6));
        assert_eq!(inv_q(make_q(3, 4)), make_q(4, 3));
    }

    #[test]
    fn comparison_handles_infinities_and_indefinite_values() {
        assert_eq!(cmp_q(make_q(1, 2), make_q(1, 3)), 1);
        assert_eq!(cmp_q(make_q(1, 3), make_q(1, 2)), -1);
        assert_eq!(cmp_q(make_q(2, 4), make_q(1, 2)), 0);
        assert_eq!(cmp_q(make_q(1, 0), make_q(2, 1)), 1);
        assert_eq!(cmp_q(make_q(-1, 0), make_q(2, 1)), -1);
        assert_eq!(cmp_q(make_q(0, 0), make_q(0, 0)), i32::MIN);
        assert_eq!(cmp_q(make_q(0, 0), make_q(0, 2)), i32::MIN);
        assert_eq!(cmp_q(make_q(0, 1), make_q(0, 2)), 0);
    }

    #[test]
    fn d2q_handles_the_special_values() {
        assert_eq!(d2q(f64::NAN, 100), make_q(0, 0));
        assert_eq!(d2q(f64::INFINITY, 100), make_q(1, 0));
        assert_eq!(d2q(f64::NEG_INFINITY, 100), make_q(-1, 0));
        assert_eq!(d2q(0.0, 100), make_q(0, 1));
        assert_eq!(d2q(0.5, 100), make_q(1, 2));
        assert_eq!(d2q(1.0 / 3.0, 1000), make_q(1, 3));
        assert_eq!(d2q(29.97, 10_000), make_q(2997, 100));
    }

    #[test]
    fn nearest_queries_pick_the_closest_entry() {
        let q = make_q(1, 3);
        assert_eq!(nearer_q(q, make_q(2, 5), make_q(3, 7)), 1);
        assert_eq!(nearer_q(q, make_q(1, 3), make_q(1, 2)), 1);

        let list = [make_q(1, 2), make_q(2, 5), make_q(3, 7), make_q(0, 0)];
        assert_eq!(find_nearest_q_idx(q, &list), 1);
    }

    #[test]
    fn q2intfloat_round_trips_the_common_values() {
        assert_eq!(q2intfloat(make_q(0, 0)), 0xFFC0_0000);
        assert_eq!(q2intfloat(make_q(0, 1)), 0);
        assert_eq!(q2intfloat(make_q(1, 0)), 0x7F80_0000);
        assert_eq!(q2intfloat(make_q(-1, 0)), 0xFF80_0000);
        assert_eq!(q2intfloat(make_q(1, 1)), 0x3F80_0000);
        assert_eq!(q2intfloat(make_q(-1, 1)), 0xBF80_0000);
        assert_eq!(q2intfloat(make_q(1, 2)), 0x3F00_0000);
        assert_eq!(q2intfloat(make_q(1, 3)), 0x3EAA_AAAB);
        assert_eq!(
            q2intfloat(make_q(30000, 1001)),
            (30000.0f32 / 1001.0).to_bits()
        );
    }

    #[test]
    fn gcd_q_uses_the_lcm_bound() {
        assert_eq!(
            gcd_q(make_q(1, 3), make_q(1, 6), 100, make_q(0, 1)),
            make_q(1, 6)
        );
        assert_eq!(
            gcd_q(make_q(1, 3), make_q(1, 6), 4, make_q(9, 9)),
            make_q(9, 9)
        );
    }

    #[test]
    fn rescale_q_uses_the_reduced_time_bases() {
        assert_eq!(rescale_q(1, make_q(1, 1000), make_q(1, 1)), 0);
        assert_eq!(rescale_q(1000, make_q(1, 1000), make_q(1, 1)), 1);
        assert_eq!(
            rescale_q(1, make_q(1, 0), make_q(1, 1)),
            i64::MIN,
            "a zero denominator is an invalid time base"
        );
        // 3 in a 1/1 time base is 6 in a 1/2 time base.
        assert_eq!(
            rescale_q_rnd(3, make_q(1, 1), make_q(1, 2), AV_ROUND_ZERO),
            6
        );
        assert_eq!(
            rescale_q_rnd(
                3,
                make_q(1, 1),
                make_q(1, 2),
                crate::mathematics::AV_ROUND_NEAR_INF | AV_ROUND_PASS_MINMAX
            ),
            6,
            "PASS_MINMAX without a sentinel still rounds normally"
        );
    }
}
