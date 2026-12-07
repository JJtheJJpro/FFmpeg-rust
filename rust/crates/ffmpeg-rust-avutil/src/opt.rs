//! Option value parsing.
//!
//! Rust counterpart of the flags path through `set_string_number()` /
//! `av_opt_eval_flags()`, plus the image-size, video-rate, color and duration
//! setters in `libavutil/opt.c`. The duration setter follows `av_parse_time()`
//! and is therefore Windows-only. The rest of the option system (the AVClass
//! lookup tree, other types, defaults, units, dumping and copying) is not
//! ported yet.
//!
//! The behavior follows the original: a `+name` or `-name` token sets or
//! clears that constant's bits, a bare token replaces the value, and any
//! operand may be an `av_expr` expression over the unit's constants plus
//! `default`, `max`, `min`, `none` and `all`. A failing token leaves earlier
//! tokens applied.
//!
//! Differences forced by the safe API: the option is a [`FlagsOption`] value
//! instead of an `AVOption` plus an `AVClass`, the current flags are an
//! in/out parameter instead of a `void *` destination, and diagnostics are
//! returned instead of logged. The original's 64-entry evaluator constant
//! table limit is not reproduced.

use core::ffi::c_uint;

use crate::avstring::cstr;
use crate::error::AVERROR_ERANGE;
use crate::eval;
use crate::parseutils;
use crate::rational::Rational;

/// The `AV_OPT_TYPE_FLAGS` data `av_opt_eval_flags()` needs.
///
/// `constants` are the `AV_OPT_TYPE_CONST` entries of the option's unit, in
/// table order. `default` is the option's `.default_val.i64`; `min` and `max`
/// are its bounds, exposed to operand expressions by name.
#[derive(Clone, Copy)]
pub struct FlagsOption<'a> {
    pub default: i64,
    pub min: f64,
    pub max: f64,
    pub constants: &'a [(&'a str, i64)],
}

/// `write_number()` for `AV_OPT_TYPE_FLAGS`: the value must be `-1` through
/// `0xFFFFFFFF` and carry no more than a 1/256 fractional part, then it is
/// stored as 32 bits.
fn flags_bits(value: f64) -> Result<c_uint, i32> {
    if value < -1.5 || value > c_uint::MAX as f64 + 0.5 {
        return Err(AVERROR_ERANGE);
    }
    if (value * 256.0).round_ties_even() as i64 & 255 != 0 {
        return Err(AVERROR_ERANGE);
    }
    Ok(value.round_ties_even() as i64 as c_uint)
}

/// Parse one operand: a unit constant by exact name, or an expression.
fn eval_number(option: &FlagsOption<'_>, expression: &[u8]) -> Result<f64, i32> {
    if let Some((_, value)) = option
        .constants
        .iter()
        .find(|(name, _)| name.as_bytes() == expression)
    {
        return Ok(*value as f64);
    }

    let mut names = option
        .constants
        .iter()
        .map(|(name, _)| name.as_bytes())
        .collect::<Vec<_>>();
    let mut values = option
        .constants
        .iter()
        .map(|(_, value)| *value as f64)
        .collect::<Vec<_>>();
    names.extend([
        b"default".as_slice(),
        b"max".as_slice(),
        b"min".as_slice(),
        b"none".as_slice(),
        b"all".as_slice(),
    ]);
    values.extend([option.default as f64, option.max, option.min, 0.0, -1.0]);

    eval::av_expr_parse_and_eval(expression, &names, &values, &[], &[], &[], &[], &mut ())
}

/// `av_opt_eval_flags()`: parse `value` and write the resulting flags.
///
/// Returns `AVERROR(EINVAL)` for an unknown constant or malformed expression
/// and `AVERROR(ERANGE)` for a value that is not a valid set of 32-bit flags.
/// Tokens before a failing one stay applied, as in the original.
pub fn eval_flags(option: &FlagsOption<'_>, value: &[u8], flags: &mut c_uint) -> Result<(), i32> {
    let value = cstr(value);
    let mut rest = value;

    loop {
        let (command, after) = match rest.first() {
            Some(b'+') => (Some(b'+'), &rest[1..]),
            Some(b'-') => (Some(b'-'), &rest[1..]),
            _ => (None, rest),
        };
        // `set_string_number()` splits at the next sign into a 255-byte buffer.
        let length = after
            .iter()
            .take(255)
            .position(|byte| matches!(byte, b'+' | b'-'))
            .unwrap_or_else(|| after.len().min(255));
        let expression = if length > 0 { &after[..length] } else { after };
        let bits = flags_bits(eval_number(option, expression)?)?;
        *flags = match command {
            Some(b'+') => *flags | bits,
            Some(b'-') => *flags & !bits,
            _ => bits,
        };

        rest = &after[length..];
        if length == 0 || rest.is_empty() {
            return Ok(());
        }
    }
}

/// `set_string_image_size()`: `none` (or a null value) clears the size,
/// otherwise the value is parsed with `av_parse_video_size()`.
pub fn set_string_image_size(value: Option<&[u8]>) -> Result<[i32; 2], i32> {
    let Some(value) = value else {
        return Ok([0, 0]);
    };
    let value = cstr(value);
    if value == b"none" {
        return Ok([0, 0]);
    }
    let (width, height) = parseutils::av_parse_video_size(value)?;
    Ok([width, height])
}

/// `set_string_video_rate()`: parse a video rate abbreviation, ratio or
/// expression with `av_parse_video_rate()`.
pub fn set_string_video_rate(value: &[u8]) -> Result<Rational, i32> {
    parseutils::av_parse_video_rate(value)
}

