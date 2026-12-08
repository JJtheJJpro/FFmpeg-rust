//! Option value parsing and the `AVClass` option machinery.
//!
//! Rust counterpart of `libavutil/opt.c`: the `AV_OPT_TYPE_FLAGS` branch of
//! `set_string_number()` and `av_opt_eval_flags()`, the other numeric kinds
//! through `set_string_number()`, the string, binary, dictionary, boolean,
//! image-size, video-rate, color, duration, pixel-format, sample-format and
//! channel-layout setters, the typed `av_opt_set_*`/`av_opt_get_*` helpers, and
//! the safe `AVClass`/`AVOption` tables with lookup, children, defaults,
//! set/get, copying, flag checks, dictionaries, `av_opt_show2`,
//! `av_opt_serialize` and the `AVOptionRange(s)` query API. The duration setter
//! follows `av_parse_time()` and is therefore Windows-only. `av_opt_show2`
//! returns its listing instead of logging it and uses the class's
//! `query_ranges` callback or the default.
//!
//! For flags, a `+name` or `-name` token sets or clears that constant's bits,
//! a bare token replaces the value, and any operand may be an `av_expr`
//! expression over the unit's constants plus `default`, `max`, `min`, `none`
//! and `all`. A failing token leaves earlier tokens applied.
//!
//! Differences forced by the safe API: option tables use slot indices instead
//! of C byte offsets, values are typed variants instead of writes through a
//! `void *` destination, child objects live on [`OptObject`] instead of behind
//! `AVClass` callbacks, and diagnostics are returned instead of logged. The
//! original's 64-entry evaluator constant table limit is not reproduced.

use core::ffi::c_uint;

use crate::avstring::{AV_ESCAPE_MODE_BACKSLASH, av_match_name, cstr};
use crate::bprint::{
    AV_BPRINT_SIZE_UNLIMITED, AVBPrint, av_bprint_append_data, av_bprint_escape,
    av_bprint_finalize, av_bprint_init,
};
use crate::channel_layout::AVChannelLayout;
use crate::dict::{AV_DICT_MULTIKEY, AVDictionary, av_dict_parse_string};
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

/// `write_number()` for a typed setter: range-check and convert the value to
/// the option's stored variant, following the original's per-type switch.
fn write_option_number(
    kind: OptionType,
    min: f64,
    max: f64,
    num: f64,
    den: i32,
    intnum: i64,
) -> Result<OptValue, i32> {
    if kind != OptionType::Flags
        && (den == 0
            || max * f64::from(den) < num * intnum as f64
            || min * f64::from(den) > num * intnum as f64)
    {
        return Err(AVERROR_ERANGE);
    }
    if kind == OptionType::Flags {
        return flags_bits(num * intnum as f64 / f64::from(den)).map(OptValue::Flags);
    }

    let d = num / f64::from(den);
    let rounded = d.round_ties_even() as i64;
    const TWO_POW_63: f64 = 9_223_372_036_854_775_808.0;
    const TWO_POW_64: f64 = 18_446_744_073_709_551_616.0;

    Ok(match kind {
        OptionType::PixelFmt => OptValue::PixelFmt(rounded.wrapping_mul(intnum) as i32),
        OptionType::SampleFmt => OptValue::SampleFmt(rounded.wrapping_mul(intnum) as i32),
        OptionType::Bool => OptValue::Bool(rounded.wrapping_mul(intnum) as i32),
        OptionType::Int => OptValue::Int(rounded.wrapping_mul(intnum) as i32),
        OptionType::UInt => OptValue::UInt(rounded.wrapping_mul(intnum) as u32),
        OptionType::Duration => OptValue::Duration(if intnum == 1 && d == TWO_POW_63 {
            i64::MAX
        } else {
            rounded.wrapping_mul(intnum)
        }),
        OptionType::Int64 => OptValue::Int64(if intnum == 1 && d == TWO_POW_63 {
            i64::MAX
        } else {
            rounded.wrapping_mul(intnum)
        }),
        OptionType::UInt64 => {
            if intnum == 1 && d == TWO_POW_64 {
                OptValue::UInt64(u64::MAX)
            } else if d > TWO_POW_63 {
                let low = (d - TWO_POW_63).round_ties_even() as i64 as u64;
                OptValue::UInt64(low.wrapping_add(1 << 63).wrapping_mul(intnum as u64))
            } else {
                OptValue::UInt64((rounded as u64).wrapping_mul(intnum as u64))
            }
        }
        OptionType::Float => OptValue::Float((num * intnum as f64 / f64::from(den)) as f32),
        OptionType::Double => OptValue::Double(num * intnum as f64 / f64::from(den)),
        OptionType::Rational | OptionType::VideoRate => {
            let value = if num as i32 as f64 == num {
                rational::make_q((num * intnum as f64) as i32, den)
            } else {
                double_to_rational(num * intnum as f64 / f64::from(den))
            };
            if kind == OptionType::Rational {
                OptValue::Rational(value)
            } else {
                OptValue::VideoRate(value)
            }
        }
        _ => return Err(AVERROR_EINVAL),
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

/// `set_string_channel_layout()`: a missing value resets to an uninitialized
/// layout, otherwise the text is parsed and copied into the option.
pub fn set_string_channel_layout(value: Option<&[u8]>) -> Result<AVChannelLayout, i32> {
    match value {
        None => Ok(AVChannelLayout::default()),
        Some(value) => AVChannelLayout::from_string(value),
    }
}

/// `AV_OPT_SEARCH_CHILDREN`: search children before the object's own options.
pub const AV_OPT_SEARCH_CHILDREN: i32 = 1 << 0;
/// `AV_OPT_SEARCH_FAKE_OBJ`: `find` only inspects class metadata.
pub const AV_OPT_SEARCH_FAKE_OBJ: i32 = 1 << 1;

/// `AV_OPT_ALLOW_NULL`: return `None` for a null pointer value on get.
pub const AV_OPT_ALLOW_NULL: i32 = 1 << 2;
/// `AV_OPT_ARRAY_REPLACE`: replace the selected elements instead of inserting.
pub const AV_OPT_ARRAY_REPLACE: i32 = 1 << 3;
/// `AV_OPT_MULTI_COMPONENT_RANGE`.
pub const AV_OPT_MULTI_COMPONENT_RANGE: i32 = 1 << 12;

/// `AV_OPT_FLAG_ENCODING_PARAM`.
pub const AV_OPT_FLAG_ENCODING_PARAM: i32 = 1 << 0;
/// `AV_OPT_FLAG_DECODING_PARAM`.
pub const AV_OPT_FLAG_DECODING_PARAM: i32 = 1 << 1;
/// `AV_OPT_FLAG_AUDIO_PARAM`.
pub const AV_OPT_FLAG_AUDIO_PARAM: i32 = 1 << 3;
/// `AV_OPT_FLAG_VIDEO_PARAM`.
pub const AV_OPT_FLAG_VIDEO_PARAM: i32 = 1 << 4;
/// `AV_OPT_FLAG_SUBTITLE_PARAM`.
pub const AV_OPT_FLAG_SUBTITLE_PARAM: i32 = 1 << 5;
/// `AV_OPT_FLAG_EXPORT`.
pub const AV_OPT_FLAG_EXPORT: i32 = 1 << 6;
/// `AV_OPT_FLAG_READONLY`.
pub const AV_OPT_FLAG_READONLY: i32 = 1 << 7;
/// `AV_OPT_FLAG_BSF_PARAM`.
pub const AV_OPT_FLAG_BSF_PARAM: i32 = 1 << 8;
/// `AV_OPT_FLAG_RUNTIME_PARAM`.
pub const AV_OPT_FLAG_RUNTIME_PARAM: i32 = 1 << 15;
/// `AV_OPT_FLAG_FILTERING_PARAM`.
pub const AV_OPT_FLAG_FILTERING_PARAM: i32 = 1 << 16;
/// `AV_OPT_FLAG_DEPRECATED`.
pub const AV_OPT_FLAG_DEPRECATED: i32 = 1 << 17;
/// `AV_OPT_FLAG_CHILD_CONSTS`.
pub const AV_OPT_FLAG_CHILD_CONSTS: i32 = 1 << 18;
/// `AV_OPT_FLAG_IMPLICIT_KEY` (an `av_opt_get_key_value()` flag).
pub const AV_OPT_FLAG_IMPLICIT_KEY: u32 = 1;

/// `AV_OPT_SERIALIZE_SKIP_DEFAULTS`.
pub const AV_OPT_SERIALIZE_SKIP_DEFAULTS: i32 = 0x0000_0001;
/// `AV_OPT_SERIALIZE_OPT_FLAGS_EXACT`.
pub const AV_OPT_SERIALIZE_OPT_FLAGS_EXACT: i32 = 0x0000_0002;
/// `AV_OPT_SERIALIZE_SEARCH_CHILDREN`.
pub const AV_OPT_SERIALIZE_SEARCH_CHILDREN: i32 = 0x0000_0004;
/// `AV_OPT_SERIALIZE_OPT_FLAGS_EXCLUDE`.
pub const AV_OPT_SERIALIZE_OPT_FLAGS_EXCLUDE: i32 = 0x0000_0008;

/// `enum AVOptionType`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OptionType {
    Flags,
    Int,
    Int64,
    Double,
    Float,
    String,
    Rational,
    Binary,
    Dict,
    UInt64,
    Const,
    ImageSize,
    PixelFmt,
    SampleFmt,
    VideoRate,
    Duration,
    Color,
    Bool,
    ChLayout,
    UInt,
}

/// `AVOptionArrayDef`: the default and size limits of an array option.
#[derive(Clone, Copy, Debug)]
pub struct AVOptionArrayDef {
    pub def: Option<&'static [u8]>,
    pub size_min: u32,
    pub size_max: u32,
    pub sep: u8,
}

impl AVOptionArrayDef {
    fn separator(&self) -> u8 {
        if self.sep == 0 { b',' } else { self.sep }
    }
}

/// The union arm of `AVOption.default_val` the port supports.
#[derive(Clone, Copy, Debug)]
pub enum OptionDefault {
    None,
    Int(i64),
    Double(f64),
    Bytes(Option<&'static [u8]>),
    /// An array option; the definition is `None` when the original's
    /// `default_val.arr` is NULL.
    Array(Option<&'static AVOptionArrayDef>),
}

/// One `AVOption` table entry.
#[derive(Clone, Copy, Debug)]
pub struct AVOption {
    pub name: &'static str,
    pub help: &'static str,
    /// Slot index in [`OptObject`], the safe counterpart of the C byte offset.
    pub offset: usize,
    pub kind: OptionType,
    pub default: OptionDefault,
    pub min: f64,
    pub max: f64,
    pub flags: i32,
    pub unit: Option<&'static str>,
}

impl AVOption {
    /// Whether this is an array option (`AV_OPT_TYPE_FLAG_ARRAY`).
    #[must_use]
    pub fn is_array(&self) -> bool {
        matches!(self.default, OptionDefault::Array(_))
    }

    /// The array definition, or `None` for a scalar option or an array option
    /// whose original `default_val.arr` is NULL.
    #[must_use]
    pub fn array_def(&self) -> Option<&'static AVOptionArrayDef> {
        match self.default {
            OptionDefault::Array(def) => def,
            _ => None,
        }
    }
}

/// One `AVOptionRange`: an allowed range or a single allowed value.
#[derive(Clone, Debug, PartialEq)]
pub struct AVOptionRange {
    pub str: Option<Vec<u8>>,
    pub value_min: f64,
    pub value_max: f64,
    pub component_min: f64,
    pub component_max: f64,
    pub is_range: i32,
}

/// `AVOptionRanges`: ranges grouped by component.
///
/// `range` is the flattened C array: entry `component * nb_ranges + index`.
#[derive(Clone, Debug, PartialEq)]
pub struct AVOptionRanges {
    pub range: Vec<AVOptionRange>,
    pub nb_ranges: i32,
    pub nb_components: i32,
}

/// The safe counterpart of `AVClass.query_ranges`: `nb_components` in the
/// returned ranges is the callback's component count.
pub type QueryRangesFn = fn(&OptObject, &[u8], i32) -> Result<AVOptionRanges, i32>;

/// `AVClass` metadata needed by the option machinery.
///
/// The callbacks become the `child_classes` list; an object's actual children
/// are stored in [`OptObject::children`] instead of being returned by a C
/// `child_next()` callback. `query_ranges` is called by
/// [`OptObject::query_ranges`], or the default is used when it is `None`.
pub struct AVClass {
    pub class_name: &'static str,
    pub options: &'static [AVOption],
    pub child_classes: &'static [&'static AVClass],
    pub query_ranges: Option<QueryRangesFn>,
}

/// A stored option value.
#[derive(Clone, Debug)]
pub enum OptValue {
    Flags(u32),
    Int(i32),
    Int64(i64),
    Double(f64),
    Float(f32),
    String(Option<Vec<u8>>),
    Rational(Rational),
    Binary(Option<Vec<u8>>),
    Dict(AVDictionary),
    UInt64(u64),
    ImageSize([i32; 2]),
    PixelFmt(i32),
    SampleFmt(i32),
    VideoRate(Rational),
    Duration(i64),
    Color([u8; 4]),
    Bool(i32),
    ChLayout(AVChannelLayout),
    UInt(u32),
    Array(Vec<OptValue>),
}

/// The requested element type for [`OptObject::get_array`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArrayOutputType {
    /// Copy elements in their stored type (`AV_OPT_TYPE_*` of the option).
    Exact,
    String,
    Int64,
    Double,
    Rational,
}

/// The result of [`OptObject::get_array`], matching its output type.
#[derive(Clone, Debug)]
pub enum ArrayOutput {
    Exact(Vec<OptValue>),
    String(Vec<Option<Vec<u8>>>),
    Int64(Vec<i64>),
    Double(Vec<f64>),
    Rational(Vec<Rational>),
}

/// An AVOptions-enabled object.
///
/// `values` is indexed by [`AVOption::offset`], so aliases that share an offset
/// share a value exactly as they share a C struct field. `children` are the
/// actual child objects searched by `AV_OPT_SEARCH_CHILDREN`.
pub struct OptObject {
    class: &'static AVClass,
    values: Vec<OptValue>,
    children: Vec<OptObject>,
}

/// The result of an option lookup.
#[derive(Clone, Copy)]
pub struct OptionMatch<'a> {
    pub class: &'a AVClass,
    pub option: &'a AVOption,
}

