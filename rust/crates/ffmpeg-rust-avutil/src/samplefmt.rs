//! Audio sample formats.
//!
//! Rust counterpart of `libavutil/samplefmt.c` and `libavutil/samplefmt.h`.
//!
//! The format constants, their names and bit depths, the planar/packed
//! alternative forms, the format strings and `av_samples_get_buffer_size()`
//! follow the original. The buffer allocation and manipulation helpers
//! (`av_samples_fill_arrays()`, `av_samples_alloc()`,
//! `av_samples_alloc_array_and_samples()`, `av_samples_copy()` and
//! `av_samples_set_silence()`) are not ported yet; they need the memory and
//! plane-pointer model of the original.

use crate::avstring::cstr;
use crate::error::AVERROR_EINVAL;

/// `AV_SAMPLE_FMT_NONE`: an invalid/unknown format.
pub const AV_SAMPLE_FMT_NONE: i32 = -1;
/// Unsigned 8-bit samples.
pub const AV_SAMPLE_FMT_U8: i32 = 0;
/// Signed 16-bit samples.
pub const AV_SAMPLE_FMT_S16: i32 = 1;
/// Signed 32-bit samples.
pub const AV_SAMPLE_FMT_S32: i32 = 2;
/// Single-precision floating point samples.
pub const AV_SAMPLE_FMT_FLT: i32 = 3;
/// Double-precision floating point samples.
pub const AV_SAMPLE_FMT_DBL: i32 = 4;
/// Unsigned 8-bit samples, planar.
pub const AV_SAMPLE_FMT_U8P: i32 = 5;
/// Signed 16-bit samples, planar.
pub const AV_SAMPLE_FMT_S16P: i32 = 6;
/// Signed 32-bit samples, planar.
pub const AV_SAMPLE_FMT_S32P: i32 = 7;
/// Single-precision floating point samples, planar.
pub const AV_SAMPLE_FMT_FLTP: i32 = 8;
/// Double-precision floating point samples, planar.
pub const AV_SAMPLE_FMT_DBLP: i32 = 9;
/// Signed 64-bit samples.
pub const AV_SAMPLE_FMT_S64: i32 = 10;
/// Signed 64-bit samples, planar.
pub const AV_SAMPLE_FMT_S64P: i32 = 11;
/// DSD bitstream, interleaved: each byte holds eight one-bit samples.
pub const AV_SAMPLE_FMT_DSD: i32 = 12;
/// The number of sample formats.
pub const AV_SAMPLE_FMT_NB: i32 = 13;

/// One `SampleFmtInfo` entry of the original table.
struct SampleFmtInfo {
    name: &'static str,
    bits: i32,
    planar: bool,
    alt: i32,
}

/// `sample_fmt_info[]`, indexed by sample format.
const SAMPLE_FMT_INFO: [SampleFmtInfo; AV_SAMPLE_FMT_NB as usize] = [
    SampleFmtInfo {
        name: "u8",
        bits: 8,
        planar: false,
        alt: AV_SAMPLE_FMT_U8P,
    },
    SampleFmtInfo {
        name: "s16",
        bits: 16,
        planar: false,
        alt: AV_SAMPLE_FMT_S16P,
    },
    SampleFmtInfo {
        name: "s32",
        bits: 32,
        planar: false,
        alt: AV_SAMPLE_FMT_S32P,
    },
    SampleFmtInfo {
        name: "flt",
        bits: 32,
        planar: false,
        alt: AV_SAMPLE_FMT_FLTP,
    },
    SampleFmtInfo {
        name: "dbl",
        bits: 64,
        planar: false,
        alt: AV_SAMPLE_FMT_DBLP,
    },
    SampleFmtInfo {
        name: "u8p",
        bits: 8,
        planar: true,
        alt: AV_SAMPLE_FMT_U8,
    },
    SampleFmtInfo {
        name: "s16p",
        bits: 16,
        planar: true,
        alt: AV_SAMPLE_FMT_S16,
    },
    SampleFmtInfo {
        name: "s32p",
        bits: 32,
        planar: true,
        alt: AV_SAMPLE_FMT_S32,
    },
    SampleFmtInfo {
        name: "fltp",
        bits: 32,
        planar: true,
        alt: AV_SAMPLE_FMT_FLT,
    },
    SampleFmtInfo {
        name: "dblp",
        bits: 64,
        planar: true,
        alt: AV_SAMPLE_FMT_DBL,
    },
    SampleFmtInfo {
        name: "s64",
        bits: 64,
        planar: false,
        alt: AV_SAMPLE_FMT_S64P,
    },
    SampleFmtInfo {
        name: "s64p",
        bits: 64,
        planar: true,
        alt: AV_SAMPLE_FMT_S64,
    },
    SampleFmtInfo {
        name: "dsd",
        bits: 8,
        planar: false,
        alt: AV_SAMPLE_FMT_DSD,
    },
];

