//! Fast floating-point approximations.
//!
//! Rust counterpart of `libavutil/ffmath.h`.
//!
//! The original file is licensed under the GNU Lesser General Public License;
//! see `libavutil/ffmath.h` in the original tree for the full notice.
//!
//! The header defines inline helpers for code that accepts a small error. They
//! are free functions here; results can differ from the C math library by one
//! unit in the last place.

use crate::mathematics::M_LOG2_10;

/// `ff_exp10()`: `10^x` for double values.
#[must_use]
pub fn ff_exp10(x: f64) -> f64 {
    (M_LOG2_10 * x).exp2()
}

/// `ff_exp10f()`: `10^x` for float values.
///
/// The multiplication stays in double and rounds to float at the `exp2f()`
/// call, like the original.
#[must_use]
pub fn ff_exp10f(x: f32) -> f32 {
    ((M_LOG2_10 * f64::from(x)) as f32).exp2()
}

/// `ff_fast_powf()`: `x^y` for positive `x`, without edge-case handling.
#[must_use]
pub fn ff_fast_powf(x: f32, y: f32) -> f32 {
    (x.ln() * y).exp()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn powers_of_ten_are_close() {
        assert_eq!(ff_exp10(0.0), 1.0);
        assert_eq!(ff_exp10f(0.0), 1.0);
        assert!((ff_exp10(1.0) - 10.0).abs() < 1e-12);
        assert!((ff_exp10f(2.0) - 100.0).abs() < 1e-4);
        assert!((ff_fast_powf(2.0, 10.0) - 1024.0).abs() < 1e-3);
    }
}
