//! Option value parsing.
//!
//! Rust counterpart of the value setters in `libavutil/opt.c`: the
//! `AV_OPT_TYPE_FLAGS` branch of `set_string_number()` and
//! `av_opt_eval_flags()`, the other numeric kinds through
//! `set_string_number()`, and the string, binary, dictionary, boolean,
//! image-size, video-rate, color, duration, pixel-format and sample-format
//! setters. The duration setter follows `av_parse_time()` and is therefore
//! Windows-only. The channel-layout setter needs the channel-layout port; the
//! rest of the option system (the AVClass lookup tree, defaults, units,
//! dumping and copying) is not ported yet.
//!
//! For flags, a `+name` or `-name` token sets or clears that constant's bits,
//! a bare token replaces the value, and any operand may be an `av_expr`
//! expression over the unit's constants plus `default`, `max`, `min`, `none`
//! and `all`. A failing token leaves earlier tokens applied.
//!
//! Differences forced by the safe API: an option is a [`FlagsOption`] or
//! [`NumberOption`] value instead of an `AVOption` plus an `AVClass`, parsed
//! numbers are returned instead of written through a `void *` destination, and
//! diagnostics are returned instead of logged. The original's 64-entry
//! evaluator constant table limit is not reproduced.

use core::ffi::c_uint;

use crate::avstring::{av_match_name, cstr};
use crate::dict::{AVDictionary, av_dict_parse_string};
use crate::error::{AVERROR_EINVAL, AVERROR_ERANGE};
use crate::eval;
use crate::parseutils;
use crate::pixdesc;
use crate::pixfmt;
use crate::rational::{self, Rational};
use crate::samplefmt;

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

/// Parse one operand: a unit constant by exact name, or an expression over
/// the unit constants and the `default`, `max`, `min`, `none` and `all`
/// values.
fn eval_expression(
    expression: &[u8],
    constants: &[(&str, i64)],
    default: f64,
    min: f64,
    max: f64,
) -> Result<f64, i32> {
    if let Some((_, value)) = constants
        .iter()
        .find(|(name, _)| name.as_bytes() == expression)
    {
        return Ok(*value as f64);
    }

    let mut names = constants
        .iter()
        .map(|(name, _)| name.as_bytes())
        .collect::<Vec<_>>();
    let mut values = constants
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
    values.extend([default, max, min, 0.0, -1.0]);

    eval::av_expr_parse_and_eval(expression, &names, &values, &[], &[], &[], &[], &mut ())
}

/// Parse one flags operand.
fn eval_flags_number(option: &FlagsOption<'_>, expression: &[u8]) -> Result<f64, i32> {
    eval_expression(
        expression,
        option.constants,
        option.default as f64,
        option.min,
        option.max,
    )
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
        let bits = flags_bits(eval_flags_number(option, expression)?)?;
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

/// The `AV_OPT_TYPE_VIDEO_RATE` branch of `opt_set_elem()`: parse a video rate
/// abbreviation, ratio or expression, then range-check and store it through
/// `write_number()`.
pub fn set_video_rate(value: &[u8], min: f64, max: f64) -> Result<Rational, i32> {
    let rate = parseutils::av_parse_video_rate(value)?;
    let option = NumberOption {
        kind: NumberType::Rational,
        default: 0.0,
        min,
        max,
        constants: &[],
    };
    match write_number(&option, 1.0, rate.den, i64::from(rate.num))? {
        NumberValue::Rational(rate) => Ok(rate),
        _ => unreachable!(),
    }
}

/// The numeric `AV_OPT_TYPE_*` kinds handled by `set_string_number()`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumberType {
    Int,
    UInt,
    Int64,
    UInt64,
    Float,
    Double,
    Rational,
}

/// The data `set_string_number()` needs from an `AVOption` of numeric type.
///
/// `default`, `min` and `max` are the bounds exposed to operand expressions by
/// name; `default` is the AVOption default converted to double, as the
/// original's evaluator constant table does. `constants` are the
/// `AV_OPT_TYPE_CONST` entries of the option's unit, in table order.
#[derive(Clone, Copy)]
pub struct NumberOption<'a> {
    pub kind: NumberType,
    pub default: f64,
    pub min: f64,
    pub max: f64,
    pub constants: &'a [(&'a str, i64)],
}

