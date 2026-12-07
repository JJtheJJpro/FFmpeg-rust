//! Miscellaneous value parsing.
//!
//! Rust counterpart of `libavutil/parseutils.c`: ratio, video size/rate and
//! color parsing, `av_small_strptime()`, `av_timegm()`, `av_parse_time()` and
//! `av_find_info_tag()`.
//!
//! Random colors use a randomly seeded hasher instead of `av_get_random_seed()`
//! from the unported `random_seed.c`. Like `bprint`'s `strftime`, the
//! `av_parse_time()` entry point is only available on the recorded Windows
//! target because its local-time and current-date branches use the Windows
//! CRT; its UTC and duration branches need no platform support.
//!
//! The original files are licensed under the GNU Lesser General Public License;
//! see `libavutil/parseutils.c` in the original tree for the full notice.

use std::hash::{BuildHasher, Hasher};

use crate::avstring::{av_isspace, av_strcasecmp, av_strncasecmp, cstr};
use crate::error::{AVERROR_EINVAL, AVERROR_ERANGE};
use crate::eval;
use crate::rational::{Rational, d2q, make_q, reduce};

const VIDEO_SIZE_ABBRS: [(&str, i32, i32); 55] = [
    ("ntsc", 720, 480),
    ("pal", 720, 576),
    ("qntsc", 352, 240),
    ("qpal", 352, 288),
    ("sntsc", 640, 480),
    ("spal", 768, 576),
    ("film", 352, 240),
    ("ntsc-film", 352, 240),
    ("sqcif", 128, 96),
    ("qcif", 176, 144),
    ("cif", 352, 288),
    ("4cif", 704, 576),
    ("16cif", 1408, 1152),
    ("qqvga", 160, 120),
    ("qvga", 320, 240),
    ("vga", 640, 480),
    ("svga", 800, 600),
    ("xga", 1024, 768),
    ("uxga", 1600, 1200),
    ("qxga", 2048, 1536),
    ("sxga", 1280, 1024),
    ("qsxga", 2560, 2048),
    ("hsxga", 5120, 4096),
    ("wvga", 852, 480),
    ("wxga", 1366, 768),
    ("wsxga", 1600, 1024),
    ("wuxga", 1920, 1200),
    ("woxga", 2560, 1600),
    ("wqhd", 2560, 1440),
    ("wqsxga", 3200, 2048),
    ("wquxga", 3840, 2400),
    ("whsxga", 6400, 4096),
    ("whuxga", 7680, 4800),
    ("cga", 320, 200),
    ("ega", 640, 350),
    ("hd480", 852, 480),
    ("hd720", 1280, 720),
    ("hd1080", 1920, 1080),
    ("quadhd", 2560, 1440),
    ("2k", 2048, 1080),
    ("2kdci", 2048, 1080),
    ("2kflat", 1998, 1080),
    ("2kscope", 2048, 858),
    ("4k", 4096, 2160),
    ("4kdci", 4096, 2160),
    ("4kflat", 3996, 2160),
    ("4kscope", 4096, 1716),
    ("nhd", 640, 360),
    ("hqvga", 240, 160),
    ("wqvga", 400, 240),
    ("fwqvga", 432, 240),
    ("hvga", 480, 320),
    ("qhd", 960, 540),
    ("uhd2160", 3840, 2160),
    ("uhd4320", 7680, 4320),
];

const VIDEO_RATE_ABBRS: [(&str, i32, i32); 8] = [
    ("ntsc", 30000, 1001),
    ("pal", 25, 1),
    ("qntsc", 30000, 1001),
    ("qpal", 25, 1),
    ("sntsc", 30000, 1001),
    ("spal", 25, 1),
    ("film", 24, 1),
    ("ntsc-film", 24000, 1001),
];

