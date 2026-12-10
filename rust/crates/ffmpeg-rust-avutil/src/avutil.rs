//! Core libavutil constants and small helpers.
//!
//! Rust counterpart of `libavutil/avutil.h`.
//!
//! The original file is licensed under the GNU Lesser General Public License;
//! see `libavutil/avutil.h` in the original tree for the full notice.
//!
//! The header also declares functions implemented in `utils.c` and
//! `version.c`; those live in the [`crate::utils`] and [`crate::version`]
//! modules.

use crate::rational::Rational;

/// `AVMEDIA_TYPE_UNKNOWN`: usually treated as `AVMEDIA_TYPE_DATA`.
pub const AVMEDIA_TYPE_UNKNOWN: i32 = -1;
/// `AVMEDIA_TYPE_VIDEO`.
pub const AVMEDIA_TYPE_VIDEO: i32 = 0;
/// `AVMEDIA_TYPE_AUDIO`.
pub const AVMEDIA_TYPE_AUDIO: i32 = 1;
/// `AVMEDIA_TYPE_DATA`.
pub const AVMEDIA_TYPE_DATA: i32 = 2;
/// `AVMEDIA_TYPE_SUBTITLE`.
pub const AVMEDIA_TYPE_SUBTITLE: i32 = 3;
/// `AVMEDIA_TYPE_ATTACHMENT`.
pub const AVMEDIA_TYPE_ATTACHMENT: i32 = 4;
/// `AVMEDIA_TYPE_NB`: the number of media type values.
pub const AVMEDIA_TYPE_NB: i32 = 5;

/// `AV_PICTURE_TYPE_NONE`: undefined.
pub const AV_PICTURE_TYPE_NONE: i32 = 0;
/// `AV_PICTURE_TYPE_I`: intra.
pub const AV_PICTURE_TYPE_I: i32 = 1;
/// `AV_PICTURE_TYPE_P`: predicted.
pub const AV_PICTURE_TYPE_P: i32 = 2;
/// `AV_PICTURE_TYPE_B`: bi-directionally predicted.
pub const AV_PICTURE_TYPE_B: i32 = 3;
/// `AV_PICTURE_TYPE_S`: S(GMC)-VOP MPEG-4.
pub const AV_PICTURE_TYPE_S: i32 = 4;
/// `AV_PICTURE_TYPE_SI`: switching intra.
pub const AV_PICTURE_TYPE_SI: i32 = 5;
/// `AV_PICTURE_TYPE_SP`: switching predicted.
pub const AV_PICTURE_TYPE_SP: i32 = 6;
/// `AV_PICTURE_TYPE_BI`: BI type.
pub const AV_PICTURE_TYPE_BI: i32 = 7;

/// `FF_LAMBDA_SHIFT`.
pub const FF_LAMBDA_SHIFT: i32 = 7;
/// `FF_LAMBDA_SCALE`.
pub const FF_LAMBDA_SCALE: i32 = 1 << FF_LAMBDA_SHIFT;
/// `FF_QP2LAMBDA`: the H.263 QP to lambda factor.
pub const FF_QP2LAMBDA: i32 = 118;
/// `FF_LAMBDA_MAX`.
pub const FF_LAMBDA_MAX: i32 = 256 * 128 - 1;
/// `FF_QUALITY_SCALE`: an alias of `FF_LAMBDA_SCALE`.
pub const FF_QUALITY_SCALE: i32 = FF_LAMBDA_SCALE;

/// `AV_NOPTS_VALUE`: the undefined timestamp value.
pub const AV_NOPTS_VALUE: i64 = i64::MIN;
/// `AV_TIME_BASE`: the internal time base as an integer.
pub const AV_TIME_BASE: i32 = 1_000_000;
/// `AV_TIME_BASE_Q`: the internal time base as a rational.
pub const AV_TIME_BASE_Q: Rational = Rational {
    num: 1,
    den: AV_TIME_BASE,
};

/// `AV_FOURCC_MAX_STRING_SIZE`: the buffer size the FourCC string fits in.
pub const AV_FOURCC_MAX_STRING_SIZE: usize = 32;

/// `av_x_if_null()`: `p` when it is present, otherwise `x`.
#[must_use]
pub fn av_x_if_null<T>(p: Option<T>, x: T) -> T {
    p.unwrap_or(x)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_null_helper_match_the_header() {
        assert_eq!(av_x_if_null(Some(3), 5), 3);
        assert_eq!(av_x_if_null(None, 5), 5);
        assert_eq!(
            AV_TIME_BASE_Q,
            Rational {
                num: 1,
                den: 1_000_000
            }
        );
        assert_eq!(AV_NOPTS_VALUE, i64::MIN);
        assert_eq!(FF_LAMBDA_MAX, 32_767);
    }
}