/// A value stored by `set_string_number()`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NumberValue {
    Int(i32),
    UInt(u32),
    Int64(i64),
    UInt64(u64),
    Float(f32),
    Double(f64),
    Rational(Rational),
}

/// `double_to_rational()`: the nearest rational with at most 24 bits of
/// denominator, falling back to the full `int` range for values that need it.
fn double_to_rational(d: f64) -> Rational {
    let r = rational::d2q(d, 1 << 24);
    if (r.num == 0 || r.den == 0) && d != 0.0 {
        rational::d2q(d, i32::MAX)
    } else {
        r
    }
}

/// `write_number()`: range-check `num * intnum / den` and convert it to the
/// option's type.
fn write_number(
    option: &NumberOption<'_>,
    num: f64,
    den: i32,
    intnum: i64,
) -> Result<NumberValue, i32> {
    if den == 0
        || option.max * f64::from(den) < num * intnum as f64
        || option.min * f64::from(den) > num * intnum as f64
    {
        return Err(AVERROR_ERANGE);
    }

    let d = num / f64::from(den);
    let rounded = d.round_ties_even() as i64;
    const TWO_POW_63: f64 = 9_223_372_036_854_775_808.0;
    const TWO_POW_64: f64 = 18_446_744_073_709_551_616.0;

    Ok(match option.kind {
        NumberType::Int => NumberValue::Int(rounded.wrapping_mul(intnum) as i32),
        NumberType::UInt => NumberValue::UInt(rounded.wrapping_mul(intnum) as u32),
        NumberType::Int64 => NumberValue::Int64(if intnum == 1 && d == TWO_POW_63 {
            i64::MAX
        } else {
            rounded.wrapping_mul(intnum)
        }),
        NumberType::UInt64 => {
            if intnum == 1 && d == TWO_POW_64 {
                NumberValue::UInt64(u64::MAX)
            } else if d > TWO_POW_63 {
                let low = (d - TWO_POW_63).round_ties_even() as i64 as u64;
                NumberValue::UInt64(low.wrapping_add(1 << 63).wrapping_mul(intnum as u64))
            } else {
                NumberValue::UInt64((rounded as u64).wrapping_mul(intnum as u64))
            }
        }
        NumberType::Float => NumberValue::Float((num * intnum as f64 / f64::from(den)) as f32),
        NumberType::Double => NumberValue::Double(num * intnum as f64 / f64::from(den)),
        NumberType::Rational => {
            if num as i32 as f64 == num {
                NumberValue::Rational(rational::make_q((num * intnum as f64) as i32, den))
            } else {
                NumberValue::Rational(double_to_rational(num * intnum as f64 / f64::from(den)))
            }
        }
    })
}

/// The whitespace `isspace()`/`strtol()` skip, stopping at a NUL byte.
fn skip_isspace(value: &[u8], mut index: usize) -> usize {
    while value
        .get(index)
        .is_some_and(|byte| matches!(byte, b' ' | b'\t' | b'\n' | b'\x0b' | b'\x0c' | b'\r'))
    {
        index += 1;
    }
    index
}

/// `set_decimal_integer()`: the exact-decimal shortcut for 64-bit options.
///
/// Returns the bits the original stores (`-u` wraps), or `None` when the value
/// is not a bare decimal integer within the option bounds.
fn set_decimal_integer(option: &NumberOption<'_>, value: &[u8]) -> Option<u64> {
    let mut index = skip_isspace(value, 0);
    let negative = value.get(index) == Some(&b'-');
    if matches!(value.get(index), Some(b'+' | b'-')) {
        index += 1;
    }
    if !value.get(index).is_some_and(u8::is_ascii_digit)
        || (negative && option.kind == NumberType::UInt64)
    {
        return None;
    }

    let mut magnitude: u64 = 0;
    while let Some(digit) = value.get(index).filter(|byte| byte.is_ascii_digit()) {
        magnitude = magnitude
            .checked_mul(10)?
            .checked_add(u64::from(digit - b'0'))?;
        index += 1;
    }

    index = skip_isspace(value, index);
    if index != value.len()
        || (option.kind == NumberType::Int64 && magnitude > i64::MAX as u64 + u64::from(negative))
    {
        return None;
    }

    const TWO_POW_64: f64 = 18_446_744_073_709_551_616.0;
    let (min, max) = if negative {
        (-option.max, -option.min)
    } else {
        (option.min, option.max)
    };
    if (min > 0.0 && (min >= TWO_POW_64 || magnitude < min.ceil() as u64))
        || max < 0.0
        || (max < TWO_POW_64 && magnitude > max as u64)
    {
        return None;
    }

    Some(if negative {
        magnitude.wrapping_neg()
    } else {
        magnitude
    })
}