/// The `AV_OPT_TYPE_DURATION` branch of `opt_set_elem()`.
///
/// A null value selects zero; otherwise `av_parse_time()` parses a duration
/// into microseconds. `min` and `max` are the AVOption's bounds and are
/// compared as doubles, as in the original.
#[cfg(windows)]
pub fn set_string_duration(value: Option<&[u8]>, min: f64, max: f64) -> Result<i64, i32> {
    let microseconds = match value {
        None => 0,
        Some(value) => parseutils::av_parse_time(value, true)?,
    };
    if (microseconds as f64) < min || (microseconds as f64) > max {
        return Err(AVERROR_ERANGE);
    }
    Ok(microseconds)
}

/// `set_string_color()`: parse a color with `av_parse_color()` into RGBA.
///
/// A null value leaves the destination unchanged, as in the original, so it
/// returns `None`.
pub fn set_string_color(value: Option<&[u8]>) -> Result<Option<[u8; 4]>, i32> {
    match value {
        None => Ok(None),
        Some(value) => parseutils::av_parse_color(value, -1).map(Some),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::AVERROR_EINVAL;

    const OPTION: FlagsOption<'static> = FlagsOption {
        default: 0,
        min: i64::MIN as f64,
        max: i64::MAX as f64,
        constants: &[("a", 1), ("b", 2), ("3d", 4)],
    };

    fn parse(value: &str) -> Result<c_uint, i32> {
        let mut flags = 0;
        eval_flags(&OPTION, value.as_bytes(), &mut flags)?;
        Ok(flags)
    }

    #[test]
    fn names_updates_and_expressions_match_the_original() {
        assert_eq!(parse("a+b"), Ok(3));
        assert_eq!(parse("a-b"), Ok(1));
        assert_eq!(parse("a*3"), Ok(3));
        assert_eq!(parse("a*4+b"), Ok(6));
        assert_eq!(parse("2^4"), Ok(16));
        assert_eq!(parse("3d"), Ok(4));
        assert_eq!(parse("all"), Ok(c_uint::MAX));
        assert_eq!(parse("default+a"), Ok(1));
        assert_eq!(parse("none+a"), Ok(1));
    }

    #[test]
    fn plus_and_minus_operands_are_validated_like_plain_values() {
        assert_eq!(parse("+2"), Ok(2));
        assert_eq!(parse("7-2"), Ok(5));
        assert_eq!(parse("+1.5"), Err(AVERROR_ERANGE));
        assert_eq!(parse("7-1.5"), Err(AVERROR_ERANGE));
        assert_eq!(parse("1.5"), Err(AVERROR_ERANGE));
        assert_eq!(parse("a*4294967296"), Err(AVERROR_ERANGE));
    }

    #[test]
    fn errors_leave_earlier_tokens_applied() {
        let mut flags = 0;
        assert_eq!(
            eval_flags(&OPTION, b"a+bogus", &mut flags),
            Err(AVERROR_EINVAL)
        );
        assert_eq!(flags, 1);
        // The whole token is not the "3d" constant, so it evaluates as 3d
        // (deci) times 2 and fails the fractional-flag check.
        assert_eq!(
            eval_flags(&OPTION, b"3d*2", &mut flags),
            Err(AVERROR_ERANGE)
        );
        assert_eq!(flags, 1);
        assert_eq!(eval_flags(&OPTION, b"max", &mut flags), Err(AVERROR_ERANGE));
        assert_eq!(eval_flags(&OPTION, b"a+", &mut flags), Err(AVERROR_EINVAL));
    }

    #[test]
    fn string_setters_use_the_parseutils_parsers() {
        assert_eq!(set_string_image_size(Some(b"vga")), Ok([640, 480]));
        assert_eq!(set_string_image_size(Some(b"1920x1080")), Ok([1920, 1080]));
        assert_eq!(set_string_image_size(Some(b"none")), Ok([0, 0]));
        assert_eq!(set_string_image_size(None), Ok([0, 0]));
        assert_eq!(set_string_image_size(Some(b"bad")), Err(AVERROR_EINVAL));

        assert_eq!(
            set_string_video_rate(b"ntsc"),
            Ok(crate::rational::make_q(30000, 1001))
        );
        assert_eq!(
            set_string_video_rate(b"30000/1001"),
            Ok(crate::rational::make_q(30000, 1001))
        );
        assert_eq!(set_string_video_rate(b"bad"), Err(AVERROR_EINVAL));

        assert_eq!(
            set_string_color(Some(b"#10203080")),
            Ok(Some([0x10, 0x20, 0x30, 0x80]))
        );
        assert_eq!(set_string_color(None), Ok(None));
        assert_eq!(set_string_color(Some(b"bad")), Err(AVERROR_EINVAL));
    }

    #[cfg(windows)]
    #[test]
    fn duration_setter_uses_the_parsed_microseconds_and_bounds() {
        assert_eq!(
            set_string_duration(Some(b"1.5"), -10_000_000.0, 10_000_000.0),
            Ok(1_500_000)
        );
        assert_eq!(
            set_string_duration(Some(b"1:2:3.5"), i64::MIN as f64, i64::MAX as f64),
            Ok(3_723_500_000)
        );
        assert_eq!(set_string_duration(None, 0.0, 0.0), Ok(0));
        assert_eq!(
            set_string_duration(Some(b"11"), -10_000_000.0, 10_000_000.0),
            Err(AVERROR_ERANGE)
        );
        assert_eq!(
            set_string_duration(Some(b"bad"), -10_000_000.0, 10_000_000.0),
            Err(AVERROR_EINVAL)
        );
    }

    #[test]
    fn empty_token_after_a_sign_finishes_the_parse() {
        let mut flags = 0;
        assert_eq!(eval_flags(&OPTION, b"a++b", &mut flags), Ok(()));
        assert_eq!(flags, 3);
    }
}
