//! Miscellaneous value parsing.
//!
//! Rust counterpart of the parser subset of `libavutil/parseutils.c`:
//! `av_parse_ratio()`, `av_parse_video_size()`, `av_parse_video_rate()`,
//! `av_parse_color()` and `av_get_known_color_name()`.
//!
//! Not ported yet: `av_small_strptime()`, `av_timegm()`, `av_parse_time()` and
//! `av_find_info_tag()`. Random colors use a randomly seeded hasher instead of
//! `av_get_random_seed()` from the unported `random_seed.c`.
//!
//! The original files are licensed under the GNU Lesser General Public License;
//! see `libavutil/parseutils.c` in the original tree for the full notice.

use std::hash::{BuildHasher, Hasher};

use crate::avstring::{av_isspace, cstr};
use crate::error::AVERROR_EINVAL;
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