/// One signed decimal integer, as `sscanf("%d")` consumes it.
fn scan_decimal(value: &[u8], index: &mut usize) -> Option<i64> {
    let start = *index;
    *index = skip_isspace(value, *index);
    let negative = value.get(*index) == Some(&b'-');
    if matches!(value.get(*index), Some(b'+' | b'-')) {
        *index += 1;
    }
    let digits = *index;
    let mut magnitude: u64 = 0;
    while let Some(digit) = value.get(*index).filter(|byte| byte.is_ascii_digit()) {
        magnitude = magnitude
            .saturating_mul(10)
            .saturating_add(u64::from(digit - b'0'));
        *index += 1;
    }
    if *index == digits {
        *index = start;
        return None;
    }
    Some(if negative {
        (magnitude as i64).wrapping_neg()
    } else {
        magnitude as i64
    })
}

/// The `%d%*1[:/]%d%c` test `set_string_number()` uses for rationals: two
/// integers separated by one `:` or `/`, with nothing after them.
fn parse_rational_pair(value: &[u8]) -> Option<(i32, i32)> {
    let mut index = 0;
    let num = scan_decimal(value, &mut index)? as i32;
    if !matches!(value.get(index), Some(b':' | b'/')) {
        return None;
    }
    index += 1;
    let den = scan_decimal(value, &mut index)? as i32;
    (index == value.len()).then_some((num, den))
}

/// `set_string_number()`: parse and store a numeric option value.
///
/// Rational options first accept a plain `int:int` or `int/int`; the value is
/// otherwise evaluated as an expression over the unit constants and
/// `default`, `max`, `min`, `none` and `all`, with a bare-decimal shortcut for
/// the 64-bit integer types.
pub fn set_string_number(option: &NumberOption<'_>, value: &[u8]) -> Result<NumberValue, i32> {
    let value = cstr(value);

    if option.kind == NumberType::Rational
        && let Some((num, den)) = parse_rational_pair(value)
        && let Ok(number) = write_number(option, 1.0, den, i64::from(num))
    {
        return Ok(number);
    }

    if let Some((_, constant)) = option
        .constants
        .iter()
        .find(|(name, _)| name.as_bytes() == value)
    {
        return write_number(option, *constant as f64, 1, 1);
    }

    if matches!(option.kind, NumberType::Int64 | NumberType::UInt64)
        && let Some(bits) = set_decimal_integer(option, value)
    {
        return Ok(if option.kind == NumberType::Int64 {
            NumberValue::Int64(bits as i64)
        } else {
            NumberValue::UInt64(bits)
        });
    }

    let number = eval_expression(
        value,
        option.constants,
        option.default,
        option.min,
        option.max,
    )?;
    write_number(option, number, 1, 1)
}

/// `set_string_bool()`: `auto` is -1, the two name lists are 1 and 0, and
/// anything else must be a complete base-10 integer within `[min, max]`.
/// A null value leaves the destination unchanged, so it returns `None`.
pub fn set_string_bool(value: Option<&[u8]>, min: f64, max: f64) -> Result<Option<i32>, i32> {
    let Some(value) = value else {
        return Ok(None);
    };
    let value = cstr(value);
    let boolean = if value == b"auto" {
        -1
    } else if av_match_name(value, b"true,y,yes,enable,enabled,on") {
        1
    } else if av_match_name(value, b"false,n,no,disable,disabled,off") {
        0
    } else {
        parse_strtol(value).ok_or(AVERROR_EINVAL)? as i32
    };

    if f64::from(boolean) < min || f64::from(boolean) > max {
        return Err(AVERROR_EINVAL);
    }
    Ok(Some(boolean))
}