const COLOR_TABLE: [(&str, [u8; 3]); 140] = [
    ("AliceBlue", [0xF0, 0xF8, 0xFF]),
    ("AntiqueWhite", [0xFA, 0xEB, 0xD7]),
    ("Aqua", [0x00, 0xFF, 0xFF]),
    ("Aquamarine", [0x7F, 0xFF, 0xD4]),
    ("Azure", [0xF0, 0xFF, 0xFF]),
    ("Beige", [0xF5, 0xF5, 0xDC]),
    ("Bisque", [0xFF, 0xE4, 0xC4]),
    ("Black", [0x00, 0x00, 0x00]),
    ("BlanchedAlmond", [0xFF, 0xEB, 0xCD]),
    ("Blue", [0x00, 0x00, 0xFF]),
    ("BlueViolet", [0x8A, 0x2B, 0xE2]),
    ("Brown", [0xA5, 0x2A, 0x2A]),
    ("BurlyWood", [0xDE, 0xB8, 0x87]),
    ("CadetBlue", [0x5F, 0x9E, 0xA0]),
    ("Chartreuse", [0x7F, 0xFF, 0x00]),
    ("Chocolate", [0xD2, 0x69, 0x1E]),
    ("Coral", [0xFF, 0x7F, 0x50]),
    ("CornflowerBlue", [0x64, 0x95, 0xED]),
    ("Cornsilk", [0xFF, 0xF8, 0xDC]),
    ("Crimson", [0xDC, 0x14, 0x3C]),
    ("Cyan", [0x00, 0xFF, 0xFF]),
    ("DarkBlue", [0x00, 0x00, 0x8B]),
    ("DarkCyan", [0x00, 0x8B, 0x8B]),
    ("DarkGoldenRod", [0xB8, 0x86, 0x0B]),
    ("DarkGray", [0xA9, 0xA9, 0xA9]),
    ("DarkGreen", [0x00, 0x64, 0x00]),
    ("DarkKhaki", [0xBD, 0xB7, 0x6B]),
    ("DarkMagenta", [0x8B, 0x00, 0x8B]),
    ("DarkOliveGreen", [0x55, 0x6B, 0x2F]),
    ("Darkorange", [0xFF, 0x8C, 0x00]),
    ("DarkOrchid", [0x99, 0x32, 0xCC]),
    ("DarkRed", [0x8B, 0x00, 0x00]),
    ("DarkSalmon", [0xE9, 0x96, 0x7A]),
    ("DarkSeaGreen", [0x8F, 0xBC, 0x8F]),
    ("DarkSlateBlue", [0x48, 0x3D, 0x8B]),
    ("DarkSlateGray", [0x2F, 0x4F, 0x4F]),
    ("DarkTurquoise", [0x00, 0xCE, 0xD1]),
    ("DarkViolet", [0x94, 0x00, 0xD3]),
    ("DeepPink", [0xFF, 0x14, 0x93]),
    ("DeepSkyBlue", [0x00, 0xBF, 0xFF]),
    ("DimGray", [0x69, 0x69, 0x69]),
    ("DodgerBlue", [0x1E, 0x90, 0xFF]),
    ("FireBrick", [0xB2, 0x22, 0x22]),
    ("FloralWhite", [0xFF, 0xFA, 0xF0]),
    ("ForestGreen", [0x22, 0x8B, 0x22]),
    ("Fuchsia", [0xFF, 0x00, 0xFF]),
    ("Gainsboro", [0xDC, 0xDC, 0xDC]),
    ("GhostWhite", [0xF8, 0xF8, 0xFF]),
    ("Gold", [0xFF, 0xD7, 0x00]),
    ("GoldenRod", [0xDA, 0xA5, 0x20]),
    ("Gray", [0x80, 0x80, 0x80]),
    ("Green", [0x00, 0x80, 0x00]),
    ("GreenYellow", [0xAD, 0xFF, 0x2F]),
    ("HoneyDew", [0xF0, 0xFF, 0xF0]),
    ("HotPink", [0xFF, 0x69, 0xB4]),
    ("IndianRed", [0xCD, 0x5C, 0x5C]),
    ("Indigo", [0x4B, 0x00, 0x82]),
    ("Ivory", [0xFF, 0xFF, 0xF0]),
    ("Khaki", [0xF0, 0xE6, 0x8C]),
    ("Lavender", [0xE6, 0xE6, 0xFA]),
    ("LavenderBlush", [0xFF, 0xF0, 0xF5]),
    ("LawnGreen", [0x7C, 0xFC, 0x00]),
    ("LemonChiffon", [0xFF, 0xFA, 0xCD]),
    ("LightBlue", [0xAD, 0xD8, 0xE6]),
    ("LightCoral", [0xF0, 0x80, 0x80]),
    ("LightCyan", [0xE0, 0xFF, 0xFF]),
    ("LightGoldenRodYellow", [0xFA, 0xFA, 0xD2]),
    ("LightGreen", [0x90, 0xEE, 0x90]),
    ("LightGrey", [0xD3, 0xD3, 0xD3]),
    ("LightPink", [0xFF, 0xB6, 0xC1]),
    ("LightSalmon", [0xFF, 0xA0, 0x7A]),
    ("LightSeaGreen", [0x20, 0xB2, 0xAA]),
    ("LightSkyBlue", [0x87, 0xCE, 0xFA]),
    ("LightSlateGray", [0x77, 0x88, 0x99]),
    ("LightSteelBlue", [0xB0, 0xC4, 0xDE]),
    ("LightYellow", [0xFF, 0xFF, 0xE0]),
    ("Lime", [0x00, 0xFF, 0x00]),
    ("LimeGreen", [0x32, 0xCD, 0x32]),
    ("Linen", [0xFA, 0xF0, 0xE6]),
    ("Magenta", [0xFF, 0x00, 0xFF]),
    ("Maroon", [0x80, 0x00, 0x00]),
    ("MediumAquaMarine", [0x66, 0xCD, 0xAA]),
    ("MediumBlue", [0x00, 0x00, 0xCD]),
    ("MediumOrchid", [0xBA, 0x55, 0xD3]),
    ("MediumPurple", [0x93, 0x70, 0xD8]),
    ("MediumSeaGreen", [0x3C, 0xB3, 0x71]),
    ("MediumSlateBlue", [0x7B, 0x68, 0xEE]),
    ("MediumSpringGreen", [0x00, 0xFA, 0x9A]),
    ("MediumTurquoise", [0x48, 0xD1, 0xCC]),
    ("MediumVioletRed", [0xC7, 0x15, 0x85]),
    ("MidnightBlue", [0x19, 0x19, 0x70]),
    ("MintCream", [0xF5, 0xFF, 0xFA]),
    ("MistyRose", [0xFF, 0xE4, 0xE1]),
    ("Moccasin", [0xFF, 0xE4, 0xB5]),
    ("NavajoWhite", [0xFF, 0xDE, 0xAD]),
    ("Navy", [0x00, 0x00, 0x80]),
    ("OldLace", [0xFD, 0xF5, 0xE6]),
    ("Olive", [0x80, 0x80, 0x00]),
    ("OliveDrab", [0x6B, 0x8E, 0x23]),
    ("Orange", [0xFF, 0xA5, 0x00]),
    ("OrangeRed", [0xFF, 0x45, 0x00]),
    ("Orchid", [0xDA, 0x70, 0xD6]),
    ("PaleGoldenRod", [0xEE, 0xE8, 0xAA]),
    ("PaleGreen", [0x98, 0xFB, 0x98]),
    ("PaleTurquoise", [0xAF, 0xEE, 0xEE]),
    ("PaleVioletRed", [0xD8, 0x70, 0x93]),
    ("PapayaWhip", [0xFF, 0xEF, 0xD5]),
    ("PeachPuff", [0xFF, 0xDA, 0xB9]),
    ("Peru", [0xCD, 0x85, 0x3F]),
    ("Pink", [0xFF, 0xC0, 0xCB]),
    ("Plum", [0xDD, 0xA0, 0xDD]),
    ("PowderBlue", [0xB0, 0xE0, 0xE6]),
    ("Purple", [0x80, 0x00, 0x80]),
    ("Red", [0xFF, 0x00, 0x00]),
    ("RosyBrown", [0xBC, 0x8F, 0x8F]),
    ("RoyalBlue", [0x41, 0x69, 0xE1]),
    ("SaddleBrown", [0x8B, 0x45, 0x13]),
    ("Salmon", [0xFA, 0x80, 0x72]),
    ("SandyBrown", [0xF4, 0xA4, 0x60]),
    ("SeaGreen", [0x2E, 0x8B, 0x57]),
    ("SeaShell", [0xFF, 0xF5, 0xEE]),
    ("Sienna", [0xA0, 0x52, 0x2D]),
    ("Silver", [0xC0, 0xC0, 0xC0]),
    ("SkyBlue", [0x87, 0xCE, 0xEB]),
    ("SlateBlue", [0x6A, 0x5A, 0xCD]),
    ("SlateGray", [0x70, 0x80, 0x90]),
    ("Snow", [0xFF, 0xFA, 0xFA]),
    ("SpringGreen", [0x00, 0xFF, 0x7F]),
    ("SteelBlue", [0x46, 0x82, 0xB4]),
    ("Tan", [0xD2, 0xB4, 0x8C]),
    ("Teal", [0x00, 0x80, 0x80]),
    ("Thistle", [0xD8, 0xBF, 0xD8]),
    ("Tomato", [0xFF, 0x63, 0x47]),
    ("Turquoise", [0x40, 0xE0, 0xD0]),
    ("Violet", [0xEE, 0x82, 0xEE]),
    ("Wheat", [0xF5, 0xDE, 0xB3]),
    ("White", [0xFF, 0xFF, 0xFF]),
    ("WhiteSmoke", [0xF5, 0xF5, 0xF5]),
    ("Yellow", [0xFF, 0xFF, 0x00]),
    ("YellowGreen", [0x9A, 0xCD, 0x32]),
];