/// `av_get_sample_fmt_name()`: the name of `sample_fmt`, or `None` when it is
/// out of range.
#[must_use]
pub fn av_get_sample_fmt_name(sample_fmt: i32) -> Option<&'static str> {
    if !(0..AV_SAMPLE_FMT_NB).contains(&sample_fmt) {
        return None;
    }
    Some(SAMPLE_FMT_INFO[sample_fmt as usize].name)
}

/// `av_get_sample_fmt()`: the format with `name`, or [`AV_SAMPLE_FMT_NONE`].
#[must_use]
pub fn av_get_sample_fmt(name: &[u8]) -> i32 {
    let name = cstr(name);
    for (index, info) in SAMPLE_FMT_INFO.iter().enumerate() {
        if info.name.as_bytes() == name {
            return index as i32;
        }
    }
    AV_SAMPLE_FMT_NONE
}

/// `av_get_alt_sample_fmt()`: the same format when it already has the
/// requested planar layout, otherwise its alternative form.
///
/// `planar` is an `int` in the original, so any value other than the format's
/// own 0/1 flag selects the alternative form.
#[must_use]
pub fn av_get_alt_sample_fmt(sample_fmt: i32, planar: i32) -> i32 {
    if !(0..AV_SAMPLE_FMT_NB).contains(&sample_fmt) {
        return AV_SAMPLE_FMT_NONE;
    }
    let info = &SAMPLE_FMT_INFO[sample_fmt as usize];
    if i32::from(info.planar) == planar {
        sample_fmt
    } else {
        info.alt
    }
}

/// `av_get_packed_sample_fmt()`: the packed form of `sample_fmt`.
#[must_use]
pub fn av_get_packed_sample_fmt(sample_fmt: i32) -> i32 {
    if !(0..AV_SAMPLE_FMT_NB).contains(&sample_fmt) {
        return AV_SAMPLE_FMT_NONE;
    }
    let info = &SAMPLE_FMT_INFO[sample_fmt as usize];
    if info.planar { info.alt } else { sample_fmt }
}

/// `av_get_planar_sample_fmt()`: the planar form of `sample_fmt`.
#[must_use]
pub fn av_get_planar_sample_fmt(sample_fmt: i32) -> i32 {
    if !(0..AV_SAMPLE_FMT_NB).contains(&sample_fmt) {
        return AV_SAMPLE_FMT_NONE;
    }
    let info = &SAMPLE_FMT_INFO[sample_fmt as usize];
    if info.planar { sample_fmt } else { info.alt }
}

/// Copy `text` with `snprintf(buf, buf.len(), ...)` truncation: at most
/// `buf.len() - 1` bytes followed by a NUL, leaving the rest untouched.
fn write_truncated(buf: &mut [u8], text: &str) {
    if buf.is_empty() {
        return;
    }
    let bytes = text.as_bytes();
    let length = bytes.len().min(buf.len() - 1);
    buf[..length].copy_from_slice(&bytes[..length]);
    buf[length] = 0;
}