/// `strtol(value, &end, 10)` requiring the whole string to be consumed.
fn parse_strtol(value: &[u8]) -> Option<i64> {
    let mut index = skip_isspace(value, 0);
    // With no conversion `strtol()` leaves the end pointer at the input, so
    // only the empty string satisfies the whole-string check as zero.
    if index == value.len() {
        return value.is_empty().then_some(0);
    }
    let negative = value.get(index) == Some(&b'-');
    if matches!(value.get(index), Some(b'+' | b'-')) {
        index += 1;
    }
    let digits = index;
    let mut magnitude: u64 = 0;
    while let Some(digit) = value.get(index).filter(|byte| byte.is_ascii_digit()) {
        magnitude = magnitude
            .saturating_mul(10)
            .saturating_add(u64::from(digit - b'0'));
        index += 1;
    }
    if index == digits || index != value.len() {
        return None;
    }
    Some(if negative {
        if magnitude >= 1 << 63 {
            i64::MIN
        } else {
            -(magnitude as i64)
        }
    } else if magnitude > i64::MAX as u64 {
        i64::MAX
    } else {
        magnitude as i64
    })
}

/// `set_string()`: null clears the destination, otherwise the value is
/// duplicated.
#[must_use]
pub fn set_string(value: Option<&[u8]>) -> Option<Vec<u8>> {
    value.map(|value| cstr(value).to_vec())
}

/// `set_string_binary()`: decode an even-length hex string; null and the empty
/// string clear the destination.
pub fn set_string_binary(value: Option<&[u8]>) -> Result<Option<Vec<u8>>, i32> {
    let Some(value) = value else {
        return Ok(None);
    };
    let value = cstr(value);
    if value.is_empty() {
        return Ok(None);
    }
    if !value.len().is_multiple_of(2) {
        return Err(AVERROR_EINVAL);
    }

    let mut bytes = Vec::with_capacity(value.len() / 2);
    for pair in value.chunks(2) {
        let high = hex_digit(pair[0]).ok_or(AVERROR_EINVAL)?;
        let low = hex_digit(pair[1]).ok_or(AVERROR_EINVAL)?;
        bytes.push(high << 4 | low);
    }
    Ok(Some(bytes))
}

/// `set_string_dict()`: parse `key=value:key=value` pairs into a fresh
/// dictionary. A null value selects an empty dictionary; a parse failure
/// discards the entries parsed so far.
pub fn set_string_dict(value: Option<&[u8]>) -> Result<AVDictionary, i32> {
    let mut dictionary = AVDictionary::default();
    if let Some(value) = value {
        let ret = av_dict_parse_string(&mut dictionary, value, b"=", b":", 0);
        if ret < 0 {
            return Err(ret);
        }
    }
    Ok(dictionary)
}

/// `strtol(value, &tail, 0)` as the recorded 32-bit-`long` target implements
/// it, returning the value and the unconsumed suffix.
///
/// A string with no digits reports the whole input as the suffix, as C's
/// `endptr` does; overflow clamps to `LONG_MIN`/`LONG_MAX`.
fn parse_strtol_base0(input: &[u8]) -> (i32, &[u8]) {
    let mut index = skip_isspace(input, 0);
    let negative = input.get(index) == Some(&b'-');
    if matches!(input.get(index), Some(b'+' | b'-')) {
        index += 1;
    }

    let (base, mut cursor) = if input.get(index) == Some(&b'0') {
        if matches!(input.get(index + 1), Some(b'x' | b'X'))
            && input.get(index + 2).is_some_and(u8::is_ascii_hexdigit)
        {
            (16, index + 2)
        } else {
            (8, index)
        }
    } else {
        (10, index)
    };
    let digits = cursor;

    let mut magnitude = 0u64;
    while let Some(byte) = input.get(cursor) {
        let digit = match byte {
            b'0'..=b'9' => u32::from(byte - b'0'),
            b'a'..=b'f' => u32::from(byte - b'a') + 10,
            b'A'..=b'F' => u32::from(byte - b'A') + 10,
            _ => break,
        };
        if digit >= base {
            break;
        }
        magnitude = magnitude
            .saturating_mul(u64::from(base))
            .saturating_add(u64::from(digit));
        cursor += 1;
    }
    if cursor == digits {
        return (0, input);
    }

    let number = if negative {
        if magnitude >= 1 << 31 {
            i32::MIN
        } else {
            -(magnitude as i32)
        }
    } else if magnitude > i32::MAX as u64 {
        i32::MAX
    } else {
        magnitude as i32
    };
    (number, &input[cursor..])
}