fn zero_value(kind: OptionType) -> OptValue {
    match kind {
        OptionType::Flags => OptValue::Flags(0),
        OptionType::Int => OptValue::Int(0),
        OptionType::Int64 => OptValue::Int64(0),
        OptionType::Double => OptValue::Double(0.0),
        OptionType::Float => OptValue::Float(0.0),
        OptionType::String => OptValue::String(None),
        OptionType::Rational => OptValue::Rational(rational::make_q(0, 0)),
        OptionType::Binary => OptValue::Binary(None),
        OptionType::Dict => OptValue::Dict(AVDictionary::default()),
        OptionType::UInt64 => OptValue::UInt64(0),
        OptionType::ImageSize => OptValue::ImageSize([0, 0]),
        OptionType::PixelFmt => OptValue::PixelFmt(0),
        OptionType::SampleFmt => OptValue::SampleFmt(0),
        OptionType::VideoRate => OptValue::VideoRate(rational::make_q(0, 0)),
        OptionType::Duration => OptValue::Duration(0),
        OptionType::Color => OptValue::Color([0; 4]),
        OptionType::Bool => OptValue::Bool(0),
        OptionType::ChLayout => OptValue::ChLayout(AVChannelLayout::default()),
        OptionType::UInt => OptValue::UInt(0),
        OptionType::Const => OptValue::Int(0),
    }
}

fn numeric_value_parts(value: &OptValue) -> Result<(f64, i32, i64), i32> {
    match value {
        OptValue::Flags(value) => Ok((1.0, 1, i64::from(*value))),
        OptValue::PixelFmt(value) | OptValue::SampleFmt(value) => Ok((1.0, 1, i64::from(*value))),
        OptValue::Bool(value) | OptValue::Int(value) => Ok((1.0, 1, i64::from(*value))),
        OptValue::UInt(value) => Ok((1.0, 1, i64::from(*value))),
        OptValue::Int64(value) => Ok((1.0, 1, *value)),
        OptValue::UInt64(value) => Ok((1.0, 1, *value as i64)),
        OptValue::Duration(value) => Ok((1.0, 1, *value)),
        OptValue::Float(value) => Ok((f64::from(*value), 1, 1)),
        OptValue::Double(value) => Ok((*value, 1, 1)),
        OptValue::Rational(value) => Ok((1.0, value.den, i64::from(value.num))),
        _ => Err(AVERROR_EINVAL),
    }
}

fn zero_option_value(option: &AVOption) -> OptValue {
    if option.is_array() {
        OptValue::Array(Vec::new())
    } else {
        zero_value(option.kind)
    }
}

fn default_i64(option: &AVOption) -> i64 {
    match option.default {
        OptionDefault::Int(value) => value,
        OptionDefault::Double(value) => value as i64,
        OptionDefault::Bytes(_) | OptionDefault::Array(_) | OptionDefault::None => 0,
    }
}

fn default_f64(option: &AVOption) -> f64 {
    match option.default {
        OptionDefault::Int(value) => value as f64,
        OptionDefault::Double(value) => value,
        OptionDefault::Bytes(_) | OptionDefault::Array(_) | OptionDefault::None => 0.0,
    }
}

fn default_bytes(option: &AVOption) -> Option<&'static [u8]> {
    match option.default {
        OptionDefault::Bytes(value) => value,
        OptionDefault::None
        | OptionDefault::Int(_)
        | OptionDefault::Double(_)
        | OptionDefault::Array(_) => None,
    }
}

fn name_eq(name: &str, value: &[u8]) -> bool {
    name.as_bytes() == cstr(value)
}

impl AVClass {
    fn find_index(&self, name: &[u8], unit: Option<&[u8]>, opt_flags: i32) -> Option<usize> {
        let unit = unit.map(cstr);
        self.options.iter().position(|option| {
            name_eq(option.name, name)
                && (option.flags & opt_flags) == opt_flags
                && match unit {
                    None => option.kind != OptionType::Const,
                    Some(unit) => {
                        option.kind == OptionType::Const
                            && option
                                .unit
                                .is_some_and(|option_unit| option_unit.as_bytes() == unit)
                    }
                }
        })
    }

    fn find_class_tree<'a>(
        class: &'a AVClass,
        name: &[u8],
        unit: Option<&[u8]>,
        opt_flags: i32,
    ) -> Option<OptionMatch<'a>> {
        for child in class.child_classes {
            if let Some(found) = Self::find_class_tree(child, name, unit, opt_flags) {
                return Some(found);
            }
        }
        class
            .find_index(name, unit, opt_flags)
            .map(|index| OptionMatch {
                class,
                option: &class.options[index],
            })
    }
}

impl OptObject {
    /// Create an object with zeroed fields; call [`Self::set_defaults`] to apply
    /// the table defaults, as with a zero-initialized C context.
    #[must_use]
    pub fn new(class: &'static AVClass) -> Self {
        let slots = class
            .options
            .iter()
            .filter(|option| option.kind != OptionType::Const)
            .map(|option| option.offset)
            .max()
            .map_or(0, |offset| offset + 1);
        let mut kinds: Vec<Option<&AVOption>> = vec![None; slots];
        for option in class.options {
            if option.kind != OptionType::Const && kinds[option.offset].is_none() {
                kinds[option.offset] = Some(option);
            }
        }
        let values = kinds
            .into_iter()
            .map(|option| option.map_or(OptValue::Int(0), zero_option_value))
            .collect();
        Self {
            class,
            values,
            children: Vec::new(),
        }
    }

    /// Create an object and apply all defaults.
    #[must_use]
    pub fn with_defaults(class: &'static AVClass) -> Self {
        let mut object = Self::new(class);
        object.set_defaults();
        object
    }

