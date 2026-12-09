//! SMPTE timecode helpers.
//!
//! Rust counterpart of `libavutil/timecode.c` and `libavutil/timecode.h`.
//!
//! String-producing functions return an owned `String` instead of writing into
//! a caller buffer. The original logs warnings for non-standard frame rates;
//! this port returns the same values without a log sink.

use crate::common::av_clip;
use crate::error::{AVERROR_EINVAL, AVERROR_INVALIDDATA};
use crate::rational::{Rational, cmp_q, make_q};
use crate::timecode_internal::{SmpteFields, ff_timecode_set_smpte};

/// `AV_TIMECODE_STR_SIZE`: the original's fixed output-buffer size.
pub const AV_TIMECODE_STR_SIZE: usize = 23;

/// `AV_TIMECODE_FLAG_DROPFRAME`.
pub const AV_TIMECODE_FLAG_DROPFRAME: u32 = 1 << 0;
/// `AV_TIMECODE_FLAG_24HOURSMAX`.
pub const AV_TIMECODE_FLAG_24HOURSMAX: u32 = 1 << 1;
/// `AV_TIMECODE_FLAG_ALLOWNEGATIVE`.
pub const AV_TIMECODE_FLAG_ALLOWNEGATIVE: u32 = 1 << 2;

/// `AVTimecode`: an initialized timecode context.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timecode {
    pub start: i32,
    pub flags: u32,
    pub rate: Rational,
    pub fps: u32,
}

/// `AVTimecode` in the original's spelling.
pub type AVTimecode = Timecode;

fn fps_from_frame_rate(rate: Rational) -> i32 {
    if rate.den == 0 || rate.num == 0 {
        return -1;
    }
    ((i64::from(rate.num) + i64::from(rate.den) / 2) / i64::from(rate.den)) as i32
}

fn check_fps(fps: i32) -> i32 {
    match fps {
        24 | 25 | 30 | 48 | 50 | 60 | 100 | 120 | 150 => 0,
        _ => -1,
    }
}

fn check_timecode(tc: &Timecode) -> Result<(), i32> {
    if tc.fps as i32 <= 0 {
        return Err(AVERROR_EINVAL);
    }
    if tc.flags & AV_TIMECODE_FLAG_DROPFRAME != 0 && !tc.fps.is_multiple_of(30) {
        return Err(AVERROR_EINVAL);
    }
    Ok(())
}

/// `av_timecode_adjust_ntsc_framenum2()`: adjust a frame number for NTSC
/// drop-frame timecode.
#[must_use]
pub fn av_timecode_adjust_ntsc_framenum2(framenum: i32, fps: i32) -> i32 {
    let (drop_frames, frames_per_10mins) = if fps != 0 && fps % 30 == 0 {
        ((fps / 30).wrapping_mul(2), (fps / 30).wrapping_mul(17982))
    } else {
        return framenum;
    };
    if frames_per_10mins == 0 {
        return framenum;
    }

    let d = framenum / frames_per_10mins;
    let m = framenum % frames_per_10mins;
    let adjust = 9u32
        .wrapping_mul(drop_frames as u32)
        .wrapping_mul(d as u32)
        .wrapping_add(
            (drop_frames as u32)
                .wrapping_mul((m.wrapping_sub(drop_frames) / (frames_per_10mins / 10)) as u32),
        );
    framenum.wrapping_add(adjust as i32)
}

