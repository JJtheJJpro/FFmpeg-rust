//! Small libavutil utility functions.
//!
//! Rust counterpart of `libavutil/utils.c`.
//!
//! The original file is licensed under the GNU Lesser General Public License;
//! see `libavutil/utils.c` in the original tree for the full notice.

use crate::avutil::{
    AV_PICTURE_TYPE_B, AV_PICTURE_TYPE_BI, AV_PICTURE_TYPE_I, AV_PICTURE_TYPE_P, AV_PICTURE_TYPE_S,
    AV_PICTURE_TYPE_SI, AV_PICTURE_TYPE_SP, AV_TIME_BASE_Q, AVMEDIA_TYPE_ATTACHMENT,
    AVMEDIA_TYPE_AUDIO, AVMEDIA_TYPE_DATA, AVMEDIA_TYPE_SUBTITLE, AVMEDIA_TYPE_VIDEO,
};
use crate::rational::Rational;

/// `av_get_media_type_string()`: the media type name, or `None` instead of
/// `NULL`.
#[must_use]
pub fn av_get_media_type_string(media_type: i32) -> Option<&'static str> {
    match media_type {
        AVMEDIA_TYPE_VIDEO => Some("video"),
        AVMEDIA_TYPE_AUDIO => Some("audio"),
        AVMEDIA_TYPE_DATA => Some("data"),
        AVMEDIA_TYPE_SUBTITLE => Some("subtitle"),
        AVMEDIA_TYPE_ATTACHMENT => Some("attachment"),
        _ => None,
    }
}

/// `av_get_picture_type_char()`: one letter for the picture type, or `'?'`.
#[must_use]
pub fn av_get_picture_type_char(pict_type: i32) -> char {
    match pict_type {
        AV_PICTURE_TYPE_I => 'I',
        AV_PICTURE_TYPE_P => 'P',
        AV_PICTURE_TYPE_B => 'B',
        AV_PICTURE_TYPE_S => 'S',
        AV_PICTURE_TYPE_SI => 'i',
        AV_PICTURE_TYPE_SP => 'p',
        AV_PICTURE_TYPE_BI => 'b',
        _ => '?',
    }
}

/// `av_get_time_base_q()`: the `AV_TIME_BASE_Q` rational.
#[must_use]
pub fn av_get_time_base_q() -> Rational {
    AV_TIME_BASE_Q
}

/// `av_fourcc_make_string()`: the printable FourCC text, returned as an owned
/// string instead of writing into a caller buffer.
#[must_use]
pub fn av_fourcc_make_string(fourcc: u32) -> String {
    let mut fourcc = fourcc;
    let mut text = String::new();
    for _ in 0..4 {
        let c = (fourcc & 0xff) as u8;
        if c.is_ascii_alphanumeric() || (c != 0 && matches!(c, b'.' | b' ' | b'-' | b'_')) {
            text.push(char::from(c));
        } else {
            text.push_str(&format!("[{c}]"));
        }
        fourcc >>= 8;
    }
    text
}

/// `av_assert0_fpu()`: the original checks the x87 state only in x86
/// inline-assembly builds. Rust does not keep state there, so this is a no-op.
pub fn av_assert0_fpu() {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::avutil::{AV_PICTURE_TYPE_NONE, AVMEDIA_TYPE_UNKNOWN};

    #[test]
    fn strings_and_fourcc_match_the_tables() {
        assert_eq!(av_get_media_type_string(AVMEDIA_TYPE_VIDEO), Some("video"));
        assert_eq!(av_get_media_type_string(AVMEDIA_TYPE_UNKNOWN), None);
        assert_eq!(av_get_picture_type_char(AV_PICTURE_TYPE_NONE), '?');
        assert_eq!(av_get_picture_type_char(AV_PICTURE_TYPE_SI), 'i');
        assert_eq!(av_fourcc_make_string(u32::from_le_bytes(*b"avc1")), "avc1");
        assert_eq!(av_fourcc_make_string(0), "[0][0][0][0]");
        assert_eq!(
            av_get_time_base_q(),
            Rational {
                num: 1,
                den: 1_000_000
            }
        );
    }
}