    #[must_use]
    pub fn class(&self) -> &'static AVClass {
        self.class
    }

    #[must_use]
    pub fn children(&self) -> &[OptObject] {
        &self.children
    }

    pub fn add_child(&mut self, child: OptObject) {
        self.children.push(child);
    }

    /// `av_opt_next()` over this object's class table.
    #[must_use]
    pub fn next_option<'a>(&'a self, last: Option<&AVOption>) -> Option<&'a AVOption> {
        let start = match last {
            None => 0,
            Some(last) => {
                self.class
                    .options
                    .iter()
                    .position(|option| core::ptr::eq(option, last))?
                    + 1
            }
        };
        self.class.options.get(start)
    }

    /// `av_opt_child_next()` over the stored child objects.
    #[must_use]
    pub fn child_next(&self, previous: Option<usize>) -> Option<(usize, &OptObject)> {
        let index = previous.map_or(0, |previous| previous + 1);
        self.children.get(index).map(|child| (index, child))
    }

    /// `av_opt_child_class_iterate()`.
    #[must_use]
    pub fn child_class_iterate(&self, index: &mut usize) -> Option<&'static AVClass> {
        let class = *self.class.child_classes.get(*index)?;
        *index += 1;
        Some(class)
    }

    fn find_path(
        &self,
        name: &[u8],
        unit: Option<&[u8]>,
        opt_flags: i32,
        search_flags: i32,
    ) -> Option<(Vec<usize>, usize)> {
        if search_flags & AV_OPT_SEARCH_CHILDREN != 0 && search_flags & AV_OPT_SEARCH_FAKE_OBJ == 0
        {
            for (index, child) in self.children.iter().enumerate() {
                if let Some((mut path, option)) =
                    child.find_path(name, unit, opt_flags, search_flags)
                {
                    path.insert(0, index);
                    return Some((path, option));
                }
            }
        }
        self.class
            .find_index(name, unit, opt_flags)
            .map(|option| (Vec::new(), option))
    }

    fn class_at(&self, path: &[usize]) -> &'static AVClass {
        let mut object = self;
        for index in path {
            object = &object.children[*index];
        }
        object.class
    }

    fn values_at(&self, path: &[usize]) -> &[OptValue] {
        let mut object = self;
        for index in path {
            object = &object.children[*index];
        }
        &object.values
    }

    fn values_at_mut(&mut self, path: &[usize]) -> &mut Vec<OptValue> {
        let mut object = self;
        for index in path {
            object = &mut object.children[*index];
        }
        &mut object.values
    }

    fn option_value(
        &self,
        name: &[u8],
        search_flags: i32,
    ) -> Result<(&'static AVOption, &OptValue), i32> {
        let (path, index) = self
            .find_path(name, None, 0, search_flags)
            .ok_or(crate::error::AVERROR_OPTION_NOT_FOUND)?;
        let option = &self.class_at(&path).options[index];
        Ok((option, &self.values_at(&path)[option.offset]))
    }

    fn writable_option(
        &self,
        name: &[u8],
        search_flags: i32,
    ) -> Result<(Vec<usize>, &'static AVOption), i32> {
        let (path, index) = self
            .find_path(name, None, 0, search_flags)
            .ok_or(crate::error::AVERROR_OPTION_NOT_FOUND)?;
        let option = &self.class_at(&path).options[index];
        if option.flags & AV_OPT_FLAG_READONLY != 0 {
            return Err(AVERROR_EINVAL);
        }
        Ok((path, option))
    }

    fn set_numeric(
        &mut self,
        name: &[u8],
        search_flags: i32,
        num: f64,
        den: i32,
        intnum: i64,
        required: Option<OptionType>,
    ) -> Result<(), i32> {
        let (path, option) = self.writable_option(name, search_flags)?;
        if option.is_array() {
            return Err(AVERROR_EINVAL);
        }
        if let Some(required) = required
            && option.kind != required
        {
            return Err(AVERROR_EINVAL);
        }
        let value = write_option_number(option.kind, option.min, option.max, num, den, intnum)?;
        self.values_at_mut(&path)[option.offset] = value;
        Ok(())
    }

    fn set_format(
        &mut self,
        name: &[u8],
        format: i32,
        search_flags: i32,
        required: OptionType,
        format_count: i32,
    ) -> Result<(), i32> {
        let (path, option) = self.writable_option(name, search_flags)?;
        if option.is_array() || option.kind != required {
            return Err(AVERROR_EINVAL);
        }
        let min = option.min.max(-1.0) as i32;
        let max = option.max.min(f64::from(format_count - 1)) as i32;
        if format < min || format > max {
            return Err(AVERROR_ERANGE);
        }
        self.values_at_mut(&path)[option.offset] = match required {
            OptionType::PixelFmt => OptValue::PixelFmt(format),
            _ => OptValue::SampleFmt(format),
        };
        Ok(())
    }

    /// `av_opt_find2()`. The returned match names the class that owns the
    /// option; with `AV_OPT_SEARCH_FAKE_OBJ` only class metadata is searched.
    #[must_use]
    pub fn find(
        &self,
        name: &[u8],
        unit: Option<&[u8]>,
        opt_flags: i32,
        search_flags: i32,
    ) -> Option<OptionMatch<'_>> {
        if search_flags & AV_OPT_SEARCH_CHILDREN != 0 && search_flags & AV_OPT_SEARCH_FAKE_OBJ != 0
        {
            for child in self.class.child_classes {
                if let Some(found) = AVClass::find_class_tree(child, name, unit, opt_flags) {
                    return Some(found);
                }
            }
            return self
                .class
                .find_index(name, unit, opt_flags)
                .map(|index| OptionMatch {
                    class: self.class,
                    option: &self.class.options[index],
                });
        }
        let (path, index) = self.find_path(name, unit, opt_flags, search_flags)?;
        let class = self.class_at(&path);
        Some(OptionMatch {
            class,
            option: &class.options[index],
        })
    }

    fn constants_for(class: &AVClass, option: &AVOption) -> Vec<(&'static str, i64)> {
        let Some(unit) = option.unit else {
            return Vec::new();
        };
        class
            .options
            .iter()
            .filter(|candidate| candidate.kind == OptionType::Const && candidate.unit == Some(unit))
            .map(|candidate| (candidate.name, default_i64(candidate)))
            .collect()
    }

    fn split_array_value(value: Option<&[u8]>, sep: u8) -> Vec<Vec<u8>> {
        let Some(mut value) = value.map(cstr) else {
            return Vec::new();
        };
        let mut elements = Vec::new();
        while !value.is_empty() {
            let mut element = Vec::new();
            let mut index = 0;
            while index < value.len() {
                if value[index] == b'\\' && index + 1 < value.len() {
                    index += 1;
                    element.push(value[index]);
                } else if value[index] == sep {
                    index += 1;
                    break;
                } else {
                    element.push(value[index]);
                }
                index += 1;
            }
            elements.push(element);
            value = &value[index..];
        }
        elements
    }

    fn parse_array(
        class: &AVClass,
        option: &AVOption,
        value: Option<&[u8]>,
    ) -> Result<Vec<OptValue>, i32> {
        let def = option.array_def();
        let sep = def.map_or(b',', AVOptionArrayDef::separator);
        let size_max = def.map_or(0, |def| def.size_max);
        let mut values = Vec::new();
        for element in Self::split_array_value(value, sep) {
            if size_max != 0 && values.len() >= size_max as usize {
                return Err(AVERROR_EINVAL);
            }
            values.push(Self::parse_option(class, option, Some(&element))?.ok_or(AVERROR_EINVAL)?);
        }
        Ok(values)
    }

    fn parse_option(
        class: &AVClass,
        option: &AVOption,
        value: Option<&[u8]>,
    ) -> Result<Option<OptValue>, i32> {
        let constants = Self::constants_for(class, option);
        match option.kind {
            OptionType::Const => Err(AVERROR_EINVAL),
            OptionType::Flags => {
                let value = value.ok_or(AVERROR_EINVAL)?;
                let mut flags = 0;
                eval_flags(
                    &FlagsOption {
                        default: default_i64(option),
                        min: option.min,
                        max: option.max,
                        constants: &constants,
                    },
                    value,
                    &mut flags,
                )?;
                Ok(Some(OptValue::Flags(flags)))
            }
            OptionType::Int
            | OptionType::UInt
            | OptionType::Int64
            | OptionType::UInt64
            | OptionType::Float
            | OptionType::Double
            | OptionType::Rational => {
                let value = value.ok_or(AVERROR_EINVAL)?;
                let kind = match option.kind {
                    OptionType::Int => NumberType::Int,
                    OptionType::UInt => NumberType::UInt,
                    OptionType::Int64 => NumberType::Int64,
                    OptionType::UInt64 => NumberType::UInt64,
                    OptionType::Float => NumberType::Float,
                    OptionType::Double => NumberType::Double,
                    OptionType::Rational => NumberType::Rational,
                    _ => unreachable!(),
                };
                let number = set_string_number(
                    &NumberOption {
                        kind,
                        default: default_f64(option),
                        min: option.min,
                        max: option.max,
                        constants: &constants,
                    },
                    value,
                )?;
                Ok(Some(match number {
                    NumberValue::Int(value) => OptValue::Int(value),
                    NumberValue::UInt(value) => OptValue::UInt(value),
                    NumberValue::Int64(value) => OptValue::Int64(value),
                    NumberValue::UInt64(value) => OptValue::UInt64(value),
                    NumberValue::Float(value) => OptValue::Float(value),
                    NumberValue::Double(value) => OptValue::Double(value),
                    NumberValue::Rational(value) => OptValue::Rational(value),
                }))
            }
            OptionType::Bool => {
                let value = value.ok_or(AVERROR_EINVAL)?;
                Ok(set_string_bool(Some(value), option.min, option.max)?.map(OptValue::Bool))
            }
            OptionType::String => Ok(Some(OptValue::String(set_string(value)))),
            OptionType::Binary => Ok(Some(OptValue::Binary(set_string_binary(value)?))),
            OptionType::ImageSize => {
                let value = value.ok_or(AVERROR_EINVAL)?;
                Ok(Some(OptValue::ImageSize(set_string_image_size(Some(
                    value,
                ))?)))
            }
            OptionType::VideoRate => {
                let value = value.ok_or(AVERROR_EINVAL)?;
                Ok(Some(OptValue::VideoRate(set_video_rate(
                    value, option.min, option.max,
                )?)))
            }
            OptionType::PixelFmt => Ok(Some(OptValue::PixelFmt(set_string_pixel_fmt(
                value, option.min, option.max,
            )?))),
            OptionType::SampleFmt => Ok(Some(OptValue::SampleFmt(set_string_sample_fmt(
                value, option.min, option.max,
            )?))),
            OptionType::Duration => {
                #[cfg(windows)]
                {
                    Ok(Some(OptValue::Duration(set_string_duration(
                        value, option.min, option.max,
                    )?)))
                }
                #[cfg(not(windows))]
                {
                    let _ = value;
                    Err(crate::error::AVERROR_ENOSYS)
                }
            }
            OptionType::Color => Ok(set_string_color(value)?.map(OptValue::Color)),
            OptionType::ChLayout => Ok(Some(OptValue::ChLayout(set_string_channel_layout(value)?))),
            OptionType::Dict => Ok(Some(OptValue::Dict(set_string_dict(value)?))),
        }
    }

    /// `av_opt_set()`: parse `value` into the named option.
    pub fn set(&mut self, name: &[u8], value: Option<&[u8]>, search_flags: i32) -> Result<(), i32> {
        let (path, index) = self
            .find_path(name, None, 0, search_flags)
            .ok_or(crate::error::AVERROR_OPTION_NOT_FOUND)?;
        let class = self.class_at(&path);
        let option = &class.options[index];
        if option.flags & AV_OPT_FLAG_READONLY != 0 {
            return Err(AVERROR_EINVAL);
        }
        if option.is_array() {
            let values = Self::parse_array(class, option, value)?;
            if option
                .array_def()
                .is_some_and(|def| values.len() < def.size_min as usize)
            {
                self.values_at_mut(&path)[option.offset] = OptValue::Array(Vec::new());
                return Err(AVERROR_EINVAL);
            }
            self.values_at_mut(&path)[option.offset] = OptValue::Array(values);
            return Ok(());
        }
        if option.kind == OptionType::Flags {
            let value = value.ok_or(AVERROR_EINVAL)?;
            let constants = Self::constants_for(class, option);
            let mut flags = match &self.values_at(&path)[option.offset] {
                OptValue::Flags(flags) => *flags,
                _ => 0,
            };
            let result = eval_flags(
                &FlagsOption {
                    default: default_i64(option),
                    min: option.min,
                    max: option.max,
                    constants: &constants,
                },
                value,
                &mut flags,
            );
            self.values_at_mut(&path)[option.offset] = OptValue::Flags(flags);
            return result;
        }
        if let Some(value) = Self::parse_option(class, option, value)? {
            self.values_at_mut(&path)[option.offset] = value;
        }
        Ok(())
    }

    /// `av_opt_set_int()`.
    pub fn set_int(&mut self, name: &[u8], value: i64, search_flags: i32) -> Result<(), i32> {
        self.set_numeric(name, search_flags, 1.0, 1, value, None)
    }

    /// `av_opt_set_double()`.
    pub fn set_double(&mut self, name: &[u8], value: f64, search_flags: i32) -> Result<(), i32> {
        self.set_numeric(name, search_flags, value, 1, 1, None)
    }

    /// `av_opt_set_q()`.
    pub fn set_q(&mut self, name: &[u8], value: Rational, search_flags: i32) -> Result<(), i32> {
        self.set_numeric(name, search_flags, f64::from(value.num), value.den, 1, None)
    }

    /// `av_opt_set_bin()`: copy `value`; `None` or an empty slice clears it.
    pub fn set_bin(
        &mut self,
        name: &[u8],
        value: Option<&[u8]>,
        search_flags: i32,
    ) -> Result<(), i32> {
        let (path, option) = self.writable_option(name, search_flags)?;
        if option.is_array() || option.kind != OptionType::Binary {
            return Err(AVERROR_EINVAL);
        }
        let value = value.filter(|value| !value.is_empty()).map(<[u8]>::to_vec);
        self.values_at_mut(&path)[option.offset] = OptValue::Binary(value);
        Ok(())
    }

    /// `av_opt_set_image_size()`.
    pub fn set_image_size(
        &mut self,
        name: &[u8],
        width: i32,
        height: i32,
        search_flags: i32,
    ) -> Result<(), i32> {
        let (path, option) = self.writable_option(name, search_flags)?;
        if option.is_array() || option.kind != OptionType::ImageSize {
            return Err(AVERROR_EINVAL);
        }
        if width < 0 || height < 0 {
            return Err(AVERROR_EINVAL);
        }
        self.values_at_mut(&path)[option.offset] = OptValue::ImageSize([width, height]);
        Ok(())
    }

    /// `av_opt_set_video_rate()`.
    pub fn set_video_rate(
        &mut self,
        name: &[u8],
        value: Rational,
        search_flags: i32,
    ) -> Result<(), i32> {
        self.set_numeric(
            name,
            search_flags,
            f64::from(value.num),
            value.den,
            1,
            Some(OptionType::VideoRate),
        )
    }

    /// `av_opt_set_pixel_fmt()`.
    pub fn set_pixel_fmt(
        &mut self,
        name: &[u8],
        format: i32,
        search_flags: i32,
    ) -> Result<(), i32> {
        self.set_format(
            name,
            format,
            search_flags,
            OptionType::PixelFmt,
            pixfmt::AV_PIX_FMT_NB,
        )
    }

    /// `av_opt_set_sample_fmt()`.
    pub fn set_sample_fmt(
        &mut self,
        name: &[u8],
        format: i32,
        search_flags: i32,
    ) -> Result<(), i32> {
        self.set_format(
            name,
            format,
            search_flags,
            OptionType::SampleFmt,
            samplefmt::AV_SAMPLE_FMT_NB,
        )
    }

    /// `av_opt_set_dict_val()`.
    pub fn set_dict_val(
        &mut self,
        name: &[u8],
        value: Option<&AVDictionary>,
        search_flags: i32,
    ) -> Result<(), i32> {
        let (path, option) = self.writable_option(name, search_flags)?;
        if option.is_array() || option.kind != OptionType::Dict {
            return Err(AVERROR_EINVAL);
        }
        self.values_at_mut(&path)[option.offset] =
            OptValue::Dict(value.cloned().unwrap_or_default());
        Ok(())
    }

    /// `av_opt_set_chlayout()`.
    pub fn set_chlayout(
        &mut self,
        name: &[u8],
        layout: &AVChannelLayout,
        search_flags: i32,
    ) -> Result<(), i32> {
        let (path, option) = self.writable_option(name, search_flags)?;
        if option.is_array() || option.kind != OptionType::ChLayout {
            return Err(AVERROR_EINVAL);
        }
        self.values_at_mut(&path)[option.offset] = OptValue::ChLayout(layout.copy_layout());
        Ok(())
    }

    fn numeric_parts(&self, name: &[u8], search_flags: i32) -> Result<(f64, i32, i64), i32> {
        let (option, value) = self.option_value(name, search_flags)?;
        if option.is_array() {
            return Err(AVERROR_EINVAL);
        }
        numeric_value_parts(value)
    }

    /// `av_opt_get_int()`.
    pub fn get_int(&self, name: &[u8], search_flags: i32) -> Result<i64, i32> {
        let (num, den, intnum) = self.numeric_parts(name, search_flags)?;
        Ok(if num == f64::from(den) {
            intnum
        } else {
            (num * intnum as f64 / f64::from(den)) as i64
        })
    }

    /// `av_opt_get_double()`.
    pub fn get_double(&self, name: &[u8], search_flags: i32) -> Result<f64, i32> {
        let (num, den, intnum) = self.numeric_parts(name, search_flags)?;
        Ok(num * intnum as f64 / f64::from(den))
    }

    /// `av_opt_get_q()`.
    pub fn get_q(&self, name: &[u8], search_flags: i32) -> Result<Rational, i32> {
        let (num, den, intnum) = self.numeric_parts(name, search_flags)?;
        Ok(if num == 1.0 && intnum as i32 as i64 == intnum {
            rational::make_q(intnum as i32, den)
        } else {
            double_to_rational(num * intnum as f64 / f64::from(den))
        })
    }

    /// `av_opt_get()`: format the value as a string.
    pub fn get(&self, name: &[u8], search_flags: i32) -> Result<Option<Vec<u8>>, i32> {
        let (path, index) = self
            .find_path(name, None, 0, search_flags)
            .ok_or(crate::error::AVERROR_OPTION_NOT_FOUND)?;
        let class = self.class_at(&path);
        let option = &class.options[index];
        let value = &self.values_at(&path)[option.offset];
        let allow_null = search_flags & AV_OPT_ALLOW_NULL != 0;
        match value {
            OptValue::String(value) => Ok(match value {
                None if allow_null => None,
                None => Some(Vec::new()),
                Some(value) => Some(value.clone()),
            }),
            OptValue::Binary(value) => Ok(match value {
                None if allow_null => None,
                None => Some(Vec::new()),
                Some(value) => Some(hex_uppercase(value)),
            }),
            OptValue::Dict(value) => {
                if value.is_empty() && allow_null {
                    Ok(None)
                } else {
                    crate::dict::av_dict_get_string(value, b'=', b':').map(Some)
                }
            }
            OptValue::Array(values) => {
                if values.is_empty() {
                    Ok(if allow_null { None } else { Some(Vec::new()) })
                } else {
                    format_array(option, values).map(Some)
                }
            }
            _ => Ok(Some(format_option_value(value))),
        }
    }

    /// `av_opt_get_chlayout()`.
    pub fn get_chlayout(&self, name: &[u8], search_flags: i32) -> Result<AVChannelLayout, i32> {
        let (option, value) = self.option_value(name, search_flags)?;
        if option.is_array() || option.kind != OptionType::ChLayout {
            return Err(AVERROR_EINVAL);
        }
        match value {
            OptValue::ChLayout(value) => Ok(value.copy_layout()),
            _ => Err(AVERROR_EINVAL),
        }
    }

    /// `av_opt_get_image_size()`.
    pub fn get_image_size(&self, name: &[u8], search_flags: i32) -> Result<[i32; 2], i32> {
        let (option, value) = self.option_value(name, search_flags)?;
        if option.is_array() || option.kind != OptionType::ImageSize {
            return Err(AVERROR_EINVAL);
        }
        match value {
            OptValue::ImageSize(value) => Ok(*value),
            _ => Err(AVERROR_EINVAL),
        }
    }

    /// `av_opt_get_pixel_fmt()`.
    pub fn get_pixel_fmt(&self, name: &[u8], search_flags: i32) -> Result<i32, i32> {
        let (option, value) = self.option_value(name, search_flags)?;
        if option.is_array() || option.kind != OptionType::PixelFmt {
            return Err(AVERROR_EINVAL);
        }
        match value {
            OptValue::PixelFmt(value) => Ok(*value),
            _ => Err(AVERROR_EINVAL),
        }
    }

    /// `av_opt_get_sample_fmt()`.
    pub fn get_sample_fmt(&self, name: &[u8], search_flags: i32) -> Result<i32, i32> {
        let (option, value) = self.option_value(name, search_flags)?;
        if option.is_array() || option.kind != OptionType::SampleFmt {
            return Err(AVERROR_EINVAL);
        }
        match value {
            OptValue::SampleFmt(value) => Ok(*value),
            _ => Err(AVERROR_EINVAL),
        }
    }

    /// `av_opt_get_video_rate()`: an alias of [`Self::get_q`], as in the original.
    pub fn get_video_rate(&self, name: &[u8], search_flags: i32) -> Result<Rational, i32> {
        self.get_q(name, search_flags)
    }

    /// `av_opt_get_dict_val()`.
    pub fn get_dict_val(&self, name: &[u8], search_flags: i32) -> Result<AVDictionary, i32> {
        let (option, value) = self.option_value(name, search_flags)?;
        if option.is_array() || option.kind != OptionType::Dict {
            return Err(AVERROR_EINVAL);
        }
        match value {
            OptValue::Dict(value) => Ok(value.clone()),
            _ => Err(AVERROR_EINVAL),
        }
    }

    /// `av_opt_get_array_size()`: the element count of an array option.
    pub fn get_array_size(&self, name: &[u8], search_flags: i32) -> Result<u32, i32> {
        let (option, value) = self.option_value(name, search_flags)?;
        if !option.is_array() {
            return Err(AVERROR_EINVAL);
        }
        match value {
            OptValue::Array(values) => Ok(values.len() as u32),
            _ => Err(AVERROR_EINVAL),
        }
    }

    /// `av_opt_get_array()`: copy or convert `nb_elems` elements starting at
    /// `start_elem`. `Exact` copies the stored values; the other output types
    /// follow the original's string and numeric conversions.
    pub fn get_array(
        &self,
        name: &[u8],
        search_flags: i32,
        start_elem: u32,
        nb_elems: u32,
        out_type: ArrayOutputType,
    ) -> Result<ArrayOutput, i32> {
        let (option, value) = self.option_value(name, search_flags)?;
        if !option.is_array() {
            return Err(AVERROR_EINVAL);
        }
        let OptValue::Array(values) = value else {
            return Err(AVERROR_EINVAL);
        };
        let start = start_elem as usize;
        let count = nb_elems as usize;
        if start >= values.len() || values.len() - start < count {
            return Err(AVERROR_EINVAL);
        }
        let selected = &values[start..start + count];
        let allow_null = search_flags & AV_OPT_ALLOW_NULL != 0;
        match out_type {
            ArrayOutputType::Exact => Ok(ArrayOutput::Exact(selected.to_vec())),
            ArrayOutputType::String => selected
                .iter()
                .map(|value| format_array_element(value, allow_null))
                .collect::<Result<Vec<_>, _>>()
                .map(ArrayOutput::String),
            ArrayOutputType::Int64 => selected
                .iter()
                .map(|value| {
                    let (num, den, intnum) = numeric_value_parts(value)?;
                    Ok(if num == f64::from(den) {
                        intnum
                    } else {
                        (num * intnum as f64 / f64::from(den)) as i64
                    })
                })
                .collect::<Result<Vec<_>, _>>()
                .map(ArrayOutput::Int64),
            ArrayOutputType::Double => selected
                .iter()
                .map(|value| {
                    let (num, den, intnum) = numeric_value_parts(value)?;
                    Ok(num * intnum as f64 / f64::from(den))
                })
                .collect::<Result<Vec<_>, _>>()
                .map(ArrayOutput::Double),
            ArrayOutputType::Rational => selected
                .iter()
                .map(|value| {
                    let (num, den, intnum) = numeric_value_parts(value)?;
                    Ok(if num == 1.0 && intnum as i32 as i64 == intnum {
                        Rational {
                            num: intnum as i32,
                            den,
                        }
                    } else {
                        double_to_rational(num * intnum as f64 / f64::from(den))
                    })
                })
                .collect::<Result<Vec<_>, _>>()
                .map(ArrayOutput::Rational),
        }
    }

    fn convert_array_element(
        class: &AVClass,
        option: &AVOption,
        value: &OptValue,
    ) -> Result<OptValue, i32> {
        let exact = matches!(
            (option.kind, value),
            (OptionType::Flags, OptValue::Flags(_))
                | (OptionType::Int, OptValue::Int(_))
                | (OptionType::Int64, OptValue::Int64(_))
                | (OptionType::Double, OptValue::Double(_))
                | (OptionType::Float, OptValue::Float(_))
                | (OptionType::String, OptValue::String(_))
                | (OptionType::Rational, OptValue::Rational(_))
                | (OptionType::Binary, OptValue::Binary(_))
                | (OptionType::Dict, OptValue::Dict(_))
                | (OptionType::UInt64, OptValue::UInt64(_))
                | (OptionType::ImageSize, OptValue::ImageSize(_))
                | (OptionType::PixelFmt, OptValue::PixelFmt(_))
                | (OptionType::SampleFmt, OptValue::SampleFmt(_))
                | (OptionType::VideoRate, OptValue::VideoRate(_))
                | (OptionType::Duration, OptValue::Duration(_))
                | (OptionType::Color, OptValue::Color(_))
                | (OptionType::Bool, OptValue::Bool(_))
                | (OptionType::ChLayout, OptValue::ChLayout(_))
                | (OptionType::UInt, OptValue::UInt(_))
        );
        if exact {
            if let Ok((num, den, intnum)) = numeric_value_parts(value)
                && option.kind != OptionType::Flags
                && (den == 0
                    || option.max * f64::from(den) < num * intnum as f64
                    || option.min * f64::from(den) > num * intnum as f64)
            {
                return Err(AVERROR_ERANGE);
            }
            return Ok(value.clone());
        }

        match value {
            OptValue::String(value) => {
                let parsed = Self::parse_option(class, option, value.as_deref())?;
                Ok(parsed.unwrap_or_else(|| zero_option_value(option)))
            }
            OptValue::Int(value) => write_option_number(
                option.kind,
                option.min,
                option.max,
                1.0,
                1,
                i64::from(*value),
            ),
            OptValue::Int64(value) => {
                write_option_number(option.kind, option.min, option.max, 1.0, 1, *value)
            }
            OptValue::Float(value) => {
                write_option_number(option.kind, option.min, option.max, f64::from(*value), 1, 1)
            }
            OptValue::Double(value) => {
                write_option_number(option.kind, option.min, option.max, *value, 1, 1)
            }
            OptValue::Rational(value) => write_option_number(
                option.kind,
                option.min,
                option.max,
                f64::from(value.num),
                value.den,
                1,
            ),
            _ => Err(crate::error::AVERROR_ENOSYS),
        }
    }

    /// `av_opt_set_array()`: insert, replace or remove array elements.
    ///
    /// `values` uses the safe [`OptValue`] form in place of C's separate
    /// `val_type` and `void *val`; `None` removes `nb_elems` elements. Insert
    /// is the default, [`AV_OPT_ARRAY_REPLACE`] replaces in place.
    pub fn set_array(
        &mut self,
        name: &[u8],
        search_flags: i32,
        start_elem: u32,
        nb_elems: u32,
        values: Option<&[OptValue]>,
    ) -> Result<(), i32> {
        let (path, option) = self.writable_option(name, search_flags)?;
        let class = self.class_at(&path);
        if !option.is_array() {
            return Err(AVERROR_EINVAL);
        }
        let OptValue::Array(current) = &self.values_at(&path)[option.offset] else {
            return Err(AVERROR_EINVAL);
        };
        let array_size = current.len();
        let start = start_elem as usize;
        let count = nb_elems as usize;
        if start > array_size {
            return Err(AVERROR_EINVAL);
        }
        if let Some(values) = values
            && values.len() != count
        {
            return Err(AVERROR_EINVAL);
        }

        let replace = search_flags & AV_OPT_ARRAY_REPLACE != 0;
        let new_size = match values {
            None => {
                if array_size - start < count {
                    return Err(AVERROR_EINVAL);
                }
                array_size - count
            }
            Some(_) if replace => {
                if start_elem >= u32::MAX - nb_elems {
                    return Err(AVERROR_EINVAL);
                }
                array_size.max(start + count)
            }
            Some(_) => {
                if nb_elems >= u32::MAX - array_size as u32 {
                    return Err(AVERROR_EINVAL);
                }
                array_size + count
            }
        };
        if let Some(def) = option.array_def()
            && ((def.size_max != 0 && new_size > def.size_max as usize)
                || (def.size_min != 0 && new_size < def.size_min as usize))
        {
            return Err(AVERROR_EINVAL);
        }

        let Some(values) = values else {
            let OptValue::Array(array) = &mut self.values_at_mut(&path)[option.offset] else {
                return Err(AVERROR_EINVAL);
            };
            array.drain(start..start + count);
            return Ok(());
        };
        let converted = values
            .iter()
            .map(|value| Self::convert_array_element(class, option, value))
            .collect::<Result<Vec<_>, _>>()?;
        let OptValue::Array(array) = &mut self.values_at_mut(&path)[option.offset] else {
            return Err(AVERROR_EINVAL);
        };
        if replace {
            if start + count <= array.len() {
                for (index, value) in converted.into_iter().enumerate() {
                    array[start + index] = value;
                }
            } else {
                array.truncate(start);
                array.extend(converted);
            }
        } else {
            array.splice(start..start, converted);
        }
        Ok(())
    }

    /// `av_opt_free()`: release the values that own storage, leaving scalars.
    pub fn free(&mut self) {
        for value in &mut self.values {
            match value {
                OptValue::String(value) | OptValue::Binary(value) => *value = None,
                OptValue::Dict(value) => *value = AVDictionary::default(),
                OptValue::ChLayout(value) => *value = AVChannelLayout::default(),
                OptValue::Array(values) => values.clear(),
                _ => {}
            }
        }
    }

    /// `av_opt_copy()`: copy the option fields between objects of one class.
    pub fn copy_from(&mut self, source: &Self) -> Result<(), i32> {
        if !core::ptr::eq(self.class, source.class) {
            return Err(AVERROR_EINVAL);
        }
        self.values = source.values.clone();
        Ok(())
    }

    fn apply_default(&mut self, option: &AVOption) {
        if option.is_array() {
            let Some(default) = option.array_def().and_then(|def| def.def) else {
                return;
            };
            let Ok(values) = Self::parse_array(self.class, option, Some(default)) else {
                return;
            };
            let too_short = option
                .array_def()
                .is_some_and(|def| values.len() < def.size_min as usize);
            self.values[option.offset] =
                OptValue::Array(if too_short { Vec::new() } else { values });
            return;
        }
        let value = match option.kind {
            OptionType::Const => return,
            OptionType::Flags => OptValue::Flags(default_i64(option) as u32),
            OptionType::Int => OptValue::Int(default_i64(option) as i32),
            OptionType::Int64 => OptValue::Int64(default_i64(option)),
            OptionType::Double => OptValue::Double(default_f64(option)),
            OptionType::Float => OptValue::Float(default_f64(option) as f32),
            OptionType::String => OptValue::String(set_string(default_bytes(option))),
            OptionType::Rational => {
                OptValue::Rational(rational::d2q(default_f64(option), i32::MAX))
            }
            OptionType::Binary => match set_string_binary(default_bytes(option)) {
                Ok(value) => OptValue::Binary(value),
                Err(_) => return,
            },
            OptionType::Dict => match set_string_dict(default_bytes(option)) {
                Ok(value) => OptValue::Dict(value),
                Err(_) => return,
            },
            OptionType::UInt64 => OptValue::UInt64(default_i64(option) as u64),
            OptionType::ImageSize => match set_string_image_size(default_bytes(option)) {
                Ok(value) => OptValue::ImageSize(value),
                Err(_) => return,
            },
            OptionType::PixelFmt => OptValue::PixelFmt(default_i64(option) as i32),
            OptionType::SampleFmt => OptValue::SampleFmt(default_i64(option) as i32),
            OptionType::VideoRate => {
                let Some(value) = default_bytes(option) else {
                    return;
                };
                match set_video_rate(value, option.min, option.max) {
                    Ok(value) => OptValue::VideoRate(value),
                    Err(_) => return,
                }
            }
            OptionType::Duration => OptValue::Duration(default_i64(option)),
            OptionType::Color => match set_string_color(default_bytes(option)) {
                Ok(Some(value)) => OptValue::Color(value),
                Ok(None) => OptValue::Color([0; 4]),
                Err(_) => return,
            },
            OptionType::Bool => OptValue::Bool(default_i64(option) as i32),
            OptionType::ChLayout => match set_string_channel_layout(default_bytes(option)) {
                Ok(value) => OptValue::ChLayout(value),
                Err(_) => return,
            },
            OptionType::UInt => OptValue::UInt(default_i64(option) as u32),
        };
        self.values[option.offset] = value;
    }

    /// `av_opt_set_defaults()`.
    pub fn set_defaults(&mut self) {
        self.set_defaults2(0, 0);
    }

    /// `av_opt_set_defaults2()`.
    pub fn set_defaults2(&mut self, mask: i32, flags: i32) {
        for option in self.class.options {
            if (option.flags & mask) == flags && option.flags & AV_OPT_FLAG_READONLY == 0 {
                self.apply_default(option);
            }
        }
    }

    /// `av_opt_flag_is_set()`: whether `flag_name`'s constant is present in the
    /// field `field_name`.
    pub fn flag_is_set(&self, field_name: &[u8], flag_name: &[u8]) -> i32 {
        let Some(field) = self.find(field_name, None, 0, 0) else {
            return 0;
        };
        let Some(flag) = self.find(flag_name, field.option.unit.map(str::as_bytes), 0, 0) else {
            return 0;
        };
        if flag.option.kind != OptionType::Const {
            return 0;
        }
        match self.get_int(field_name, 0) {
            Ok(value) => (value & default_i64(flag.option)) as i32,
            Err(_) => 0,
        }
    }

    /// `av_opt_is_set_to_default()`.
    pub fn is_set_to_default(&self, option: &AVOption) -> Result<bool, i32> {
        self.is_set_to_default_at(&[], option)
    }

    /// `av_opt_is_set_to_default_by_name()`: compare the value of the option
    /// found at `name` with its default. With `AV_OPT_SEARCH_CHILDREN` the
    /// owning child's value is inspected.
    ///
    /// `AV_OPT_SEARCH_FAKE_OBJ` leaves the original without a target object
    /// to read (and is undefined for child options), so it is rejected.
    pub fn is_set_to_default_by_name(&self, name: &[u8], search_flags: i32) -> Result<bool, i32> {
        if search_flags & AV_OPT_SEARCH_FAKE_OBJ != 0 {
            return Err(AVERROR_EINVAL);
        }
        let (path, index) = self
            .find_path(name, None, 0, search_flags)
            .ok_or(crate::error::AVERROR_OPTION_NOT_FOUND)?;
        self.is_set_to_default_at(&path, &self.class_at(&path).options[index])
    }

    fn is_set_to_default_at(&self, path: &[usize], option: &AVOption) -> Result<bool, i32> {
        if option.kind == OptionType::Const {
            return Ok(true);
        }
        let value = self
            .values_at(path)
            .get(option.offset)
            .ok_or(AVERROR_EINVAL)?;
        Ok(match value {
            OptValue::Flags(value) => *value == default_i64(option) as u32,
            OptValue::Int(value) => i64::from(*value) == default_i64(option),
            OptValue::Int64(value) => *value == default_i64(option),
            OptValue::UInt(value) => i64::from(*value) == default_i64(option),
            OptValue::UInt64(value) => *value == default_i64(option) as u64,
            OptValue::Duration(value) => *value == default_i64(option),
            OptValue::Bool(value) => i64::from(*value) == default_i64(option),
            OptValue::PixelFmt(value) => i64::from(*value) == default_i64(option),
            OptValue::SampleFmt(value) => i64::from(*value) == default_i64(option),
            OptValue::Double(value) => {
                let default = default_f64(option);
                *value == default || value.is_nan() && default.is_nan()
            }
            OptValue::Float(value) => {
                let default = default_f64(option) as f32;
                *value == default || value.is_nan() && default.is_nan()
            }
            OptValue::Rational(value) => {
                let default = rational::d2q(default_f64(option), i32::MAX);
                rational::cmp_q(*value, default) == 0 || value.den == 0 && default.den == 0
            }
            OptValue::String(value) => value.as_deref() == default_bytes(option),
            OptValue::ImageSize(value) => {
                let default = set_string_image_size(default_bytes(option))?;
                *value == default
            }
            OptValue::VideoRate(value) => {
                let default = match default_bytes(option) {
                    Some(default) => parseutils::av_parse_video_rate(default)?,
                    None => rational::make_q(0, 0),
                };
                rational::cmp_q(*value, default) == 0
            }
            OptValue::Color(value) => {
                let default = match default_bytes(option) {
                    Some(default) => parseutils::av_parse_color(default, -1)?,
                    None => [0; 4],
                };
                *value == default
            }
            OptValue::ChLayout(value) => {
                let default = match default_bytes(option) {
                    Some(default) => AVChannelLayout::from_string(default)?,
                    None => AVChannelLayout::default(),
                };
                value.compare(&default) == 0
            }
            OptValue::Binary(value) => {
                let default = set_string_binary(default_bytes(option))?;
                match (value, default) {
                    (None, None) => true,
                    (Some(value), Some(default)) => value == &default,
                    _ => false,
                }
            }
            OptValue::Dict(value) => {
                let default = set_string_dict(default_bytes(option))?;
                value.entries() == default.entries()
            }
            OptValue::Array(values) => {
                let default = option.array_def().and_then(|def| def.def);
                if values.is_empty() {
                    default.is_none()
                } else {
                    let value = format_array(option, values)?;
                    default == Some(value.as_slice())
                }
            }
        })
    }

    /// `av_opt_set_dict2()`: set known options and leave unknown entries in
    /// `options`, as the original consumes and replaces the dictionary.
    pub fn set_dict2(&mut self, options: &mut AVDictionary, search_flags: i32) -> Result<(), i32> {
        let entries = options.entries().to_vec();
        let mut unknown = AVDictionary::default();
        for entry in &entries {
            match self.set(&entry.key, Some(&entry.value), search_flags) {
                Ok(()) => {}
                Err(crate::error::AVERROR_OPTION_NOT_FOUND) => {
                    let _ = crate::dict::av_dict_set(
                        &mut unknown,
                        &entry.key,
                        Some(&entry.value),
                        AV_DICT_MULTIKEY,
                    );
                }
                Err(error) => return Err(error),
            }
        }
        *options = unknown;
        Ok(())
    }

    /// `av_opt_set_dict()`: set the known options and replace the dictionary
    /// with the unknown ones.
    pub fn set_dict(&mut self, options: &mut AVDictionary) -> Result<(), i32> {
        self.set_dict2(options, 0)
    }

    /// `av_opt_set_from_string()`.
    pub fn set_from_string(
        &mut self,
        mut options: &[u8],
        shorthand: Option<&[&[u8]]>,
        key_val_sep: &[u8],
        pairs_sep: &[u8],
    ) -> Result<i32, i32> {
        let empty: &[&[u8]] = &[];
        let mut shorthand = shorthand.unwrap_or(empty);
        let mut count = 0;
        while !options.is_empty() {
            let implicit = !shorthand.is_empty();
            let (key, value) = get_key_value(
                &mut options,
                key_val_sep,
                pairs_sep,
                if implicit {
                    AV_OPT_FLAG_IMPLICIT_KEY
                } else {
                    0
                },
            )?;
            if !options.is_empty() {
                options = &options[1..];
            }
            let key = match key {
                Some(key) => {
                    shorthand = &[];
                    key
                }
                None => {
                    let key = shorthand.first().copied().ok_or(AVERROR_EINVAL)?;
                    shorthand = &shorthand[1..];
                    key.to_vec()
                }
            };
            self.set(&key, Some(&value), 0)?;
            count += 1;
        }
        Ok(count)
    }

    /// `av_opt_query_ranges_default()`: one range per option, using the option's
    /// bounds and the type-specific component and string constraints.
    pub fn query_ranges_default(&self, key: &[u8], flags: i32) -> Result<AVOptionRanges, i32> {
        default_query_ranges(self, key, flags)
    }

    /// `av_opt_query_ranges()`: dispatch to the class callback, then force a
    /// single component unless `AV_OPT_MULTI_COMPONENT_RANGE` was requested.
    pub fn query_ranges(&self, key: &[u8], flags: i32) -> Result<AVOptionRanges, i32> {
        let callback = self.class.query_ranges.unwrap_or(default_query_ranges);
        let mut ranges = callback(self, key, flags)?;
        if flags & AV_OPT_MULTI_COMPONENT_RANGE == 0 {
            ranges.nb_components = 1;
        }
        Ok(ranges)
    }

    /// `av_opt_show2()`: the option listing, returned as text instead of being
    /// written through `av_log()`.
    ///
    /// Ranges come from `av_opt_query_ranges()`, including per-class
    /// `query_ranges` callbacks.
    #[must_use]
    pub fn show2(&self, req_flags: i32, rej_flags: i32) -> Vec<u8> {
        let mut output = format!("{} AVOptions:\n", self.class.class_name).into_bytes();
        self.show_options(None, req_flags, rej_flags, None, &mut output);
        output
    }

    fn show_options(
        &self,
        unit: Option<&str>,
        req_flags: i32,
        rej_flags: i32,
        parent: Option<OptionType>,
        output: &mut Vec<u8>,
    ) {
        for option in self.class.options {
            if option.flags & req_flags == 0 || option.flags & rej_flags != 0 {
                continue;
            }
            match unit {
                None if option.kind == OptionType::Const => continue,
                Some(unit) if option.kind != OptionType::Const || option.unit != Some(unit) => {
                    continue;
                }
                _ => {}
            }

            if unit.is_some() {
                output.extend_from_slice(format!("     {:<15} ", option.name).as_bytes());
            } else {
                let marker = if option.flags & AV_OPT_FLAG_FILTERING_PARAM != 0 {
                    ' '
                } else {
                    '-'
                };
                output.extend_from_slice(format!("  {marker}{:<17} ", option.name).as_bytes());
            }

            if option.kind == OptionType::Const
                && matches!(parent, Some(OptionType::Int | OptionType::Int64))
            {
                output.extend_from_slice(format!("{:<12} ", default_i64(option)).as_bytes());
            } else if let Some(description) = option_type_description(option.kind) {
                if option.is_array() {
                    output.extend_from_slice(format!("[{description:<10}]").as_bytes());
                } else {
                    output.extend_from_slice(format!("{description:<12} ").as_bytes());
                }
            } else {
                output.extend_from_slice(format!("{:<12} ", "").as_bytes());
            }

            for (flag, letter) in [
                (AV_OPT_FLAG_ENCODING_PARAM, b'E'),
                (AV_OPT_FLAG_DECODING_PARAM, b'D'),
                (AV_OPT_FLAG_FILTERING_PARAM, b'F'),
                (AV_OPT_FLAG_VIDEO_PARAM, b'V'),
                (AV_OPT_FLAG_AUDIO_PARAM, b'A'),
                (AV_OPT_FLAG_SUBTITLE_PARAM, b'S'),
                (AV_OPT_FLAG_EXPORT, b'X'),
                (AV_OPT_FLAG_READONLY, b'R'),
                (AV_OPT_FLAG_BSF_PARAM, b'B'),
                (AV_OPT_FLAG_RUNTIME_PARAM, b'T'),
                (AV_OPT_FLAG_DEPRECATED, b'P'),
            ] {
                output.push(if option.flags & flag != 0 {
                    letter
                } else {
                    b'.'
                });
            }
            if !option.help.is_empty() {
                output.push(b' ');
                output.extend_from_slice(option.help.as_bytes());
            }

            if let Ok(ranges) = self.query_ranges(option.name.as_bytes(), AV_OPT_SEARCH_FAKE_OBJ)
                && !option.is_array()
                && matches!(
                    option.kind,
                    OptionType::Int
                        | OptionType::UInt
                        | OptionType::Int64
                        | OptionType::UInt64
                        | OptionType::Double
                        | OptionType::Float
                        | OptionType::Rational
                )
            {
                for range in ranges.range.iter().take(ranges.nb_ranges as usize) {
                    output.extend_from_slice(
                        format!(
                            " (from {} to {})",
                            log_value(range.value_min),
                            log_value(range.value_max)
                        )
                        .as_bytes(),
                    );
                }
            }

            self.log_option_default(option, output);
            output.push(b'\n');
            if option.kind != OptionType::Const && option.unit.is_some() {
                self.show_options(option.unit, req_flags, rej_flags, Some(option.kind), output);
            }
        }
    }

    fn log_option_default(&self, option: &AVOption, output: &mut Vec<u8>) {
        if !option.is_array() && matches!(option.kind, OptionType::Const | OptionType::Binary) {
            return;
        }
        if option.is_array() {
            if let Some(default) = option.array_def().and_then(|def| def.def) {
                output.extend_from_slice(b" (default ");
                output.extend_from_slice(default);
                output.push(b')');
            }
            return;
        }
        if matches!(
            option.kind,
            OptionType::Color
                | OptionType::ImageSize
                | OptionType::String
                | OptionType::Dict
                | OptionType::ChLayout
                | OptionType::VideoRate
        ) && default_bytes(option).is_none()
        {
            return;
        }

        output.extend_from_slice(b" (default ");
        match option.kind {
            OptionType::Bool => output.extend_from_slice(get_bool_name(default_i64(option))),
            OptionType::Flags => {
                if let Some(flags) = self.flags_string(option.unit, default_i64(option)) {
                    output.extend_from_slice(flags.as_bytes());
                } else {
                    output
                        .extend_from_slice(format!("{:X}", default_i64(option) as u64).as_bytes());
                }
            }
            OptionType::Duration => output.extend_from_slice(&format_duration(default_i64(option))),
            OptionType::UInt | OptionType::Int | OptionType::UInt64 | OptionType::Int64 => {
                if let Some(name) = self.const_name(option.unit, default_i64(option)) {
                    output.extend_from_slice(name.as_bytes());
                } else {
                    output.extend_from_slice(log_int_value(default_i64(option)).as_bytes());
                }
            }
            OptionType::Double | OptionType::Float => {
                output.extend_from_slice(log_value(default_f64(option)).as_bytes());
            }
            OptionType::Rational => {
                let value = rational::d2q(default_f64(option), i32::MAX);
                output.extend_from_slice(format!("{}/{}", value.num, value.den).as_bytes());
            }
            OptionType::PixelFmt => output.extend_from_slice(
                pixdesc::av_get_pix_fmt_name(default_i64(option) as i32)
                    .map_or(b"none", str::as_bytes),
            ),
            OptionType::SampleFmt => output.extend_from_slice(
                samplefmt::av_get_sample_fmt_name(default_i64(option) as i32)
                    .map_or(b"none", str::as_bytes),
            ),
            OptionType::Color
            | OptionType::ImageSize
            | OptionType::String
            | OptionType::Dict
            | OptionType::VideoRate
            | OptionType::ChLayout => {
                output.push(b'"');
                output.extend_from_slice(cstr(default_bytes(option).unwrap_or_default()));
                output.push(b'"');
            }
            OptionType::Const | OptionType::Binary => {}
        }
        output.push(b')');
    }

    fn flags_string(&self, unit: Option<&str>, value: i64) -> Option<String> {
        let unit = unit?;
        let mut flags = String::new();
        for option in self.class.options {
            if option.kind == OptionType::Const
                && option.unit == Some(unit)
                && default_i64(option) & value != 0
            {
                if !flags.is_empty() {
                    flags.push('+');
                }
                flags.push_str(option.name);
            }
        }
        (!flags.is_empty()).then_some(flags)
    }

    fn const_name(&self, unit: Option<&str>, value: i64) -> Option<&'static str> {
        let unit = unit?;
        self.class
            .options
            .iter()
            .find(|option| {
                option.kind == OptionType::Const
                    && option.unit == Some(unit)
                    && default_i64(option) == value
            })
            .map(|option| option.name)
    }

    /// `av_opt_serialize()`: option values escaped with the requested
    /// separators, or `AVERROR(EINVAL)` for invalid ones.
    pub fn serialize(
        &self,
        opt_flags: i32,
        flags: i32,
        key_val_sep: u8,
        pairs_sep: u8,
    ) -> Result<Vec<u8>, i32> {
        if pairs_sep == 0
            || key_val_sep == 0
            || pairs_sep == key_val_sep
            || pairs_sep == b'\\'
            || key_val_sep == b'\\'
        {
            return Err(AVERROR_EINVAL);
        }

        let mut output = av_bprint_init(64, AV_BPRINT_SIZE_UNLIMITED);
        let mut count = 0;
        self.serialize_options(
            opt_flags,
            flags,
            key_val_sep,
            pairs_sep,
            &mut count,
            &mut output,
        )?;
        Ok(av_bprint_finalize(&mut output))
    }

    fn serialize_options(
        &self,
        opt_flags: i32,
        flags: i32,
        key_val_sep: u8,
        pairs_sep: u8,
        count: &mut usize,
        output: &mut AVBPrint,
    ) -> Result<(), i32> {
        if flags & AV_OPT_SERIALIZE_SEARCH_CHILDREN != 0 {
            for child in &self.children {
                child.serialize_options(opt_flags, flags, key_val_sep, pairs_sep, count, output)?;
            }
        }

        let special_chars = [pairs_sep, key_val_sep, 0];
        for option in self.class.options {
            if option.kind == OptionType::Const {
                continue;
            }
            if flags & AV_OPT_SERIALIZE_OPT_FLAGS_EXCLUDE != 0 {
                if flags & AV_OPT_SERIALIZE_OPT_FLAGS_EXACT != 0 {
                    if option.flags == opt_flags {
                        continue;
                    }
                } else if option.flags & opt_flags == opt_flags {
                    continue;
                }
            } else if (flags & AV_OPT_SERIALIZE_OPT_FLAGS_EXACT != 0 && option.flags != opt_flags)
                || option.flags & opt_flags != opt_flags
            {
                continue;
            }
            if flags & AV_OPT_SERIALIZE_SKIP_DEFAULTS != 0
                && matches!(self.is_set_to_default(option), Ok(true))
            {
                continue;
            }

            let Some(value) = self.get(option.name.as_bytes(), 0)? else {
                continue;
            };
            if *count > 0 {
                av_bprint_append_data(output, &[pairs_sep]);
            }
            *count += 1;
            av_bprint_escape(
                output,
                option.name.as_bytes(),
                Some(&special_chars),
                AV_ESCAPE_MODE_BACKSLASH,
                0,
            );
            av_bprint_append_data(output, &[key_val_sep]);
            av_bprint_escape(
                output,
                &value,
                Some(&special_chars),
                AV_ESCAPE_MODE_BACKSLASH,
                0,
            );
        }
        Ok(())
    }
}