fn clamp_i32(value: i64) -> i32 {
    value.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
}

/// Leading whitespace, an optional sign and decimal digits, as `%d` or
/// `strtol(..., 10)` read them. Returns the signed value and end offset.
fn scan_signed_decimal(s: &[u8], start: usize) -> Option<(i64, usize)> {
    let mut index = start;
    while s
        .get(index)
        .is_some_and(|byte| av_isspace(i32::from(*byte)))
    {
        index += 1;
    }
    let negative = s.get(index) == Some(&b'-');
    if matches!(s.get(index), Some(b'+' | b'-')) {
        index += 1;
    }
    let digits = index;
    let mut value = 0i64;
    while let Some(digit) = s.get(index).filter(|byte| byte.is_ascii_digit()) {
        value = value
            .saturating_mul(10)
            .saturating_add(i64::from(*digit - b'0'));
        index += 1;
    }
    if index == digits {
        return None;
    }
    Some((if negative { -value } else { value }, index))
}

/// The `%d` part of `sscanf("%d:%d%c")`.
fn scan_decimal(s: &[u8], start: usize) -> Option<(i32, usize)> {
    let (value, end) = scan_signed_decimal(s, start)?;
    Some((clamp_i32(value), end))
}

/// `sscanf(str, "%d:%d%c") == 2`: exactly two integers around a colon and
/// nothing after the second one.
fn scan_ratio(s: &[u8]) -> Option<Rational> {
    let (num, index) = scan_decimal(s, 0)?;
    if s.get(index) != Some(&b':') {
        return None;
    }
    let (den, end) = scan_decimal(s, index + 1)?;
    (end == s.len()).then_some(make_q(num, den))
}

/// `strtol(str, &tail, 10)` with the recorded build's 32-bit `long`.
fn scan_long(s: &[u8], start: usize) -> (i32, usize) {
    match scan_signed_decimal(s, start) {
        Some((value, end)) => (clamp_i32(value), end),
        None => (0, start),
    }
}

/// `strtoul(str, &tail, 16)` for the values the color parser accepts.
///
/// Returns the value and the end offset, or `0` when no hex digits were read.
fn scan_hex(s: &[u8]) -> (u32, usize) {
    let mut index = 0;
    while s
        .get(index)
        .is_some_and(|byte| av_isspace(i32::from(*byte)))
    {
        index += 1;
    }
    let negative = s.get(index) == Some(&b'-');
    if matches!(s.get(index), Some(b'+' | b'-')) {
        index += 1;
    }
    if s.get(index..index + 2)
        .is_some_and(|prefix| prefix == b"0x" || prefix == b"0X")
    {
        index += 2;
    }
    let digits = index;
    let mut value = 0u32;
    while let Some(digit) = s.get(index).and_then(|byte| (*byte as char).to_digit(16)) {
        value = value.wrapping_mul(16).wrapping_add(digit);
        index += 1;
    }
    if index == digits {
        (0, 0)
    } else {
        (
            if negative {
                value.wrapping_neg()
            } else {
                value
            },
            index,
        )
    }
}

/// A random 32-bit value for the `random` and `bikeshed` color names.
fn random_rgba() -> u32 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);

    let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
    hasher.write_u64(COUNTER.fetch_add(1, Ordering::Relaxed));
    hasher.finish() as u32
}

fn parse_alpha(alpha: &[u8]) -> Result<u8, i32> {
    if alpha.starts_with(b"0x") {
        let (value, end) = scan_hex(alpha);
        if end == 0 || end != alpha.len() || value > 255 {
            return Err(AVERROR_EINVAL);
        }
        return Ok(value as u8);
    }

    let (value, end) = eval::strtod_decimal(alpha);
    if end == 0 || end != alpha.len() || !(0.0..=1.0).contains(&value) {
        return Err(AVERROR_EINVAL);
    }
    Ok((255.0 * value) as u8)
}

