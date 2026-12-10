//! Wall-clock and monotonic time helpers.
//!
//! Rust counterpart of `libavutil/time.c` and `libavutil/time.h`.
//!
//! The original files are licensed under the GNU Lesser General Public License;
//! see `libavutil/time.c` in the original tree for the full notice.
//!
//! The reference build uses `gettimeofday()`, `clock_gettime()` and
//! `nanosleep()`. This module uses the standard library clocks and sleep
//! instead. [`av_gettime`] returns microseconds since the Unix epoch.
//! [`av_gettime_relative`] uses microseconds since its first call, so its
//! starting point is arbitrary but monotonic. The C clock starts at a
//! system-wide point; the C header allows an unspecified starting point.

use std::sync::OnceLock;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

fn duration_micros(duration: Duration) -> i64 {
    i64::try_from(duration.as_micros()).unwrap_or(i64::MAX)
}

fn system_micros(time: SystemTime) -> i64 {
    match time.duration_since(UNIX_EPOCH) {
        Ok(duration) => duration_micros(duration),
        Err(error) => -duration_micros(error.duration()),
    }
}

/// `av_gettime()`: the current time in microseconds since the Unix epoch.
#[must_use]
pub fn av_gettime() -> i64 {
    system_micros(SystemTime::now())
}

/// `av_gettime_relative()`: monotonic microseconds from an unspecified start.
///
/// The first call in the process sets the starting point. The value is not
/// related to [`av_gettime`].
#[must_use]
pub fn av_gettime_relative() -> i64 {
    static START: OnceLock<Instant> = OnceLock::new();
    let start = START.get_or_init(Instant::now);
    duration_micros(start.elapsed())
}

/// `av_gettime_relative_is_monotonic()`: whether the relative clock is
/// monotonic.
///
/// The standard library clock is monotonic, so this is always true.
#[must_use]
pub fn av_gettime_relative_is_monotonic() -> bool {
    true
}

/// `av_usleep()`: sleep for `usec` microseconds.
///
/// The original returns `AVERROR(ENOSYS)` when no sleep function exists. The
/// standard library always provides one, so this function cannot fail.
pub fn av_usleep(usec: u32) {
    std::thread::sleep(Duration::from_micros(u64::from(usec)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_time_conversion_handles_epoch_boundaries() {
        let after = UNIX_EPOCH + Duration::from_micros(1_500_000);
        assert_eq!(system_micros(after), 1_500_000);

        let before = UNIX_EPOCH
            .checked_sub(Duration::from_micros(1_500_000))
            .unwrap();
        assert_eq!(system_micros(before), -1_500_000);
    }

    #[test]
    fn system_clock_tracks_now() {
        let now = system_micros(SystemTime::now());
        let value = av_gettime();
        assert!(value > 0);
        assert!((value - now).abs() < 5_000_000);
    }

    #[test]
    fn relative_clock_is_monotonic() {
        assert!(av_gettime_relative_is_monotonic());
        let first = av_gettime_relative();
        av_usleep(1000);
        let second = av_gettime_relative();
        assert!(second >= first);
    }

    #[test]
    fn sleep_zero_and_small_delays_are_infallible() {
        av_usleep(0);
        av_usleep(1);
    }
}