fn default_query_ranges(object: &OptObject, key: &[u8], flags: i32) -> Result<AVOptionRanges, i32> {
    let Some(found) = object.find(key, None, 0, flags) else {
        return Err(crate::error::AVERROR_ENOMEM);
    };
    let option = found.option;
    if option.is_array() {
        return Err(crate::error::AVERROR_ENOSYS);
    }
    let mut range = AVOptionRange {
        str: None,
        value_min: option.min,
        value_max: option.max,
        component_min: 0.0,
        component_max: 0.0,
        is_range: 1,
    };
    match option.kind {
        OptionType::Bool
        | OptionType::Int
        | OptionType::UInt
        | OptionType::Int64
        | OptionType::UInt64
        | OptionType::PixelFmt
        | OptionType::SampleFmt
        | OptionType::Float
        | OptionType::Double
        | OptionType::Duration
        | OptionType::Color => {}
        OptionType::String => {
            range.component_min = 0.0;
            range.component_max = 0x10FFFF as f64;
            range.value_min = -1.0;
            range.value_max = i32::MAX as f64;
        }
        OptionType::Rational => {
            range.component_min = i32::MIN as f64;
            range.component_max = i32::MAX as f64;
        }
        OptionType::ImageSize => {
            range.component_min = 0.0;
            range.component_max = (i32::MAX / 128 / 8) as f64;
            range.value_min = 0.0;
            range.value_max = (i32::MAX / 8) as f64;
        }
        OptionType::VideoRate => {
            range.component_min = 1.0;
            range.component_max = i32::MAX as f64;
            range.value_min = 1.0;
            range.value_max = i32::MAX as f64;
        }
        OptionType::Const
        | OptionType::Flags
        | OptionType::Binary
        | OptionType::Dict
        | OptionType::ChLayout => return Err(crate::error::AVERROR_ENOSYS),
    }
    Ok(AVOptionRanges {
        range: vec![range],
        nb_ranges: 1,
        nb_components: 1,
    })
}