/// `av_timecode_get_smpte_from_framenum()`: convert a frame number to the
/// 32-bit SMPTE representation.
#[must_use]
pub fn av_timecode_get_smpte_from_framenum(tc: &Timecode, framenum: i32) -> u32 {
    if tc.fps == 0 {
        return 0;
    }
    let drop = tc.flags & AV_TIMECODE_FLAG_DROPFRAME != 0;
    let mut frame = framenum.wrapping_add(tc.start);
    if drop {
        frame = av_timecode_adjust_ntsc_framenum2(frame, tc.fps as i32);
    }
    let fps = i64::from(tc.fps);
    let ff = (i64::from(frame) % fps) as i32;
    let ss = (i64::from(frame) / fps % 60) as i32;
    let mm = (i64::from(frame) / (fps * 60) % 60) as i32;
    let hh = (i64::from(frame) / (fps * 3600) % 24) as i32;
    av_timecode_get_smpte(tc.rate, i32::from(drop), hh, mm, ss, ff)
}

/// `av_timecode_get_smpte()`: build the 32-bit SMPTE representation from its
/// fields.
#[must_use]
pub fn av_timecode_get_smpte(rate: Rational, drop: i32, hh: i32, mm: i32, ss: i32, ff: i32) -> u32 {
    let mut tc = 0u32;
    let mut ff = ff;

    if cmp_q(rate, make_q(30, 1)) == 1 {
        if ff % 2 == 1 {
            if cmp_q(rate, make_q(50, 1)) == 0 {
                tc |= 1 << 7;
            } else {
                tc |= 1 << 23;
            }
        }
        ff /= 2;
    }

    let hh = hh % 24;
    let mm = av_clip(mm, 0, 59);
    let ss = av_clip(ss, 0, 59);
    let ff = ff % 40;

    tc |= (drop as u32) << 30;
    tc |= ((ff / 10) as u32) << 28;
    tc |= ((ff % 10) as u32) << 24;
    tc |= ((ss / 10) as u32) << 20;
    tc |= ((ss % 10) as u32) << 16;
    tc |= ((mm / 10) as u32) << 12;
    tc |= ((mm % 10) as u32) << 8;
    tc |= ((hh / 10) as u32) << 4;
    tc |= (hh % 10) as u32;
    tc
}

/// `av_timecode_make_string()`: format a frame number as `hh:mm:ss[:;.]ff`.
#[must_use]
pub fn av_timecode_make_string(tc: &Timecode, framenum_arg: i32) -> String {
    if tc.fps == 0 {
        return String::new();
    }
    let fps = i64::from(tc.fps);
    let drop = tc.flags & AV_TIMECODE_FLAG_DROPFRAME != 0;
    let mut frame = i64::from(framenum_arg) + i64::from(tc.start);
    if drop {
        frame = i64::from(av_timecode_adjust_ntsc_framenum2(frame as i32, fps as i32));
    }

    let mut neg = false;
    if frame < 0 {
        frame = frame.wrapping_neg();
        neg = tc.flags & AV_TIMECODE_FLAG_ALLOWNEGATIVE != 0;
    }

    let ff = frame % fps;
    let ss = frame / fps % 60;
    let mm = frame / (fps * 60) % 60;
    let mut hh = frame / (fps * 3600);
    if tc.flags & AV_TIMECODE_FLAG_24HOURSMAX != 0 {
        hh %= 24;
    }
    let ff_len = if tc.fps > 10000 {
        5
    } else if tc.fps > 1000 {
        4
    } else if tc.fps > 100 {
        3
    } else if tc.fps > 10 {
        2
    } else {
        1
    };
    let frames = format!("{:0>width$}", ff, width = ff_len);
    format!(
        "{}{hh:02}:{mm:02}:{ss:02}{}{}",
        if neg { "-" } else { "" },
        if drop { ';' } else { ':' },
        frames
    )
}

/// `av_timecode_make_smpte_tc_string2()`: format a 32-bit SMPTE timecode.
#[must_use]
pub fn av_timecode_make_smpte_tc_string2(
    rate: Rational,
    tcsmpte: u32,
    prevent_df: bool,
    skip_field: bool,
) -> String {
    let SmpteFields {
        drop,
        hh,
        mm,
        ss,
        ff,
    } = ff_timecode_set_smpte(rate, tcsmpte, prevent_df, skip_field);
    format!(
        "{hh:02}:{mm:02}:{ss:02}{}{ff:02}",
        if drop { ';' } else { ':' }
    )
}