/// `av_parse_ratio()`: parse `num:den` or an expression, then reduce to `max`.
pub fn av_parse_ratio(s: &[u8], max: i32) -> Result<Rational, i32> {
    let s = cstr(s);
    if let Some(q) = scan_ratio(s) {
        let mut num = q.num;
        let mut den = q.den;
        reduce(
            &mut num,
            &mut den,
            i64::from(q.num),
            i64::from(q.den),
            i64::from(max),
        );
        return Ok(make_q(num, den));
    }

    let value = eval::av_expr_parse_and_eval(s, &[], &[], &[], &[], &[], &[], &mut ())?;
    Ok(d2q(value, max))
}

/// `av_parse_video_size()`: an abbreviation, or `WIDTHxHEIGHT`.
///
/// The separator is any single byte after the width, as in the original.
pub fn av_parse_video_size(s: &[u8]) -> Result<(i32, i32), i32> {
    let s = cstr(s);
    if let Some((_, width, height)) = VIDEO_SIZE_ABBRS
        .iter()
        .find(|(name, _, _)| name.as_bytes() == s)
    {
        return Ok((*width, *height));
    }

    let (width, mut index) = scan_long(s, 0);
    if index < s.len() {
        index += 1;
    }
    let (height, end) = scan_long(s, index);
    if end < s.len() || width <= 0 || height <= 0 {
        return Err(AVERROR_EINVAL);
    }
    Ok((width, height))
}

/// `av_parse_video_rate()`: an abbreviation, a ratio, or an expression.
pub fn av_parse_video_rate(s: &[u8]) -> Result<Rational, i32> {
    let s = cstr(s);
    if let Some((_, num, den)) = VIDEO_RATE_ABBRS
        .iter()
        .find(|(name, _, _)| name.as_bytes() == s)
    {
        return Ok(make_q(*num, *den));
    }

    let mut rate = av_parse_ratio(s, 1_001_000)?;
    if rate.num == 0 || rate.den == 0 {
        rate = av_parse_ratio(s, i32::MAX)?;
    }
    if rate.num <= 0 || rate.den <= 0 {
        return Err(AVERROR_EINVAL);
    }
    Ok(rate)
}

/// `av_parse_color()`: parse `#RRGGBB[AA]`, `0xRRGGBB[AA]`, a known color
/// name, or `random`, with an optional `@alpha` suffix.
pub fn av_parse_color(color_string: &[u8], slen: i32) -> Result<[u8; 4], i32> {
    let color_string = cstr(color_string);
    let hex_offset = if color_string.first() == Some(&b'#') {
        1
    } else if color_string.starts_with(b"0x") {
        2
    } else {
        0
    };
    let slen = if slen < 0 {
        color_string.len() as i32
    } else {
        slen
    };

    // av_strlcpy(color_string2, color_string + hex_offset, min(slen - hex_offset + 1, 128))
    let copy_limit = (slen - hex_offset as i32 + 1).clamp(0, 128) as usize;
    let source = color_string.get(hex_offset..).unwrap_or(&[]);
    let copied = &source[..source.len().min(copy_limit.saturating_sub(1))];
    let (color, alpha) = match copied.iter().position(|byte| *byte == b'@') {
        Some(at) => (&copied[..at], Some(&copied[at + 1..])),
        None => (copied, None),
    };

    let len = color.len();
    let mut rgba = [0u8; 4];
    rgba[3] = 255;

    if color.eq_ignore_ascii_case(b"random") || color.eq_ignore_ascii_case(b"bikeshed") {
        rgba = random_rgba().to_be_bytes();
    } else if hex_offset != 0 || color.iter().all(u8::is_ascii_hexdigit) {
        let (mut value, end) = scan_hex(color);
        if end != len || (len != 6 && len != 8) {
            return Err(AVERROR_EINVAL);
        }
        if len == 8 {
            rgba[3] = value as u8;
            value >>= 8;
        }
        rgba[0] = (value >> 16) as u8;
        rgba[1] = (value >> 8) as u8;
        rgba[2] = value as u8;
    } else {
        let (_, rgb) = COLOR_TABLE
            .iter()
            .find(|(name, _)| name.as_bytes().eq_ignore_ascii_case(color))
            .ok_or(AVERROR_EINVAL)?;
        rgba[..3].copy_from_slice(rgb);
    }

    if let Some(alpha) = alpha {
        rgba[3] = parse_alpha(alpha)?;
    }
    Ok(rgba)
}

/// `av_get_known_color_name()`: the name and RGB value at `index`.
#[must_use]
pub fn av_get_known_color_name(index: i32) -> Option<(&'static str, [u8; 3])> {
    let index = usize::try_from(index).ok()?;
    COLOR_TABLE.get(index).copied()
}

const MONTHS: [&[u8]; 12] = [
    b"january",
    b"february",
    b"march",
    b"april",
    b"may",
    b"june",
    b"july",
    b"august",
    b"september",
    b"october",
    b"november",
    b"december",
];

/// The C runtime's `struct tm` on the recorded Windows target.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tm {
    pub tm_sec: i32,
    pub tm_min: i32,
    pub tm_hour: i32,
    pub tm_mday: i32,
    pub tm_mon: i32,
    pub tm_year: i32,
    pub tm_wday: i32,
    pub tm_yday: i32,
    pub tm_isdst: i32,
}

/// `date_get_num()`: up to `len_max` decimal digits in `n_min..=n_max`.
fn date_get_num(
    s: &[u8],
    mut index: usize,
    n_min: i32,
    n_max: i32,
    len_max: usize,
) -> Option<(i32, usize)> {
    let start = index;
    let mut value = 0i32;
    for _ in 0..len_max {
        let Some(digit) = s.get(index).filter(|byte| byte.is_ascii_digit()) else {
            break;
        };
        value = value * 10 + i32::from(*digit - b'0');
        index += 1;
    }
    if index == start || value < n_min || value > n_max {
        return None;
    }
    Some((value, index))
}