fn option_type_description(kind: OptionType) -> Option<&'static str> {
    Some(match kind {
        OptionType::Flags => "<flags>",
        OptionType::Int => "<int>",
        OptionType::Int64 => "<int64>",
        OptionType::UInt => "<unsigned>",
        OptionType::UInt64 => "<uint64>",
        OptionType::Double => "<double>",
        OptionType::Float => "<float>",
        OptionType::String => "<string>",
        OptionType::Rational => "<rational>",
        OptionType::Binary => "<binary>",
        OptionType::Dict => "<dictionary>",
        OptionType::ImageSize => "<image_size>",
        OptionType::VideoRate => "<video_rate>",
        OptionType::PixelFmt => "<pix_fmt>",
        OptionType::SampleFmt => "<sample_fmt>",
        OptionType::Duration => "<duration>",
        OptionType::Color => "<color>",
        OptionType::ChLayout => "<channel_layout>",
        OptionType::Bool => "<boolean>",
        OptionType::Const => return None,
    })
}

fn get_bool_name(value: i64) -> &'static [u8] {
    if value < 0 {
        b"auto"
    } else if value != 0 {
        b"true"
    } else {
        b"false"
    }
}

fn log_int_value(value: i64) -> String {
    if value == i64::from(i32::MAX) {
        "INT_MAX".into()
    } else if value == i64::from(i32::MIN) {
        "INT_MIN".into()
    } else if value == i64::from(u32::MAX) {
        "UINT32_MAX".into()
    } else if value == i64::MAX {
        "I64_MAX".into()
    } else if value == i64::MIN {
        "I64_MIN".into()
    } else {
        value.to_string()
    }
}