/// `av_get_sample_fmt_string()`: format a header for a negative `sample_fmt`,
/// one `name   depth` row otherwise, and leave the buffer untouched for an
/// out-of-range format.
///
/// The returned slice is the NUL-terminated contents of `buf`. The original
/// returns the buffer pointer and leaves it untouched for `sample_fmt >=
/// AV_SAMPLE_FMT_NB`, which is reproduced.
pub fn av_get_sample_fmt_string(buf: &mut [u8], sample_fmt: i32) -> &[u8] {
    if sample_fmt < 0 {
        write_truncated(buf, "name   depth");
    } else if sample_fmt < AV_SAMPLE_FMT_NB {
        let info = &SAMPLE_FMT_INFO[sample_fmt as usize];
        write_truncated(buf, &format!("{:<6}   {:>2} ", info.name, info.bits));
    }
    cstr(buf)
}

/// `av_get_bytes_per_sample()`: bytes per sample, or 0 for an unknown format.
#[must_use]
pub fn av_get_bytes_per_sample(sample_fmt: i32) -> i32 {
    if !(0..AV_SAMPLE_FMT_NB).contains(&sample_fmt) {
        return 0;
    }
    SAMPLE_FMT_INFO[sample_fmt as usize].bits >> 3
}

/// `av_sample_fmt_is_planar()`: 1 for a planar format, 0 otherwise.
#[must_use]
pub fn av_sample_fmt_is_planar(sample_fmt: i32) -> i32 {
    if !(0..AV_SAMPLE_FMT_NB).contains(&sample_fmt) {
        return 0;
    }
    i32::from(SAMPLE_FMT_INFO[sample_fmt as usize].planar)
}

/// `FFALIGN(x, a)`: the original macro's bit arithmetic, not a general
/// round-up for non-power-of-two alignments.
fn ffalign(value: i32, align: i32) -> i32 {
    value.wrapping_add(align).wrapping_sub(1) & !(align - 1)
}