/// `set_string_fmt()`: resolve a pixel or sample format name, alias or number
/// and check it against the option's bounds.
///
/// Null and `none` select `-1`; an unrecognized format falls back to
/// `strtol(value, &tail, 0)`, so an empty value becomes format 0. The bounds
/// are clamped to `-1..format_count - 1`, and an option with `min == max == 0`
/// accepts the whole range for compatibility with old callers.
fn set_string_fmt(
    value: Option<&[u8]>,
    min: f64,
    max: f64,
    format_count: i32,
    get_fmt: fn(&[u8]) -> i32,
) -> Result<i32, i32> {
    let format = match value {
        None => -1,
        Some(value) => {
            let value = cstr(value);
            if value == b"none" {
                -1
            } else {
                let format = get_fmt(value);
                if format != -1 {
                    format
                } else {
                    let (number, tail) = parse_strtol_base0(value);
                    if !tail.is_empty() || !(0..format_count).contains(&number) {
                        return Err(AVERROR_EINVAL);
                    }
                    number
                }
            }
        }
    };

    let mut min = min.max(-1.0) as i32;
    let mut max = max.min(f64::from(format_count - 1)) as i32;
    if min == 0 && max == 0 {
        min = -1;
        max = format_count - 1;
    }
    if format < min || format > max {
        return Err(AVERROR_ERANGE);
    }
    Ok(format)
}

/// The `AV_OPT_TYPE_PIXEL_FMT` branch of `opt_set_elem()`: resolve a pixel
/// format by name, alias or number and return it.
pub fn set_string_pixel_fmt(value: Option<&[u8]>, min: f64, max: f64) -> Result<i32, i32> {
    set_string_fmt(
        value,
        min,
        max,
        pixfmt::AV_PIX_FMT_NB,
        pixdesc::av_get_pix_fmt,
    )
}

/// The `AV_OPT_TYPE_SAMPLE_FMT` branch of `opt_set_elem()`: resolve a sample
/// format by name or number and return it.
pub fn set_string_sample_fmt(value: Option<&[u8]>, min: f64, max: f64) -> Result<i32, i32> {
    set_string_fmt(
        value,
        min,
        max,
        samplefmt::AV_SAMPLE_FMT_NB,
        samplefmt::av_get_sample_fmt,
    )
}