/// `date_get_month()`: a three-letter month prefix and any full-name suffix.
fn date_get_month(s: &[u8], mut index: usize) -> Option<(usize, usize)> {
    for (month, name) in MONTHS.iter().enumerate() {
        if av_strncasecmp(&s[index..], name, 3) != 0 {
            continue;
        }
        index += 3;
        let suffix = &name[3..];
        if !suffix.is_empty() && av_strncasecmp(&s[index..], suffix, suffix.len()) == 0 {
            index += suffix.len();
        }
        return Some((month, index));
    }
    None
}

/// `av_small_strptime()`: parse `fmt` from `p` into `dt`.
///
/// Whitespace in the format consumes any run of whitespace, including none.
/// Returns the unparsed tail, or `None` on a mismatch.
pub fn av_small_strptime<'a>(p: &'a [u8], fmt: &[u8], dt: &mut Tm) -> Option<&'a [u8]> {
    let p = cstr(p);
    let fmt = cstr(fmt);
    let mut index = 0;
    let mut fmt_index = 0;

    while let Some(&c) = fmt.get(fmt_index) {
        fmt_index += 1;
        if c != b'%' {
            if av_isspace(i32::from(c)) {
                while p
                    .get(index)
                    .is_some_and(|byte| av_isspace(i32::from(*byte)))
                {
                    index += 1;
                }
            } else if p.get(index) != Some(&c) {
                return None;
            } else {
                index += 1;
            }
            continue;
        }

        let c = *fmt.get(fmt_index)?;
        fmt_index += 1;
        match c {
            b'H' | b'J' => {
                let (value, next) = date_get_num(
                    p,
                    index,
                    0,
                    if c == b'H' { 23 } else { i32::MAX },
                    if c == b'H' { 2 } else { 4 },
                )?;
                dt.tm_hour = value;
                index = next;
            }
            b'M' => {
                let (value, next) = date_get_num(p, index, 0, 59, 2)?;
                dt.tm_min = value;
                index = next;
            }
            b'S' => {
                let (value, next) = date_get_num(p, index, 0, 59, 2)?;
                dt.tm_sec = value;
                index = next;
            }
            b'Y' => {
                let (value, next) = date_get_num(p, index, 0, 9999, 4)?;
                dt.tm_year = value - 1900;
                index = next;
            }
            b'm' => {
                let (value, next) = date_get_num(p, index, 1, 12, 2)?;
                dt.tm_mon = value - 1;
                index = next;
            }
            b'd' => {
                let (value, next) = date_get_num(p, index, 1, 31, 2)?;
                dt.tm_mday = value;
                index = next;
            }
            b'T' => {
                let tail = av_small_strptime(&p[index..], b"%H:%M:%S", dt)?;
                index = p.len() - tail.len();
            }
            b'b' | b'B' | b'h' => {
                let (month, next) = date_get_month(p, index)?;
                dt.tm_mon = month as i32;
                index = next;
            }
            b'%' => {
                if p.get(index) != Some(&b'%') {
                    return None;
                }
                index += 1;
            }
            _ => return None,
        }
    }

    Some(&p[index..])
}

/// `av_timegm()`: seconds since the epoch for a broken-down UTC time.
pub fn av_timegm(tm: &Tm) -> i64 {
    let mut year = i64::from(tm.tm_year) + 1900;
    let mut month = i64::from(tm.tm_mon) + 1;
    let day = i64::from(tm.tm_mday);

    if month < 3 {
        month += 12;
        year -= 1;
    }

    let mut time = 86_400
        * (day + (153 * month - 457) / 5 + 365 * year + year / 4 - year / 100 + year / 400
            - 719_469);
    time += 3_600 * i64::from(tm.tm_hour) + 60 * i64::from(tm.tm_min) + i64::from(tm.tm_sec);
    time
}

/// `strtoll(p, &tail, 10)` with overflow reported separately.
fn scan_i64_decimal(s: &[u8]) -> Option<(i64, usize, bool)> {
    let mut index = 0;
    while s
        .get(index)
        .is_some_and(|byte| av_isspace(i32::from(*byte)))
    {
        index += 1;
    }
    let negative = s.get(index) == Some(&b'-');
    if matches!(s.get(index), Some(b'+' | b'-')) {
        index += 1;
    }
    let digits = index;
    let mut magnitude = 0u128;
    while let Some(digit) = s.get(index).filter(|byte| byte.is_ascii_digit()) {
        magnitude = magnitude
            .saturating_mul(10)
            .saturating_add(u128::from(*digit - b'0'));
        index += 1;
    }
    if index == digits {
        return None;
    }

    let limit = if negative {
        i64::MAX as u128 + 1
    } else {
        i64::MAX as u128
    };
    let overflow = magnitude > limit;
    let value = if overflow {
        if negative { i64::MIN } else { i64::MAX }
    } else if negative {
        if magnitude == i64::MAX as u128 + 1 {
            i64::MIN
        } else {
            -(magnitude as i64)
        }
    } else {
        magnitude as i64
    };
    Some((value, index, overflow))
}

#[cfg(windows)]
mod crt {
    use super::Tm;

    unsafe extern "C" {
        #[link_name = "_localtime64_s"]
        fn localtime_s(tm: *mut Tm, time: *const i64) -> i32;
        #[link_name = "_gmtime64_s"]
        fn gmtime_s(tm: *mut Tm, time: *const i64) -> i32;
        #[link_name = "_mktime64"]
        fn mktime(tm: *mut Tm) -> i64;
    }

    /// `localtime_r()` into a fresh `Tm`.
    pub fn localtime(seconds: i64) -> Option<Tm> {
        let mut tm = Tm::default();
        // SAFETY: `tm` is a live, correctly laid-out `struct tm`, and `seconds`
        // is a live `time_t` for the duration of the call.
        (unsafe { localtime_s(&mut tm, &seconds) } == 0).then_some(tm)
    }

    /// `gmtime_r()` into a fresh `Tm`.
    pub fn gmtime(seconds: i64) -> Option<Tm> {
        let mut tm = Tm::default();
        // SAFETY: as in `localtime`.
        (unsafe { gmtime_s(&mut tm, &seconds) } == 0).then_some(tm)
    }