/// `av_samples_get_buffer_size()`: the buffer size for audio data.
///
/// An `align` of 0 selects the original's default: a 32-sample alignment for
/// the sample count and a line alignment of 1. The `linesize` output is only
/// written on success.
pub fn av_samples_get_buffer_size(
    linesize: Option<&mut i32>,
    nb_channels: i32,
    nb_samples: i32,
    sample_fmt: i32,
    align: i32,
) -> i32 {
    let sample_size = av_get_bytes_per_sample(sample_fmt);
    let planar = av_sample_fmt_is_planar(sample_fmt);
    let mut nb_samples = nb_samples;
    let mut align = align;

    if sample_size == 0 || nb_samples <= 0 || nb_channels <= 0 {
        return AVERROR_EINVAL;
    }

    if align == 0 {
        if nb_samples > i32::MAX - 31 {
            return AVERROR_EINVAL;
        }
        align = 1;
        nb_samples = ffalign(nb_samples, 32);
    }

    if nb_channels > i32::MAX / align
        || i64::from(nb_channels) * i64::from(nb_samples)
            > i64::from((i32::MAX - align * nb_channels) / sample_size)
    {
        return AVERROR_EINVAL;
    }

    let line_size = if planar != 0 {
        ffalign(nb_samples * sample_size, align)
    } else {
        ffalign(nb_samples * sample_size * nb_channels, align)
    };
    if let Some(linesize) = linesize {
        *linesize = line_size;
    }

    if planar != 0 {
        line_size * nb_channels
    } else {
        line_size
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_format_round_trips_through_its_metadata() {
        for (index, info) in SAMPLE_FMT_INFO.iter().enumerate() {
            let sample_fmt = index as i32;
            assert_eq!(av_get_sample_fmt_name(sample_fmt), Some(info.name));
            assert_eq!(av_get_sample_fmt(info.name.as_bytes()), sample_fmt);
            assert_eq!(av_get_bytes_per_sample(sample_fmt), info.bits / 8);
            assert_eq!(av_sample_fmt_is_planar(sample_fmt), i32::from(info.planar));
            assert_eq!(
                av_get_alt_sample_fmt(sample_fmt, 0),
                if info.planar { info.alt } else { sample_fmt }
            );
            assert_eq!(
                av_get_alt_sample_fmt(sample_fmt, 1),
                if info.planar { sample_fmt } else { info.alt }
            );
            // Any value other than the format's own 0/1 flag takes the
            // alternative form.
            assert_eq!(av_get_alt_sample_fmt(sample_fmt, 2), info.alt);
            assert_eq!(
                av_get_packed_sample_fmt(sample_fmt),
                if info.planar { info.alt } else { sample_fmt }
            );
            assert_eq!(
                av_get_planar_sample_fmt(sample_fmt),
                if info.planar { sample_fmt } else { info.alt }
            );
        }
    }

    #[test]
    fn out_of_range_formats_are_rejected() {
        assert_eq!(av_get_sample_fmt_name(AV_SAMPLE_FMT_NONE), None);
        assert_eq!(av_get_sample_fmt_name(AV_SAMPLE_FMT_NB), None);
        assert_eq!(av_get_bytes_per_sample(AV_SAMPLE_FMT_NONE), 0);
        assert_eq!(av_get_bytes_per_sample(AV_SAMPLE_FMT_NB), 0);
        assert_eq!(av_sample_fmt_is_planar(AV_SAMPLE_FMT_NONE), 0);
        assert_eq!(av_sample_fmt_is_planar(AV_SAMPLE_FMT_NB), 0);
        assert_eq!(
            av_get_alt_sample_fmt(AV_SAMPLE_FMT_NONE, 0),
            AV_SAMPLE_FMT_NONE
        );
        assert_eq!(
            av_get_alt_sample_fmt(AV_SAMPLE_FMT_NB, 1),
            AV_SAMPLE_FMT_NONE
        );
        assert_eq!(
            av_get_packed_sample_fmt(AV_SAMPLE_FMT_NONE),
            AV_SAMPLE_FMT_NONE
        );
        assert_eq!(
            av_get_planar_sample_fmt(AV_SAMPLE_FMT_NB),
            AV_SAMPLE_FMT_NONE
        );
    }

    #[test]
    fn names_match_exactly_and_are_case_sensitive() {
        assert_eq!(av_get_sample_fmt(b"u8"), AV_SAMPLE_FMT_U8);
        assert_eq!(av_get_sample_fmt(b"dsd"), AV_SAMPLE_FMT_DSD);
        assert_eq!(av_get_sample_fmt(b"U8"), AV_SAMPLE_FMT_NONE);
        assert_eq!(av_get_sample_fmt(b"u8p"), AV_SAMPLE_FMT_U8P);
        assert_eq!(av_get_sample_fmt(b"u8\0junk"), AV_SAMPLE_FMT_U8);
        assert_eq!(av_get_sample_fmt(b"bogus"), AV_SAMPLE_FMT_NONE);
        assert_eq!(av_get_sample_fmt(b""), AV_SAMPLE_FMT_NONE);
    }

    #[test]
    fn format_strings_and_truncation_match_snprintf() {
        let mut buf = [0xAAu8; 16];
        assert_eq!(av_get_sample_fmt_string(&mut buf, -1), b"name   depth");
        assert_eq!(&buf[12..], &[0, 0xAA, 0xAA, 0xAA]);

        let mut buf = [0xAAu8; 16];
        assert_eq!(
            av_get_sample_fmt_string(&mut buf, AV_SAMPLE_FMT_U8),
            b"u8        8 "
        );
        assert_eq!(&buf[12..], &[0, 0xAA, 0xAA, 0xAA]);

        let mut buf = [0xAAu8; 16];
        assert_eq!(
            av_get_sample_fmt_string(&mut buf, AV_SAMPLE_FMT_S16),
            b"s16      16 "
        );

        let mut buf = [0xAAu8; 16];
        assert_eq!(
            av_get_sample_fmt_string(&mut buf, AV_SAMPLE_FMT_DSD),
            b"dsd       8 "
        );

        let mut buf = [0xAAu8; 5];
        assert_eq!(
            av_get_sample_fmt_string(&mut buf, AV_SAMPLE_FMT_S16),
            b"s16 "
        );
        assert_eq!(buf, [b's', b'1', b'6', b' ', 0]);

        let mut buf = [0xAAu8; 1];
        assert_eq!(av_get_sample_fmt_string(&mut buf, AV_SAMPLE_FMT_S16), b"");
        assert_eq!(buf, [0]);

        let mut buf: [u8; 0] = [];
        assert_eq!(av_get_sample_fmt_string(&mut buf, AV_SAMPLE_FMT_S16), b"");

        // A format at or past AV_SAMPLE_FMT_NB leaves the buffer untouched.
        let mut buf = [0xAAu8; 4];
        assert_eq!(
            av_get_sample_fmt_string(&mut buf, AV_SAMPLE_FMT_NB),
            &[0xAA; 4]
        );
        assert_eq!(buf, [0xAA; 4]);
    }

    #[test]
    fn buffer_sizes_follow_the_default_and_given_alignments() {
        let size = |channels, samples, fmt, align| {
            let mut linesize = -1;
            let ret =
                av_samples_get_buffer_size(Some(&mut linesize), channels, samples, fmt, align);
            (ret, linesize)
        };

        assert_eq!(
            size(2, 1024, AV_SAMPLE_FMT_U8, 0),
            (2048, 2048),
            "default alignment rounds the sample count to 32"
        );
        assert_eq!(
            size(1, 33, AV_SAMPLE_FMT_U8, 0),
            (64, 64),
            "33 samples are rounded up to 64"
        );
        assert_eq!(
            size(2, 1000, AV_SAMPLE_FMT_U8, 32),
            (2016, 2016),
            "packed size is aligned as one line"
        );
        assert_eq!(
            size(2, 1000, AV_SAMPLE_FMT_S16P, 32),
            (4032, 2016),
            "planar lines are aligned individually"
        );
        assert_eq!(
            size(1, 1, AV_SAMPLE_FMT_U8, 3),
            (1, 1),
            "FFALIGN uses bit arithmetic, not a mathematical round-up"
        );
        assert_eq!(size(2, 2, AV_SAMPLE_FMT_U8, 3), (4, 4));

        assert_eq!(
            av_samples_get_buffer_size(None, 2, 1000, AV_SAMPLE_FMT_U8, 32),
            2016,
            "linesize is optional"
        );
    }

    #[test]
    fn buffer_size_validation_rejects_bad_parameters() {
        let error = |channels, samples, fmt, align| {
            let mut linesize = -1;
            let ret =
                av_samples_get_buffer_size(Some(&mut linesize), channels, samples, fmt, align);
            (ret, linesize)
        };

        for (channels, samples, fmt) in [
            (0, 10, AV_SAMPLE_FMT_U8),
            (-1, 10, AV_SAMPLE_FMT_U8),
            (1, 0, AV_SAMPLE_FMT_U8),
            (1, -1, AV_SAMPLE_FMT_U8),
            (1, 10, AV_SAMPLE_FMT_NONE),
            (1, 10, AV_SAMPLE_FMT_NB),
        ] {
            assert_eq!(
                error(channels, samples, fmt, 1),
                (AVERROR_EINVAL, -1),
                "{channels} channels, {samples} samples, format {fmt}"
            );
        }

        assert_eq!(
            error(1, i32::MAX - 30, AV_SAMPLE_FMT_U8, 0),
            (AVERROR_EINVAL, -1),
            "default alignment cannot add 31 samples"
        );
        assert_eq!(
            error(i32::MAX, 2, AV_SAMPLE_FMT_U8, 1),
            (AVERROR_EINVAL, -1),
            "channel/sample product overflows"
        );
        assert_eq!(
            error(2, i32::MAX / 2, AV_SAMPLE_FMT_U8, 32),
            (AVERROR_EINVAL, -1),
            "aligned product overflows"
        );
    }
}