/// One hexadecimal digit, as `hexchar2int()`.
fn hex_digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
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
            set_video_rate(b"ntsc", 0.0, i32::MAX as f64),
            Ok(crate::rational::make_q(30000, 1001))
        );
        assert_eq!(
            set_video_rate(b"30000/1001", 0.0, i32::MAX as f64),
            Ok(crate::rational::make_q(30000, 1001))
        );
        assert_eq!(set_video_rate(b"25", 30.0, 60.0), Err(AVERROR_ERANGE));
        assert_eq!(
            set_video_rate(b"50", 30.0, 60.0),
            Ok(crate::rational::make_q(50, 1))
        );
        assert_eq!(
            set_video_rate(b"bad", 0.0, i32::MAX as f64),
            Err(AVERROR_EINVAL)
        );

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

    #[test]
    fn boolean_and_string_setters_match_the_original() {
        assert_eq!(set_string_bool(Some(b"auto"), -1.0, 1.0), Ok(Some(-1)));
        assert_eq!(set_string_bool(Some(b"yes"), -1.0, 1.0), Ok(Some(1)));
        assert_eq!(set_string_bool(Some(b"off"), -1.0, 1.0), Ok(Some(0)));
        assert_eq!(set_string_bool(Some(b" 1"), -1.0, 1.0), Ok(Some(1)));
        assert_eq!(set_string_bool(Some(b"2"), -1.0, 1.0), Err(AVERROR_EINVAL));
        assert_eq!(set_string_bool(Some(b"1x"), -1.0, 1.0), Err(AVERROR_EINVAL));
        assert_eq!(set_string_bool(Some(b""), -1.0, 1.0), Ok(Some(0)));
        assert_eq!(set_string_bool(Some(b" "), -1.0, 1.0), Err(AVERROR_EINVAL));
        assert_eq!(set_string_bool(None, -1.0, 1.0), Ok(None));

        assert_eq!(set_string(Some(b"hello")), Some(b"hello".to_vec()));
        assert_eq!(set_string(Some(b"")), Some(Vec::new()));
        assert_eq!(set_string(Some(b"a\0b")), Some(b"a".to_vec()));
        assert_eq!(set_string(None), None);

        assert_eq!(
            set_string_binary(Some(b"00FF10")),
            Ok(Some(vec![0x00, 0xff, 0x10]))
        );
        assert_eq!(set_string_binary(Some(b"")), Ok(None));
        assert_eq!(set_string_binary(None), Ok(None));
        assert_eq!(set_string_binary(Some(b"0")), Err(AVERROR_EINVAL));
        assert_eq!(set_string_binary(Some(b"0g")), Err(AVERROR_EINVAL));

        let dictionary = set_string_dict(Some(b"a=1:b=2")).unwrap();
        assert_eq!(dictionary.count(), 2);
        assert_eq!(dictionary.entries()[0].key.as_slice(), b"a");
        assert_eq!(dictionary.entries()[0].value.as_slice(), b"1");
        assert_eq!(dictionary.entries()[1].key.as_slice(), b"b");
        assert_eq!(dictionary.entries()[1].value.as_slice(), b"2");
        assert_eq!(set_string_dict(None).unwrap().count(), 0);
        assert!(set_string_dict(Some(b"a=1:")).is_ok());
        assert_eq!(set_string_dict(Some(b"a=1:b")).unwrap_err(), AVERROR_EINVAL);
        assert_eq!(set_string_dict(Some(b"a")).unwrap_err(), AVERROR_EINVAL);
        assert_eq!(set_string_dict(Some(b":a=1")).unwrap().count(), 1);
    }

    #[test]
    fn format_setters_use_names_numbers_and_bounds() {
        assert_eq!(set_string_pixel_fmt(Some(b"yuv420p"), -1.0, 269.0), Ok(0));
        assert_eq!(set_string_pixel_fmt(Some(b"rgb32"), -1.0, 269.0), Ok(28));
        assert_eq!(
            set_string_pixel_fmt(Some(b"yuv420p10"), -1.0, 269.0),
            Ok(62)
        );
        assert_eq!(set_string_pixel_fmt(Some(b"none"), -1.0, 269.0), Ok(-1));
        assert_eq!(set_string_pixel_fmt(None, -1.0, 269.0), Ok(-1));
        assert_eq!(set_string_pixel_fmt(Some(b""), -1.0, 269.0), Ok(0));
        assert_eq!(set_string_pixel_fmt(Some(b"0x10"), -1.0, 269.0), Ok(16));
        assert_eq!(set_string_pixel_fmt(Some(b"010"), -1.0, 269.0), Ok(8));
        assert_eq!(
            set_string_pixel_fmt(Some(b"270"), -1.0, 269.0),
            Err(AVERROR_EINVAL)
        );
        assert_eq!(
            set_string_pixel_fmt(Some(b"-1"), -1.0, 269.0),
            Err(AVERROR_EINVAL)
        );
        assert_eq!(
            set_string_pixel_fmt(Some(b"8 "), -1.0, 269.0),
            Err(AVERROR_EINVAL)
        );
        assert_eq!(
            set_string_pixel_fmt(Some(b"yuv420p"), 2.0, 3.0),
            Err(AVERROR_ERANGE)
        );
        assert_eq!(
            set_string_pixel_fmt(Some(b"none"), 2.0, 3.0),
            Err(AVERROR_ERANGE)
        );
        // min == max == 0 is widened to the full format range.
        assert_eq!(set_string_pixel_fmt(Some(b"none"), 0.0, 0.0), Ok(-1));
        assert_eq!(set_string_pixel_fmt(Some(b"269"), 0.0, 0.0), Ok(269));

        assert_eq!(set_string_sample_fmt(Some(b"fltp"), -1.0, 12.0), Ok(8));
        assert_eq!(set_string_sample_fmt(Some(b"dsd"), -1.0, 12.0), Ok(12));
        assert_eq!(set_string_sample_fmt(Some(b"none"), -1.0, 12.0), Ok(-1));
        assert_eq!(
            set_string_sample_fmt(Some(b"13"), -1.0, 12.0),
            Err(AVERROR_EINVAL)
        );
        assert_eq!(
            set_string_sample_fmt(Some(b"u8"), 1.0, 12.0),
            Err(AVERROR_ERANGE)
        );
        assert_eq!(set_string_sample_fmt(Some(b"12"), 0.0, 0.0), Ok(12));
    }

    #[test]
    fn numeric_setters_follow_the_option_types() {
        const OPTION: NumberOption<'static> = NumberOption {
            kind: NumberType::Int,
            default: 7.0,
            min: -100.0,
            max: 100.0,
            constants: &[("one", 1), ("two", 2)],
        };

        assert_eq!(set_string_number(&OPTION, b"5"), Ok(NumberValue::Int(5)));
        assert_eq!(
            set_string_number(&OPTION, b"one+two*3"),
            Ok(NumberValue::Int(7))
        );
        assert_eq!(
            set_string_number(&OPTION, b"default+1"),
            Ok(NumberValue::Int(8))
        );
        assert_eq!(set_string_number(&OPTION, b"5.5"), Ok(NumberValue::Int(6)));
        assert_eq!(set_string_number(&OPTION, b"4.5"), Ok(NumberValue::Int(4)));
        assert_eq!(set_string_number(&OPTION, b"101"), Err(AVERROR_ERANGE));
        assert_eq!(set_string_number(&OPTION, b"bogus"), Err(AVERROR_EINVAL));

        const WIDE64: NumberOption<'static> = NumberOption {
            kind: NumberType::Int64,
            default: 0.0,
            min: i64::MIN as f64,
            max: i64::MAX as f64,
            constants: &[],
        };
        assert_eq!(
            set_string_number(&WIDE64, b"9223372036854775807"),
            Ok(NumberValue::Int64(i64::MAX))
        );
        assert_eq!(
            set_string_number(&WIDE64, b"9223372036854775808"),
            Ok(NumberValue::Int64(i64::MAX))
        );
        assert_eq!(
            set_string_number(&WIDE64, b"-9223372036854775808"),
            Ok(NumberValue::Int64(i64::MIN))
        );

        const WIDEU64: NumberOption<'static> = NumberOption {
            kind: NumberType::UInt64,
            default: 0.0,
            min: 0.0,
            max: u64::MAX as f64,
            constants: &[],
        };
        assert_eq!(
            set_string_number(&WIDEU64, b"18446744073709551615"),
            Ok(NumberValue::UInt64(u64::MAX))
        );

        const RATIONAL: NumberOption<'static> = NumberOption {
            kind: NumberType::Rational,
            default: 0.0,
            min: -100.0,
            max: 100.0,
            constants: &[],
        };
        assert_eq!(
            set_string_number(&RATIONAL, b"1/3"),
            Ok(NumberValue::Rational(crate::rational::make_q(1, 3)))
        );
        assert_eq!(
            set_string_number(&RATIONAL, b"2/4"),
            Ok(NumberValue::Rational(crate::rational::make_q(2, 4)))
        );
        assert_eq!(
            set_string_number(&RATIONAL, b"0.5"),
            Ok(NumberValue::Rational(crate::rational::make_q(1, 2)))
        );

        const FLOAT: NumberOption<'static> = NumberOption {
            kind: NumberType::Float,
            default: 0.0,
            min: -10.0,
            max: 10.0,
            constants: &[],
        };
        assert_eq!(
            set_string_number(&FLOAT, b"1.25"),
            Ok(NumberValue::Float(1.25))
        );
        assert_eq!(set_string_number(&FLOAT, b"11"), Err(AVERROR_ERANGE));
    }
}