fn log_value(value: f64) -> String {
    if value == f64::from(i32::MAX) {
        "INT_MAX".into()
    } else if value == f64::from(i32::MIN) {
        "INT_MIN".into()
    } else if value == f64::from(u32::MAX) {
        "UINT32_MAX".into()
    } else if value == i64::MAX as f64 {
        "I64_MAX".into()
    } else if value == i64::MIN as f64 {
        "I64_MIN".into()
    } else if value == f64::from(f32::MAX) {
        "FLT_MAX".into()
    } else if value == f64::from(f32::MIN_POSITIVE) {
        "FLT_MIN".into()
    } else if value == -f64::from(f32::MAX) {
        "-FLT_MAX".into()
    } else if value == -f64::from(f32::MIN_POSITIVE) {
        "-FLT_MIN".into()
    } else if value == f64::MAX {
        "DBL_MAX".into()
    } else if value == f64::MIN_POSITIVE {
        "DBL_MIN".into()
    } else if value == -f64::MAX {
        "-DBL_MAX".into()
    } else if value == -f64::MIN_POSITIVE {
        "-DBL_MIN".into()
    } else {
        format_g(value)
    }
}

/// The default `%g` conversion: six significant digits, trailing zeros
/// removed, and scientific notation outside `[1e-4, 1e6)`.
fn format_g(value: f64) -> String {
    if value.is_nan() {
        return "nan".into();
    }
    if value.is_infinite() {
        return if value < 0.0 { "-inf" } else { "inf" }.into();
    }
    if value == 0.0 {
        return if value.is_sign_negative() {
            "-0".into()
        } else {
            "0".into()
        };
    }

    let scientific = format!("{value:.5e}");
    let (mantissa, exponent) = scientific.split_once('e').unwrap();
    let exponent: i32 = exponent.parse().unwrap();
    if (-4..6).contains(&exponent) {
        let precision = (5 - exponent).max(0) as usize;
        let mut fixed = format!("{value:.precision$}");
        trim_trailing_zeros(&mut fixed);
        fixed
    } else {
        let mut mantissa = mantissa.to_string();
        trim_trailing_zeros(&mut mantissa);
        let sign = if exponent < 0 { '-' } else { '+' };
        format!("{mantissa}e{sign}{:02}", exponent.abs())
    }
}

fn trim_trailing_zeros(value: &mut String) {
    if value.contains('.') {
        while value.ends_with('0') {
            value.pop();
        }
        if value.ends_with('.') {
            value.pop();
        }
    }
}

fn hex_uppercase(value: &[u8]) -> Vec<u8> {
    const DIGITS: &[u8; 16] = b"0123456789ABCDEF";
    let mut result = Vec::with_capacity(value.len() * 2);
    for byte in value {
        result.push(DIGITS[(byte >> 4) as usize]);
        result.push(DIGITS[(byte & 15) as usize]);
    }
    result
}

fn format_duration(value: i64) -> Vec<u8> {
    let mut buffer = if value < 0 {
        format!("{}", value)
    } else if value > 3_600_000_000 {
        format!(
            "{}:{:02}:{:02}.{:06}",
            value / 3_600_000_000,
            (value / 60_000_000) % 60,
            (value / 1_000_000) % 60,
            value % 1_000_000
        )
    } else if value > 60_000_000 {
        format!(
            "{}:{:02}.{:06}",
            value / 60_000_000,
            (value / 1_000_000) % 60,
            value % 1_000_000
        )
    } else {
        format!("{}.{:06}", value / 1_000_000, value % 1_000_000)
    };
    while buffer.ends_with('0') {
        buffer.pop();
    }
    if buffer.ends_with('.') {
        buffer.pop();
    }
    buffer.into_bytes()
}

fn format_array_element(value: &OptValue, allow_null: bool) -> Result<Option<Vec<u8>>, i32> {
    match value {
        OptValue::String(value) => Ok(match value {
            None if allow_null => None,
            None => Some(Vec::new()),
            Some(value) => Some(value.clone()),
        }),
        OptValue::Binary(value) => Ok(match value {
            None if allow_null => None,
            None => Some(Vec::new()),
            Some(value) => Some(hex_uppercase(value)),
        }),
        OptValue::Dict(value) => crate::dict::av_dict_get_string(value, b'=', b':').map(Some),
        _ => Ok(Some(format_option_value(value))),
    }
}