/// `av_timecode_make_smpte_tc_string()`: format a 32-bit SMPTE timecode at
/// 30 fps.
#[must_use]
pub fn av_timecode_make_smpte_tc_string(tcsmpte: u32, prevent_df: bool) -> String {
    av_timecode_make_smpte_tc_string2(make_q(30, 1), tcsmpte, prevent_df, true)
}

/// `av_timecode_make_mpeg_tc_string()`: format a 25-bit MPEG GOP timecode.
#[must_use]
pub fn av_timecode_make_mpeg_tc_string(tc25bit: u32) -> String {
    format!(
        "{:02}:{:02}:{:02}{}{:02}",
        (tc25bit >> 19) & 0x1f,
        (tc25bit >> 13) & 0x3f,
        (tc25bit >> 6) & 0x3f,
        if tc25bit & (1 << 24) != 0 { ';' } else { ':' },
        tc25bit & 0x3f
    )
}

/// `av_timecode_check_frame_rate()`: 0 for a supported frame rate, -1
/// otherwise.
#[must_use]
pub fn av_timecode_check_frame_rate(rate: Rational) -> i32 {
    check_fps(fps_from_frame_rate(rate))
}

/// `av_timecode_init()`: initialize a timecode context.
pub fn av_timecode_init(rate: Rational, flags: u32, frame_start: i32) -> Result<Timecode, i32> {
    let tc = Timecode {
        start: frame_start,
        flags,
        rate,
        fps: fps_from_frame_rate(rate) as u32,
    };
    check_timecode(&tc)?;
    Ok(tc)
}

/// `av_timecode_init_from_components()`: initialize a timecode from clock
/// fields.
pub fn av_timecode_init_from_components(
    rate: Rational,
    flags: u32,
    hh: i32,
    mm: i32,
    ss: i32,
    ff: i32,
) -> Result<Timecode, i32> {
    let mut tc = Timecode {
        start: 0,
        flags,
        rate,
        fps: fps_from_frame_rate(rate) as u32,
    };
    check_timecode(&tc)?;

    let mut seconds = i64::from(hh) * 3600 + i64::from(mm) * 60 + i64::from(ss);
    if seconds != i64::from(seconds as i32) {
        return Err(AVERROR_EINVAL);
    }
    seconds = seconds
        .checked_mul(i64::from(tc.fps))
        .and_then(|value| value.checked_add(i64::from(ff)))
        .ok_or(AVERROR_EINVAL)?;
    if seconds != i64::from(seconds as i32) {
        return Err(AVERROR_EINVAL);
    }
    tc.start = seconds as i32;

    if tc.flags & AV_TIMECODE_FLAG_DROPFRAME != 0 {
        let tmins = hh.wrapping_mul(60).wrapping_add(mm);
        let drop = (tc.fps / 30).wrapping_mul(2) as i32;
        tc.start = tc
            .start
            .wrapping_sub(drop.wrapping_mul(tmins.wrapping_sub(tmins / 10)));
    }
    Ok(tc)
}

fn scan_int(bytes: &[u8], position: &mut usize) -> Option<i32> {
    while bytes.get(*position).is_some_and(u8::is_ascii_whitespace) {
        *position += 1;
    }
    let start = *position;
    if matches!(bytes.get(*position), Some(b'+' | b'-')) {
        *position += 1;
    }
    let digits = *position;
    while bytes.get(*position).is_some_and(u8::is_ascii_digit) {
        *position += 1;
    }
    if *position == digits {
        return None;
    }
    std::str::from_utf8(&bytes[start..*position])
        .ok()?
        .parse()
        .ok()
}