    /// `mktime()`, which also normalizes `tm` in place.
    pub fn mktime_local(tm: &mut Tm) -> i64 {
        // SAFETY: `tm` is a live, correctly laid-out `struct tm`.
        unsafe { mktime(tm) }
    }
}

/// `av_gettime()` on the microsecond clock used by `av_parse_time()`.
#[cfg(windows)]
fn current_micros() -> i64 {
    use std::time::{SystemTime, UNIX_EPOCH};

    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_micros() as i64)
}

/// `av_parse_time()`: parse a timestamp or duration into microseconds.
///
/// Durations accept `HH:MM:SS`, `MM:SS`, seconds, and optional `ms`, `us` or
/// `s` suffixes. Timestamps accept the date forms in `av_parse_time()`, an
/// optional `T`, `Z`/`z` or a numeric timezone offset; without a timezone the
/// Windows CRT's local time is used. `now` returns the current time.
#[cfg(windows)]
pub fn av_parse_time(timestr: &[u8], duration: bool) -> Result<i64, i32> {
    const DATE_FMT: [&[u8]; 2] = [b"%Y - %m - %d", b"%Y%m%d"];
    const TIME_FMT: [&[u8]; 2] = [b"%H:%M:%S", b"%H%M%S"];
    const TZ_FMT: [&[u8]; 3] = [b"%H:%M", b"%H%M", b"%H"];

    let timestr = cstr(timestr);
    let now64 = if duration { 0 } else { current_micros() };
    let now = now64 / 1_000_000;
    let mut dt = Tm::default();
    let mut today = false;
    let mut negative = false;
    let mut microseconds = 0i64;
    let mut suffix = 1_000_000i64;
    let mut p = timestr;
    let mut q = None;
    let mut t = 0i64;

    if !duration {
        if av_strcasecmp(timestr, b"now") == 0 {
            return Ok(now64);
        }

        for fmt in DATE_FMT {
            q = av_small_strptime(p, fmt, &mut dt);
            if q.is_some() {
                break;
            }
        }
        if let Some(rest) = q {
            p = rest;
        } else {
            today = true;
        }

        if matches!(p.first(), Some(b'T' | b't')) {
            p = &p[1..];
        } else {
            while p.first().is_some_and(|byte| av_isspace(i32::from(*byte))) {
                p = &p[1..];
            }
        }

        for fmt in TIME_FMT {
            q = av_small_strptime(p, fmt, &mut dt);
            if q.is_some() {
                break;
            }
        }
    } else {
        if p.first() == Some(&b'-') {
            negative = true;
            p = &p[1..];
        }
        q = av_small_strptime(p, b"%J:%M:%S", &mut dt);
        if q.is_none() {
            q = av_small_strptime(p, b"%M:%S", &mut dt);
            dt.tm_hour = 0;
        }
        if let Some(rest) = q {
            t = 3_600 * i64::from(dt.tm_hour) + 60 * i64::from(dt.tm_min) + i64::from(dt.tm_sec);
            q = Some(rest);
        } else {
            let (value, end, overflow) = scan_i64_decimal(p).ok_or(AVERROR_EINVAL)?;
            if overflow {
                return Err(AVERROR_ERANGE);
            }
            t = value;
            q = Some(&p[end..]);
        }
    }

    let mut q = q.ok_or(AVERROR_EINVAL)?;

    if q.first() == Some(&b'.') {
        q = &q[1..];
        let mut n = 100_000i64;
        while n >= 1 {
            let Some(digit) = q.first().filter(|byte| byte.is_ascii_digit()) else {
                break;
            };
            microseconds += n * i64::from(*digit - b'0');
            q = &q[1..];
            n /= 10;
        }
        while q.first().is_some_and(|byte| byte.is_ascii_digit()) {
            q = &q[1..];
        }
    }

    if duration {
        if q.starts_with(b"ms") {
            suffix = 1_000;
            microseconds /= 1_000;
            q = &q[2..];
        } else if q.starts_with(b"us") {
            suffix = 1;
            microseconds = 0;
            q = &q[2..];
        } else if q.first() == Some(&b's') {
            q = &q[1..];
        }
    } else {
        let mut is_utc = matches!(q.first(), Some(b'Z' | b'z'));
        let mut tzoffset = 0i64;
        if is_utc {
            q = &q[1..];
        }
        if !today && !is_utc && matches!(q.first(), Some(b'+' | b'-')) {
            let sign = if q[0] == b'+' { -1 } else { 1 };
            q = &q[1..];
            let mut tz = Tm::default();
            let mut tz_rest = None;
            for fmt in TZ_FMT {
                tz_rest = av_small_strptime(q, fmt, &mut tz);
                if tz_rest.is_some() {
                    break;
                }
            }
            q = tz_rest.ok_or(AVERROR_EINVAL)?;
            tzoffset = sign * i64::from(tz.tm_hour * 60 + tz.tm_min) * 60;
            is_utc = true;
        }
        if today {
            let mut current = if is_utc {
                crt::gmtime(now)
            } else {
                crt::localtime(now)
            }
            .ok_or(AVERROR_EINVAL)?;
            current.tm_hour = dt.tm_hour;
            current.tm_min = dt.tm_min;
            current.tm_sec = dt.tm_sec;
            dt = current;
        }
        dt.tm_isdst = if is_utc { 0 } else { -1 };
        t = if is_utc {
            av_timegm(&dt)
        } else {
            crt::mktime_local(&mut dt)
        };
        t += tzoffset;
    }

    if !q.is_empty() {
        return Err(AVERROR_EINVAL);
    }

    if i64::MAX / suffix < t || t < i64::MIN / suffix {
        return Err(AVERROR_ERANGE);
    }
    t *= suffix;
    if i64::MAX - microseconds < t {
        return Err(AVERROR_ERANGE);
    }
    t += microseconds;
    if t == i64::MIN && negative {
        return Err(AVERROR_ERANGE);
    }
    Ok(if negative { -t } else { t })
}