fn format_array(option: &AVOption, values: &[OptValue]) -> Result<Vec<u8>, i32> {
    let sep = option.array_def().map_or(b',', AVOptionArrayDef::separator);
    let mut output = Vec::new();
    for (index, value) in values.iter().enumerate() {
        let value = format_array_element(value, false)?.unwrap_or_default();
        if index > 0 {
            output.push(sep);
        }
        for byte in value {
            if byte == sep || byte == b'\\' {
                output.push(b'\\');
            }
            output.push(byte);
        }
    }
    Ok(output)
}

fn format_option_value(value: &OptValue) -> Vec<u8> {
    match value {
        OptValue::Flags(value) => format!("0x{value:08X}").into_bytes(),
        OptValue::Int(value) => value.to_string().into_bytes(),
        OptValue::UInt(value) => value.to_string().into_bytes(),
        OptValue::Int64(value) => value.to_string().into_bytes(),
        OptValue::UInt64(value) => value.to_string().into_bytes(),
        OptValue::Float(value) => format!("{value:.6}").into_bytes(),
        OptValue::Double(value) => format!("{value:.6}").into_bytes(),
        OptValue::Rational(value) | OptValue::VideoRate(value) => {
            format!("{}/{}", value.num, value.den).into_bytes()
        }
        OptValue::Bool(value) => get_bool_name(i64::from(*value)).to_vec(),
        OptValue::ImageSize(value) => format!("{}x{}", value[0], value[1]).into_bytes(),
        OptValue::PixelFmt(value) => pixdesc::av_get_pix_fmt_name(*value)
            .map_or_else(|| b"none".to_vec(), |name| name.as_bytes().to_vec()),
        OptValue::SampleFmt(value) => samplefmt::av_get_sample_fmt_name(*value)
            .map_or_else(|| b"none".to_vec(), |name| name.as_bytes().to_vec()),
        OptValue::Duration(value) => format_duration(*value),
        OptValue::Color(value) => format!(
            "0x{:02x}{:02x}{:02x}{:02x}",
            value[0], value[1], value[2], value[3]
        )
        .into_bytes(),
        OptValue::ChLayout(value) => value.describe().unwrap_or_default(),
        OptValue::String(value) => value.clone().unwrap_or_default(),
        OptValue::Binary(_) | OptValue::Dict(_) | OptValue::Array(_) => Vec::new(),
    }
}

/// `av_opt_get_key_value()` over a byte slice.
///
/// The returned key is `None` when an implicit key was allowed and no key was
/// present. `options` is advanced to the pair separator or the end.
pub fn get_key_value(
    options: &mut &[u8],
    key_val_sep: &[u8],
    pairs_sep: &[u8],
    flags: u32,
) -> Result<(Option<Vec<u8>>, Vec<u8>), i32> {
    let mut rest = *options;
    let key = get_key(&mut rest, key_val_sep);
    if key.is_err() && flags & AV_OPT_FLAG_IMPLICIT_KEY == 0 {
        return Err(AVERROR_EINVAL);
    }
    let value = crate::avstring::av_get_token(&mut rest, pairs_sep);
    *options = rest;
    Ok((key.ok(), value))
}

fn get_key(options: &mut &[u8], delimiters: &[u8]) -> Result<Vec<u8>, i32> {
    let mut index = 0;
    while options
        .get(index)
        .is_some_and(|byte| matches!(byte, b' ' | b'\n' | b'\t' | b'\r'))
    {
        index += 1;
    }
    let start = index;
    while options.get(index).is_some_and(|byte| is_key_char(*byte)) {
        index += 1;
    }
    let end = index;
    while options
        .get(index)
        .is_some_and(|byte| matches!(byte, b' ' | b'\n' | b'\t' | b'\r'))
    {
        index += 1;
    }
    if !options
        .get(index)
        .is_some_and(|byte| delimiters.contains(byte))
    {
        return Err(AVERROR_EINVAL);
    }
    index += 1;
    let key = options[start..end].to_vec();
    *options = &options[index..];
    Ok(key)
}