fn parse_timecode_string(value: &str) -> Option<(i32, i32, i32, u8, i32)> {
    let bytes = value.as_bytes();
    let mut position = 0;
    let hh = scan_int(bytes, &mut position)?;
    if bytes.get(position) != Some(&b':') {
        return None;
    }
    position += 1;
    let mm = scan_int(bytes, &mut position)?;
    if bytes.get(position) != Some(&b':') {
        return None;
    }
    position += 1;
    let ss = scan_int(bytes, &mut position)?;
    let separator = *bytes.get(position)?;
    position += 1;
    let ff = scan_int(bytes, &mut position)?;
    Some((hh, mm, ss, separator, ff))
}

/// `av_timecode_init_from_string()`: parse `hh:mm:ss[:;.]ff`.
pub fn av_timecode_init_from_string(rate: Rational, value: &str) -> Result<Timecode, i32> {
    let (hh, mm, ss, separator, ff) = parse_timecode_string(value).ok_or(AVERROR_INVALIDDATA)?;
    let flags = if separator == b':' {
        0
    } else {
        AV_TIMECODE_FLAG_DROPFRAME
    };
    av_timecode_init_from_components(rate, flags, hh, mm, ss, ff)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ntsc_adjustment_matches_the_drop_frame_sequence() {
        assert_eq!(av_timecode_adjust_ntsc_framenum2(1800, 30), 1802);
        assert_eq!(av_timecode_adjust_ntsc_framenum2(17982, 30), 18000);
        assert_eq!(av_timecode_adjust_ntsc_framenum2(1000, 25), 1000);
        assert_eq!(av_timecode_adjust_ntsc_framenum2(3600, 60), 3604);
    }

    #[test]
    fn smpte_fields_round_trip_at_common_rates() {
        let tc30 = av_timecode_get_smpte(make_q(30, 1), 0, 1, 2, 3, 4);
        assert_eq!(av_timecode_make_smpte_tc_string(tc30, true), "01:02:03:04");

        let tc50 = av_timecode_get_smpte(make_q(50, 1), 0, 1, 2, 3, 4);
        assert_eq!(
            av_timecode_make_smpte_tc_string2(make_q(50, 1), tc50, true, false),
            "01:02:03:04"
        );

        let fields = ff_timecode_set_smpte(make_q(50, 1), tc50, false, false);
        assert_eq!(fields.hh, 1);
        assert_eq!(fields.mm, 2);
        assert_eq!(fields.ss, 3);
        assert_eq!(fields.ff, 4);
    }

    #[test]
    fn strings_and_components_keep_drop_frame_and_negative_flags() {
        let tc = av_timecode_init_from_string(make_q(30000, 1001), "00:01:00;02").unwrap();
        assert_eq!(tc.flags, AV_TIMECODE_FLAG_DROPFRAME);
        assert_eq!(tc.start, 1800);

        let tc = av_timecode_init(make_q(25, 1), AV_TIMECODE_FLAG_ALLOWNEGATIVE, -100).unwrap();
        assert_eq!(av_timecode_make_string(&tc, 0), "-00:00:04:00");

        let tc = av_timecode_init(make_q(25, 1), 0, 0).unwrap();
        assert_eq!(av_timecode_make_string(&tc, 35), "00:00:01:10");
    }

    #[test]
    fn invalid_rates_and_strings_are_rejected() {
        assert_eq!(
            av_timecode_init(make_q(25, 1), AV_TIMECODE_FLAG_DROPFRAME, 0),
            Err(AVERROR_EINVAL)
        );
        assert_eq!(av_timecode_init(make_q(0, 1), 0, 0), Err(AVERROR_EINVAL));
        assert_eq!(
            av_timecode_init_from_string(make_q(25, 1), "notvalid"),
            Err(AVERROR_INVALIDDATA)
        );
        assert_eq!(av_timecode_check_frame_rate(make_q(30000, 1001)), 0);
        assert_eq!(av_timecode_check_frame_rate(make_q(15, 1)), -1);
    }
}