/// `av_find_info_tag()`: write the value of `tag1` from an info string.
///
/// The value is truncated to `arg.len() - 1` bytes and `+` becomes a space;
/// the last parameter's value is left in `arg` even when no tag matches.
pub fn av_find_info_tag(arg: &mut [u8], tag1: &[u8], info: &[u8]) -> bool {
    let info = cstr(info);
    let tag1 = cstr(tag1);
    let mut p = usize::from(info.first() == Some(&b'?'));

    loop {
        let mut tag = Vec::new();
        while let Some(&byte) = info.get(p) {
            if byte == b'=' || byte == b'&' {
                break;
            }
            if tag.len() < 127 {
                tag.push(byte);
            }
            p += 1;
        }

        if !arg.is_empty() {
            arg[0] = 0;
        }
        let mut written = 0;
        if info.get(p) == Some(&b'=') {
            p += 1;
            while let Some(&byte) = info.get(p) {
                if byte == b'&' {
                    break;
                }
                if written + 1 < arg.len() {
                    arg[written] = if byte == b'+' { b' ' } else { byte };
                    written += 1;
                }
                p += 1;
            }
            if !arg.is_empty() {
                arg[written] = 0;
            }
        }

        if tag == tag1 {
            return true;
        }
        if info.get(p) != Some(&b'&') {
            return false;
        }
        p += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ratios_use_colons_then_expressions() {
        assert_eq!(av_parse_ratio(b"16:9", 1000), Ok(make_q(16, 9)));
        assert_eq!(
            av_parse_ratio(b"30000/1001", 1_001_000),
            Ok(make_q(30000, 1001))
        );
        assert_eq!(av_parse_ratio(b"2.5", 1000), Ok(make_q(5, 2)));
        assert_eq!(av_parse_ratio(b"1e3", 1000), Ok(make_q(1000, 1)));
        assert_eq!(av_parse_ratio(b"16:9 ", 1000), Err(AVERROR_EINVAL));
        assert_eq!(av_parse_ratio(b"16:9x", 1000), Err(AVERROR_EINVAL));
        assert_eq!(av_parse_ratio(b"abc", 1000), Err(AVERROR_EINVAL));
    }

    #[test]
    fn video_sizes_accept_abbreviations_and_one_separator() {
        assert_eq!(av_parse_video_size(b"vga"), Ok((640, 480)));
        assert_eq!(av_parse_video_size(b"1920x1080"), Ok((1920, 1080)));
        assert_eq!(av_parse_video_size(b"1920:1080"), Ok((1920, 1080)));
        assert_eq!(av_parse_video_size(b"1920 1080"), Ok((1920, 1080)));
        assert_eq!(av_parse_video_size(b"1920x1080x"), Err(AVERROR_EINVAL));
        assert_eq!(av_parse_video_size(b"1920"), Err(AVERROR_EINVAL));
        assert_eq!(av_parse_video_size(b"0x100"), Err(AVERROR_EINVAL));
    }

    #[test]
    fn video_rates_accept_abbreviations_ratios_and_decimals() {
        assert_eq!(av_parse_video_rate(b"ntsc"), Ok(make_q(30000, 1001)));
        assert_eq!(av_parse_video_rate(b"film"), Ok(make_q(24, 1)));
        assert_eq!(av_parse_video_rate(b"25"), Ok(make_q(25, 1)));
        assert_eq!(av_parse_video_rate(b"30000/1001"), Ok(make_q(30000, 1001)));
        assert_eq!(av_parse_video_rate(b"0"), Err(AVERROR_EINVAL));
        assert_eq!(av_parse_video_rate(b"abc"), Err(AVERROR_EINVAL));
    }

    #[test]
    fn colors_accept_names_hex_and_alpha() {
        assert_eq!(av_parse_color(b"red", -1), Ok([255, 0, 0, 255]));
        assert_eq!(
            av_parse_color(b"AliceBlue", -1),
            Ok([0xF0, 0xF8, 0xFF, 255])
        );
        assert_eq!(av_parse_color(b"#102030", -1), Ok([0x10, 0x20, 0x30, 255]));
        assert_eq!(
            av_parse_color(b"0x10203040", -1),
            Ok([0x10, 0x20, 0x30, 0x40])
        );
        assert_eq!(
            av_parse_color(b"#102030@0.5", -1),
            Ok([0x10, 0x20, 0x30, 127])
        );
        assert_eq!(
            av_parse_color(b"#102030@0x80", -1),
            Ok([0x10, 0x20, 0x30, 0x80])
        );
        assert_eq!(av_parse_color(b"nope", -1), Err(AVERROR_EINVAL));
        assert_eq!(av_parse_color(b"#10203", -1), Err(AVERROR_EINVAL));
        assert_eq!(av_parse_color(b"#102030@1.5", -1), Err(AVERROR_EINVAL));
        assert_eq!(av_parse_color(b"#102030@0x100", -1), Err(AVERROR_EINVAL));
        assert_eq!(av_parse_color(b"#-ff000", -1), Ok([0xF0, 0x10, 0x00, 255]));
        assert_eq!(av_parse_color(b"#+ff0000", -1), Err(AVERROR_EINVAL));
    }

    #[test]
    fn small_strptime_handles_every_directive() {
        let mut tm = Tm::default();
        assert_eq!(
            av_small_strptime(b"2024-02-29", b"%Y-%m-%d", &mut tm),
            Some(b"".as_slice())
        );
        assert_eq!(
            tm,
            Tm {
                tm_year: 124,
                tm_mon: 1,
                tm_mday: 29,
                ..Tm::default()
            }
        );

        let mut tm = Tm::default();
        assert_eq!(
            av_small_strptime(b"12:34:56 rest", b"%T", &mut tm),
            Some(b" rest".as_slice())
        );
        assert_eq!((tm.tm_hour, tm.tm_min, tm.tm_sec), (12, 34, 56));

        let mut tm = Tm::default();
        assert_eq!(
            av_small_strptime(b"February 29", b"%B %d", &mut tm),
            Some(b"".as_slice())
        );
        assert_eq!(tm.tm_mon, 1);
        assert_eq!(
            av_small_strptime(b"Sep", b"%h", &mut tm),
            Some(b"".as_slice())
        );
        assert_eq!(tm.tm_mon, 8);

        let mut tm = Tm::default();
        assert_eq!(
            av_small_strptime(b"   2024", b" %Y", &mut tm),
            Some(b"".as_slice())
        );
        assert_eq!(
            av_small_strptime(b"2024%", b"%Y%%", &mut tm),
            Some(b"".as_slice())
        );
        assert_eq!(av_small_strptime(b"24", b"%H", &mut tm), None);
        assert_eq!(av_small_strptime(b"2024", b"%Y%", &mut tm), None);
        assert_eq!(av_small_strptime(b"2024", b"%q", &mut tm), None);
    }

    #[test]
    fn timegm_matches_civil_days() {
        let tm = Tm {
            tm_year: 70,
            tm_mday: 1,
            ..Tm::default()
        };
        assert_eq!(av_timegm(&tm), 0);
        let tm = Tm {
            tm_year: 69,
            tm_mon: 11,
            tm_mday: 31,
            ..Tm::default()
        };
        assert_eq!(av_timegm(&tm), -86_400);
        let tm = Tm {
            tm_year: 100,
            tm_mon: 1,
            tm_mday: 29,
            tm_hour: 12,
            ..Tm::default()
        };
        assert_eq!(av_timegm(&tm), 951_825_600);
    }

    #[cfg(windows)]
    #[test]
    fn parse_time_handles_durations_and_utc_timestamps() {
        assert_eq!(av_parse_time(b"01:02:03", true), Ok(3_723_000_000));
        assert_eq!(av_parse_time(b"1:2:3.5", true), Ok(3_723_500_000));
        assert_eq!(av_parse_time(b"12:34", true), Ok(754_000_000));
        assert_eq!(av_parse_time(b"1.5", true), Ok(1_500_000));
        assert_eq!(av_parse_time(b"-1.5", true), Ok(-1_500_000));
        assert_eq!(av_parse_time(b"1.5ms", true), Ok(1_500));
        assert_eq!(av_parse_time(b"1.5us", true), Ok(1));
        assert_eq!(av_parse_time(b"1.5s", true), Ok(1_500_000));
        assert_eq!(av_parse_time(b"bad", true), Err(AVERROR_EINVAL));
        assert_eq!(
            av_parse_time(b"9223372036854775808", true),
            Err(AVERROR_ERANGE)
        );

        let tm = Tm {
            tm_year: 124,
            tm_mon: 1,
            tm_mday: 29,
            tm_hour: 12,
            tm_min: 34,
            tm_sec: 56,
            ..Tm::default()
        };
        let utc = av_timegm(&tm) * 1_000_000;
        assert_eq!(av_parse_time(b"2024-02-29T12:34:56Z", false), Ok(utc));
        assert_eq!(av_parse_time(b"20240229T123456Z", false), Ok(utc));
        assert_eq!(
            av_parse_time(b"2024-02-29T12:34:56.5Z", false),
            Ok(utc + 500_000)
        );
        assert_eq!(
            av_parse_time(b"2024-02-29T12:34:56+02:00", false),
            Ok(utc - 7_200_000_000)
        );
        assert_eq!(
            av_parse_time(b"2024-02-29T12:34:56Zx", false),
            Err(AVERROR_EINVAL)
        );
    }

    #[cfg(windows)]
    #[test]
    fn parse_time_uses_now_and_the_crt_local_time() {
        use std::time::{SystemTime, UNIX_EPOCH};

        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_micros() as i64;
        let parsed = av_parse_time(b"now", false).unwrap();
        assert!((parsed - now).abs() < 10_000_000);

        let parsed = av_parse_time(b"12:34:56", false).unwrap();
        let tm = crt::localtime(parsed / 1_000_000).unwrap();
        assert_eq!((tm.tm_hour, tm.tm_min, tm.tm_sec), (12, 34, 56));

        let parsed = av_parse_time(b"2024-02-29T12:34:56", false).unwrap();
        let tm = crt::localtime(parsed / 1_000_000).unwrap();
        assert_eq!(
            (
                tm.tm_year, tm.tm_mon, tm.tm_mday, tm.tm_hour, tm.tm_min, tm.tm_sec
            ),
            (124, 1, 29, 12, 34, 56)
        );
    }

    #[test]
    fn find_info_tag_decodes_and_truncates() {
        let mut arg = [0u8; 32];
        assert!(av_find_info_tag(
            &mut arg,
            b"foo",
            b"?foo=hello+world&baz=2"
        ));
        assert_eq!(cstr(&arg), b"hello world");
        assert!(!av_find_info_tag(&mut arg, b"missing", b"?foo=1&baz=2"));
        assert_eq!(cstr(&arg), b"2");
        assert!(av_find_info_tag(&mut arg, b"flag", b"?flag"));
        assert_eq!(cstr(&arg), b"");

        let mut small = [0u8; 5];
        assert!(av_find_info_tag(&mut small, b"a", b"a=hello"));
        assert_eq!(cstr(&small), b"hell");
    }

    #[test]
    fn known_color_names_follow_the_table_order() {
        assert_eq!(
            av_get_known_color_name(0),
            Some(("AliceBlue", [0xF0, 0xF8, 0xFF]))
        );
        assert_eq!(
            av_get_known_color_name(139),
            Some(("YellowGreen", [0x9A, 0xCD, 0x32]))
        );
        assert_eq!(av_get_known_color_name(140), None);
        assert_eq!(av_get_known_color_name(-1), None);
    }
}
