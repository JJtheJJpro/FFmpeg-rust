//! Timestamp strings for logging.
//!
//! Rust counterpart of `libavutil/timestamp.c` and `libavutil/timestamp.h`.
//!
//! The original files are licensed under the GNU Lesser General Public License;
//! see `libavutil/timestamp.c` in the original tree for the full notice.
//!
//! The original fills fixed 32-byte C buffers. Here [`av_ts_make_string`] and
//! [`av_ts_make_time_string`] return `String` values with the same 31-character
//! limit. `av_ts_make_time_string2()` merges into
//! [`av_ts_make_time_string`], which takes the timebase by value.

use crate::mathematics::AV_NOPTS_VALUE;
use crate::rational::{self, Rational};

/// `AV_TS_MAX_STRING_SIZE`: the C buffer size, including the terminator.
pub const AV_TS_MAX_STRING_SIZE: usize = 32;

/// `av_ts_make_string()` and `av_ts2str()`: a plain timestamp string.
#[must_use]
pub fn av_ts_make_string(ts: i64) -> String {
    if ts == AV_NOPTS_VALUE {
        "NOPTS".to_owned()
    } else {
        ts.to_string()
    }
}

/// `av_ts_make_time_string()` and `av_ts_make_time_string2()`: a timestamp
/// scaled by the timebase.
///
/// The precision grows for values below one and the result is trimmed of
/// trailing zeros, like the original. At most
/// [`AV_TS_MAX_STRING_SIZE`] - 1 characters are kept. Only finite values are
/// reproduced; the original's trim loop mangles non-finite ones.
#[must_use]
pub fn av_ts_make_time_string(ts: i64, tb: Rational) -> String {
    if ts == AV_NOPTS_VALUE {
        return "NOPTS".to_owned();
    }

    let value = rational::q2d(tb) * ts as f64;
    let log = if value == 0.0 {
        f64::NEG_INFINITY
    } else {
        value.abs().log10().floor()
    };
    let precision = if log.is_finite() && log < 0.0 {
        (-log + 5.0) as usize
    } else {
        6
    };

    let mut text = format!("{value:.precision$}");
    text.truncate(AV_TS_MAX_STRING_SIZE - 1);
    while text.len() > 1 && text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.pop();
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rational::make_q;

    #[test]
    fn strings_cover_nopts_and_integers() {
        assert_eq!(av_ts_make_string(AV_NOPTS_VALUE), "NOPTS");
        assert_eq!(av_ts_make_string(0), "0");
        assert_eq!(av_ts_make_string(-90000), "-90000");
        assert_eq!(av_ts_make_string(i64::MAX), "9223372036854775807");
    }

    #[test]
    fn time_strings_trim_and_limit() {
        assert_eq!(
            av_ts_make_time_string(AV_NOPTS_VALUE, make_q(1, 1000)),
            "NOPTS"
        );
        assert_eq!(av_ts_make_time_string(0, make_q(1, 1000)), "0");
        assert_eq!(av_ts_make_time_string(0, make_q(-1, 1)), "-0");
        assert_eq!(av_ts_make_time_string(1, make_q(1, 1000)), "0.001");
        assert_eq!(av_ts_make_time_string(90000, make_q(1, 90000)), "1");
        assert_eq!(av_ts_make_time_string(123456, make_q(1, 90000)), "1.371733");
        assert_eq!(
            av_ts_make_time_string(i64::MAX, make_q(1_000_000, 1)),
            "9223372036854775808000000"
        );
    }
}