fn is_key_char(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte.is_ascii_digit() || matches!(byte, b'-' | b'_' | b'/' | b'.')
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

    static CHILD_OPTIONS: [AVOption; 4] = [
        AVOption {
            name: "ci",
            help: "child int",
            offset: 0,
            kind: OptionType::Int,
            default: OptionDefault::Int(5),
            min: -10.0,
            max: 10.0,
            flags: 0,
            unit: None,
        },
        AVOption {
            name: "cf",
            help: "child flags",
            offset: 1,
            kind: OptionType::Flags,
            default: OptionDefault::Int(1),
            min: -1.0,
            max: u32::MAX as f64,
            flags: 0,
            unit: Some("child_flags"),
        },
        AVOption {
            name: "ca",
            help: "child flag a",
            offset: 0,
            kind: OptionType::Const,
            default: OptionDefault::Int(1),
            min: 0.0,
            max: 0.0,
            flags: 0,
            unit: Some("child_flags"),
        },
        AVOption {
            name: "cb",
            help: "child flag b",
            offset: 0,
            kind: OptionType::Const,
            default: OptionDefault::Int(4),
            min: 0.0,
            max: 0.0,
            flags: 0,
            unit: Some("child_flags"),
        },
    ];
    static CHILD_CLASS: AVClass = AVClass {
        class_name: "OptChild",
        options: &CHILD_OPTIONS,
        child_classes: &[],
        query_ranges: None,
    };
    static PARENT_CHILDREN: [&AVClass; 1] = [&CHILD_CLASS];
    static PARENT_OPTIONS: [AVOption; 17] = [
        AVOption {
            name: "i",
            help: "int",
            offset: 0,
            kind: OptionType::Int,
            default: OptionDefault::Int(7),
            min: -10.0,
            max: 10.0,
            flags: AV_OPT_FLAG_ENCODING_PARAM,
            unit: None,
        },
        AVOption {
            name: "name",
            help: "string",
            offset: 1,
            kind: OptionType::String,
            default: OptionDefault::Bytes(Some(b"def")),
            min: 0.0,
            max: 0.0,
            flags: 0,
            unit: None,
        },
        AVOption {
            name: "ch",
            help: "channel layout",
            offset: 2,
            kind: OptionType::ChLayout,
            default: OptionDefault::Bytes(Some(b"stereo")),
            min: 0.0,
            max: 0.0,
            flags: 0,
            unit: None,
        },
        AVOption {
            name: "flag",
            help: "flags",
            offset: 3,
            kind: OptionType::Flags,
            default: OptionDefault::Int(1),
            min: -1.0,
            max: u32::MAX as f64,
            flags: 0,
            unit: Some("parent_flags"),
        },
        AVOption {
            name: "ro",
            help: "read only",
            offset: 4,
            kind: OptionType::Int,
            default: OptionDefault::Int(3),
            min: i32::MIN as f64,
            max: i32::MAX as f64,
            flags: AV_OPT_FLAG_READONLY,
            unit: None,
        },
        AVOption {
            name: "dict",
            help: "dictionary",
            offset: 5,
            kind: OptionType::Dict,
            default: OptionDefault::Bytes(Some(b"a=1:b=2")),
            min: 0.0,
            max: 0.0,
            flags: 0,
            unit: None,
        },
        AVOption {
            name: "bin",
            help: "binary",
            offset: 6,
            kind: OptionType::Binary,
            default: OptionDefault::None,
            min: 0.0,
            max: 0.0,
            flags: 0,
            unit: None,
        },
        AVOption {
            name: "bool",
            help: "bool",
            offset: 7,
            kind: OptionType::Bool,
            default: OptionDefault::Int(-1),
            min: -1.0,
            max: 1.0,
            flags: 0,
            unit: None,
        },
        AVOption {
            name: "dur",
            help: "duration",
            offset: 8,
            kind: OptionType::Duration,
            default: OptionDefault::Int(500_000),
            min: 0.0,
            max: 10_000_000.0,
            flags: 0,
            unit: None,
        },
        AVOption {
            name: "color",
            help: "color",
            offset: 9,
            kind: OptionType::Color,
            default: OptionDefault::Bytes(Some(b"0x11223344")),
            min: 0.0,
            max: 0.0,
            flags: 0,
            unit: None,
        },
        AVOption {
            name: "size",
            help: "image size",
            offset: 10,
            kind: OptionType::ImageSize,
            default: OptionDefault::Bytes(Some(b"320x240")),
            min: 0.0,
            max: 0.0,
            flags: 0,
            unit: None,
        },
        AVOption {
            name: "vr",
            help: "video rate",
            offset: 11,
            kind: OptionType::VideoRate,
            default: OptionDefault::Bytes(Some(b"25")),
            min: 0.0,
            max: 1000.0,
            flags: 0,
            unit: None,
        },
        AVOption {
            name: "pa",
            help: "parent flag a",
            offset: 0,
            kind: OptionType::Const,
            default: OptionDefault::Int(1),
            min: 0.0,
            max: 0.0,
            flags: 0,
            unit: Some("parent_flags"),
        },
        AVOption {
            name: "pb",
            help: "parent flag b",
            offset: 0,
            kind: OptionType::Const,
            default: OptionDefault::Int(4),
            min: 0.0,
            max: 0.0,
            flags: 0,
            unit: Some("parent_flags"),
        },
        AVOption {
            name: "plain",
            help: "plain int",
            offset: 12,
            kind: OptionType::Int,
            default: OptionDefault::Int(0),
            min: -100.0,
            max: 100.0,
            flags: AV_OPT_FLAG_DECODING_PARAM,
            unit: None,
        },
        AVOption {
            name: "pix",
            help: "pixel format",
            offset: 13,
            kind: OptionType::PixelFmt,
            default: OptionDefault::Int(0),
            min: -1.0,
            max: 300.0,
            flags: 0,
            unit: None,
        },
        AVOption {
            name: "smp",
            help: "sample format",
            offset: 14,
            kind: OptionType::SampleFmt,
            default: OptionDefault::Int(1),
            min: -1.0,
            max: 20.0,
            flags: 0,
            unit: None,
        },
    ];
    static PARENT_CLASS: AVClass = AVClass {
        class_name: "OptParent",
        options: &PARENT_OPTIONS,
        child_classes: &PARENT_CHILDREN,
        query_ranges: None,
    };

    fn parent() -> OptObject {
        let mut object = OptObject::with_defaults(&PARENT_CLASS);
        object.add_child(OptObject::with_defaults(&CHILD_CLASS));
        object
    }

    #[test]
    fn class_defaults_and_lookup_match_the_tables() {
        let object = parent();
        assert_eq!(object.get_int(b"i", 0), Ok(7));
        assert_eq!(
            object.get(b"name", 0).unwrap().as_deref(),
            Some(b"def".as_slice())
        );
        assert_eq!(
            object.get(b"ch", 0).unwrap().as_deref(),
            Some(b"stereo".as_slice())
        );
        assert_eq!(
            object.get(b"dict", 0).unwrap().as_deref(),
            Some(b"a=1:b=2".as_slice())
        );
        assert_eq!(
            object.get(b"bool", 0).unwrap().as_deref(),
            Some(b"auto".as_slice())
        );
        assert_eq!(
            object.get(b"size", 0).unwrap().as_deref(),
            Some(b"320x240".as_slice())
        );
        assert_eq!(
            object.get(b"vr", 0).unwrap().as_deref(),
            Some(b"25/1".as_slice())
        );
        assert_eq!(
            object.get(b"color", 0).unwrap().as_deref(),
            Some(b"0x11223344".as_slice())
        );
        assert_eq!(
            object.get(b"flag", 0).unwrap().as_deref(),
            Some(b"0x00000001".as_slice())
        );
        assert_eq!(
            object
                .get_chlayout(b"ch", 0)
                .unwrap()
                .compare(&AVChannelLayout::default_for(2)),
            0
        );

        let found = object.find(b"i", None, 0, 0).unwrap();
        assert_eq!(found.class.class_name, "OptParent");
        assert_eq!(found.option.name, "i");
        assert!(object.find(b"ci", None, 0, 0).is_none());
        let found = object.find(b"ci", None, 0, AV_OPT_SEARCH_CHILDREN).unwrap();
        assert_eq!(found.class.class_name, "OptChild");
        let fake = object
            .find(
                b"ci",
                None,
                0,
                AV_OPT_SEARCH_CHILDREN | AV_OPT_SEARCH_FAKE_OBJ,
            )
            .unwrap();
        assert_eq!(fake.class.class_name, "OptChild");

        let mut names = Vec::new();
        let mut option = object.next_option(None);
        while let Some(current) = option {
            names.push(current.name);
            option = object.next_option(Some(current));
        }
        assert_eq!(names.first(), Some(&"i"));
        assert_eq!(names.last(), Some(&"smp"));
        assert_eq!(names.len(), PARENT_OPTIONS.len());

        let mut index = 0;
        assert_eq!(
            object.child_class_iterate(&mut index).unwrap().class_name,
            "OptChild"
        );
        assert!(object.child_class_iterate(&mut index).is_none());
        assert_eq!(object.children().len(), 1);
    }

    #[test]
    fn class_set_get_defaults_and_flags_match_the_original() {
        let mut object = parent();
        assert_eq!(object.set(b"i", Some(b"5"), 0), Ok(()));
        assert_eq!(object.get_int(b"i", 0), Ok(5));
        assert_eq!(object.set(b"i", Some(b"11"), 0), Err(AVERROR_ERANGE));
        assert_eq!(object.set(b"ro", Some(b"1"), 0), Err(AVERROR_EINVAL));
        assert_eq!(
            object.set(b"missing", Some(b"1"), 0),
            Err(crate::error::AVERROR_OPTION_NOT_FOUND)
        );
        assert_eq!(object.set(b"name", Some(b"hello"), 0), Ok(()));
        assert_eq!(
            object.get(b"name", 0).unwrap().as_deref(),
            Some(b"hello".as_slice())
        );
        assert_eq!(object.set(b"bin", Some(b"0102"), 0), Ok(()));
        assert_eq!(
            object.get(b"bin", 0).unwrap().as_deref(),
            Some(b"0102".as_slice())
        );
        assert_eq!(object.set(b"dict", Some(b"x=3"), 0), Ok(()));
        assert_eq!(
            object.get(b"dict", 0).unwrap().as_deref(),
            Some(b"x=3".as_slice())
        );
        assert_eq!(object.set(b"flag", Some(b"+pb"), 0), Ok(()));
        assert_eq!(object.flag_is_set(b"flag", b"pa"), 1);
        assert_eq!(object.flag_is_set(b"flag", b"pb"), 4);
        assert_eq!(object.flag_is_set(b"flag", b"missing"), 0);
        assert_eq!(object.set(b"bool", Some(b"yes"), 0), Ok(()));
        assert_eq!(
            object.get(b"bool", 0).unwrap().as_deref(),
            Some(b"true".as_slice())
        );
        assert_eq!(
            object
                .set(b"size", Some(b"640x480"), 0)
                .map(|()| object.get(b"size", 0).unwrap()),
            Ok(Some(b"640x480".to_vec()))
        );
        assert_eq!(object.get_int(b"size", 0), Err(AVERROR_EINVAL));

        assert_eq!(
            object.set(b"ci", Some(b"9"), AV_OPT_SEARCH_CHILDREN),
            Ok(())
        );
        assert_eq!(object.get_int(b"ci", AV_OPT_SEARCH_CHILDREN), Ok(9));
        assert_eq!(
            object.get_int(b"ci", 0),
            Err(crate::error::AVERROR_OPTION_NOT_FOUND)
        );

        assert_eq!(object.get_int(b"i", 0), Ok(5));
        object.set_defaults2(AV_OPT_FLAG_ENCODING_PARAM, AV_OPT_FLAG_ENCODING_PARAM);
        assert_eq!(object.get_int(b"i", 0), Ok(7));
        assert_eq!(object.get_int(b"plain", 0), Ok(0));

        object.set(b"i", Some(b"5"), 0).unwrap();
        assert!(!object.is_set_to_default(&PARENT_OPTIONS[0]).unwrap());
        object.set(b"i", Some(b"7"), 0).unwrap();
        object.set(b"name", Some(b"def"), 0).unwrap();
        object.set(b"dict", Some(b"a=1:b=2"), 0).unwrap();
        assert!(object.is_set_to_default(&PARENT_OPTIONS[0]).unwrap());
        assert!(object.is_set_to_default(&PARENT_OPTIONS[1]).unwrap());
        assert!(object.is_set_to_default(&PARENT_OPTIONS[2]).unwrap());
        assert!(object.is_set_to_default(&PARENT_OPTIONS[5]).unwrap());
        // Const options have no value and are always reported as default.
        assert!(object.is_set_to_default(&PARENT_OPTIONS[12]).unwrap());

        assert_eq!(object.is_set_to_default_by_name(b"i", 0), Ok(true));
        assert_eq!(
            object.is_set_to_default_by_name(b"missing", 0),
            Err(crate::error::AVERROR_OPTION_NOT_FOUND)
        );
        assert_eq!(
            object.is_set_to_default_by_name(b"ci", 0),
            Err(crate::error::AVERROR_OPTION_NOT_FOUND)
        );
        assert_eq!(
            object.is_set_to_default_by_name(b"ci", AV_OPT_SEARCH_CHILDREN),
            Ok(false)
        );
        object
            .set(b"ci", Some(b"5"), AV_OPT_SEARCH_CHILDREN)
            .unwrap();
        assert_eq!(
            object.is_set_to_default_by_name(b"ci", AV_OPT_SEARCH_CHILDREN),
            Ok(true)
        );
        assert_eq!(
            object.is_set_to_default_by_name(b"i", AV_OPT_SEARCH_FAKE_OBJ),
            Err(AVERROR_EINVAL)
        );
    }

    #[test]
    fn typed_set_get_helpers_convert_and_check_types() {
        let mut object = parent();

        assert_eq!(object.set_int(b"i", 5, 0), Ok(()));
        assert_eq!(object.get_int(b"i", 0), Ok(5));
        assert_eq!(object.set_int(b"i", 11, 0), Err(AVERROR_ERANGE));
        assert_eq!(object.set_double(b"i", 5.5, 0), Ok(()));
        assert_eq!(object.get_int(b"i", 0), Ok(6));

        assert_eq!(object.set_int(b"vr", 5, 0), Ok(()));
        assert_eq!(
            object.get(b"vr", 0).unwrap().as_deref(),
            Some(b"5/1".as_slice())
        );
        assert_eq!(object.set_double(b"vr", 12.5, 0), Ok(()));
        assert_eq!(
            object.get(b"vr", 0).unwrap().as_deref(),
            Some(b"25/2".as_slice())
        );
        // `read_number()` has no VIDEO_RATE case, so the plain getter rejects
        // it even though the typed video-rate getter is an alias of `get_q()`.
        assert_eq!(object.get_int(b"vr", 0), Err(AVERROR_EINVAL));
        assert_eq!(object.get_video_rate(b"vr", 0), Err(AVERROR_EINVAL));
        assert_eq!(
            object.set_q(b"vr", rational::make_q(24000, 1001), 0),
            Ok(())
        );
        assert_eq!(
            object.get(b"vr", 0).unwrap().as_deref(),
            Some(b"24000/1001".as_slice())
        );
        assert_eq!(object.get_video_rate(b"vr", 0), Err(AVERROR_EINVAL));

        assert_eq!(object.set_q(b"i", rational::make_q(7, 2), 0), Ok(()));
        assert_eq!(object.get_int(b"i", 0), Ok(4));

        assert_eq!(object.set_pixel_fmt(b"pix", 2, 0), Ok(()));
        assert_eq!(object.get_pixel_fmt(b"pix", 0), Ok(2));
        assert_eq!(
            object.get(b"pix", 0).unwrap().as_deref(),
            Some(b"rgb24".as_slice())
        );
        assert_eq!(object.set_pixel_fmt(b"pix", 300, 0), Err(AVERROR_ERANGE));
        assert_eq!(object.set_pixel_fmt(b"i", 2, 0), Err(AVERROR_EINVAL));

        assert_eq!(object.set_sample_fmt(b"smp", 3, 0), Ok(()));
        assert_eq!(object.get_sample_fmt(b"smp", 0), Ok(3));
        assert_eq!(object.set_sample_fmt(b"smp", 20, 0), Err(AVERROR_ERANGE));

        assert_eq!(object.set_image_size(b"size", 640, 480, 0), Ok(()));
        assert_eq!(object.get_image_size(b"size", 0), Ok([640, 480]));
        assert_eq!(
            object.set_image_size(b"size", -1, 5, 0),
            Err(AVERROR_EINVAL)
        );
        assert_eq!(object.get_int(b"size", 0), Err(AVERROR_EINVAL));

        assert_eq!(object.set_bin(b"bin", Some(b"\x00\xff\x10"), 0), Ok(()));
        assert_eq!(
            object.get(b"bin", 0).unwrap().as_deref(),
            Some(b"00FF10".as_slice())
        );
        assert_eq!(object.set_bin(b"bin", None, 0), Ok(()));
        assert_eq!(
            object.get(b"bin", 0).unwrap().as_deref(),
            Some(b"".as_slice())
        );
        assert_eq!(object.set_bin(b"i", Some(b"00"), 0), Err(AVERROR_EINVAL));

        let dictionary = set_string_dict(Some(b"x=3:y=4")).unwrap();
        assert_eq!(object.set_dict_val(b"dict", Some(&dictionary), 0), Ok(()));
        assert_eq!(
            object.get(b"dict", 0).unwrap().as_deref(),
            Some(b"x=3:y=4".as_slice())
        );
        assert_eq!(object.set_dict_val(b"dict", None, 0), Ok(()));
        assert_eq!(
            object.get(b"dict", 0).unwrap().as_deref(),
            Some(b"".as_slice())
        );
        assert_eq!(
            object.set_dict_val(b"i", Some(&dictionary), 0),
            Err(AVERROR_EINVAL)
        );
    }

    #[test]
    fn generic_float_formatting_uses_six_significant_digits() {
        assert_eq!(format_g(0.0), "0");
        assert_eq!(format_g(-0.0), "-0");
        assert_eq!(format_g(1.5), "1.5");
        assert_eq!(format_g(-10.0), "-10");
        assert_eq!(format_g(100_000.0), "100000");
        assert_eq!(format_g(0.0001), "0.0001");
        assert_eq!(format_g(1_000_000.0), "1e+06");
        assert_eq!(format_g(0.00001), "1e-05");
        assert_eq!(format_g(1_234_567.0), "1.23457e+06");
        assert_eq!(format_g(f64::INFINITY), "inf");
        assert_eq!(format_g(f64::NAN), "nan");
    }

    #[test]
    fn class_channel_layout_copy_and_free_match_the_original() {
        let mut object = parent();
        let layout = AVChannelLayout::from_string(b"5.1").unwrap();
        object.set_chlayout(b"ch", &layout, 0).unwrap();
        assert_eq!(object.get_chlayout(b"ch", 0).unwrap().compare(&layout), 0);
        assert_eq!(
            object.get(b"ch", 0).unwrap().as_deref(),
            Some(b"5.1".as_slice())
        );
        assert!(object.set_chlayout(b"i", &layout, 0).is_err());

        let mut copy = OptObject::new(&PARENT_CLASS);
        copy.copy_from(&object).unwrap();
        object.free();
        assert_eq!(
            copy.get(b"name", 0).unwrap().as_deref(),
            Some(b"def".as_slice())
        );
        assert_eq!(copy.get_chlayout(b"ch", 0).unwrap().compare(&layout), 0);
        assert_eq!(object.get(b"name", 0).unwrap(), Some(Vec::new()));
        assert_eq!(
            object.get(b"ch", 0).unwrap().as_deref(),
            Some(b"0 channels".as_slice())
        );
        let mut other = OptObject::new(&CHILD_CLASS);
        assert_eq!(other.copy_from(&copy), Err(AVERROR_EINVAL));
    }

    #[test]
    fn class_dict_and_from_string_parsing_match_the_original() {
        let mut object = parent();
        let mut dict = AVDictionary::default();
        crate::dict::av_dict_set(&mut dict, b"i", Some(b"4"), 0);
        crate::dict::av_dict_set(&mut dict, b"unknown", Some(b"x"), 0);
        object.set_dict2(&mut dict, 0).unwrap();
        assert_eq!(object.get_int(b"i", 0), Ok(4));
        assert_eq!(dict.entries().len(), 1);
        assert_eq!(dict.entries()[0].key, b"unknown");

        let mut object = parent();
        let mut dict = AVDictionary::default();
        crate::dict::av_dict_set(&mut dict, b"i", Some(b"4"), 0);
        object.set_dict(&mut dict).unwrap();
        assert_eq!(object.get_int(b"i", 0), Ok(4));
        assert!(dict.entries().is_empty());

        let mut object = parent();
        let shorthand: [&[u8]; 2] = [b"i", b"name"];
        let count = object
            .set_from_string(b"3:hi", Some(&shorthand), b"=", b":")
            .unwrap();
        assert_eq!(count, 2);
        assert_eq!(object.get_int(b"i", 0), Ok(3));
        assert_eq!(
            object.get(b"name", 0).unwrap().as_deref(),
            Some(b"hi".as_slice())
        );

        let mut rest: &[u8] = b" key = value ";
        let (key, value) = get_key_value(&mut rest, b"=", b",", 0).unwrap();
        assert_eq!(key.as_deref(), Some(b"key".as_slice()));
        assert_eq!(value, b"value");
        assert!(rest.is_empty());

        let mut rest: &[u8] = b"name=hello,i=2";
        let (key, value) = get_key_value(&mut rest, b"=", b",", 0).unwrap();
        assert_eq!(key.as_deref(), Some(b"name".as_slice()));
        assert_eq!(value, b"hello");
        assert_eq!(rest, b",i=2");

        let mut rest: &[u8] = b"plain";
        assert_eq!(get_key_value(&mut rest, b"=", b",", 0), Err(AVERROR_EINVAL));
        let mut rest: &[u8] = b"plain";
        let (key, value) = get_key_value(&mut rest, b"=", b",", AV_OPT_FLAG_IMPLICIT_KEY).unwrap();
        assert!(key.is_none());
        assert_eq!(value, b"plain");
    }
}
