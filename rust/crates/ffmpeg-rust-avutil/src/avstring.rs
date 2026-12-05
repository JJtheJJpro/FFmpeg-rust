//! String helpers.
//!
//! Rust counterpart of `libavutil/avstring.c` and `libavutil/avstring.h`.
//!
//! The original files are licensed under the GNU Lesser General Public License;
//! see `libavutil/avstring.c` in the original tree for the full notice.
//!
//! The C functions take and return pointers into NUL-terminated buffers. The
//! port takes byte slices whose end stands for the terminator (`cstr()` trims
//! an explicit NUL, so a slice may carry one), and the functions that allocate
//! in C return an owned `Vec<u8>` or `String` instead. `av_strtok` keeps the
//! caller's `saveptr` as an index into the same buffer.
//!
//! The recorded build has `HAVE_DOS_PATHS` 1, so `av_basename()` and
//! `av_dirname()` treat `'/'`, `'\\'` and `':'` as separators, and
//! `av_escape()` uses the same whitespace set as `bprint.c`.

use crate::error::AVERROR_EILSEQ;

/// `AV_ESCAPE_MODE_AUTO`: picks a mode; the recorded build maps it to
/// backslash escaping.
pub const AV_ESCAPE_MODE_AUTO: i32 = 0;
/// `AV_ESCAPE_MODE_BACKSLASH`.
pub const AV_ESCAPE_MODE_BACKSLASH: i32 = 1;
/// `AV_ESCAPE_MODE_QUOTE`.
pub const AV_ESCAPE_MODE_QUOTE: i32 = 2;
/// `AV_ESCAPE_MODE_XML`.
pub const AV_ESCAPE_MODE_XML: i32 = 3;

/// `AV_ESCAPE_FLAG_WHITESPACE`.
pub const AV_ESCAPE_FLAG_WHITESPACE: i32 = 1;
/// `AV_ESCAPE_FLAG_STRICT`.
pub const AV_ESCAPE_FLAG_STRICT: i32 = 2;
/// `AV_ESCAPE_FLAG_XML_SINGLE_QUOTES`.
pub const AV_ESCAPE_FLAG_XML_SINGLE_QUOTES: i32 = 4;
/// `AV_ESCAPE_FLAG_XML_DOUBLE_QUOTES`.
pub const AV_ESCAPE_FLAG_XML_DOUBLE_QUOTES: i32 = 8;

/// `AV_UTF8_FLAG_ACCEPT_INVALID_BIG_CODES`.
pub const AV_UTF8_FLAG_ACCEPT_INVALID_BIG_CODES: u32 = 1;
/// `AV_UTF8_FLAG_ACCEPT_NON_CHARACTERS`.
pub const AV_UTF8_FLAG_ACCEPT_NON_CHARACTERS: u32 = 2;
/// `AV_UTF8_FLAG_ACCEPT_SURROGATES`.
pub const AV_UTF8_FLAG_ACCEPT_SURROGATES: u32 = 4;
/// `AV_UTF8_FLAG_EXCLUDE_XML_INVALID_CONTROL_CODES`.
pub const AV_UTF8_FLAG_EXCLUDE_XML_INVALID_CONTROL_CODES: u32 = 8;
/// `AV_UTF8_FLAG_ACCEPT_ALL`.
pub const AV_UTF8_FLAG_ACCEPT_ALL: u32 = AV_UTF8_FLAG_ACCEPT_INVALID_BIG_CODES
    | AV_UTF8_FLAG_ACCEPT_NON_CHARACTERS
    | AV_UTF8_FLAG_ACCEPT_SURROGATES;

/// The whitespace set `av_get_token()` trims: `WHITESPACES` in `avstring.c`.
const TOKEN_WHITESPACE: &[u8] = b" \n\t\r";

/// The whitespace set `av_escape()` tests: `WHITESPACES` in `bprint.c`.
const ESCAPE_WHITESPACE: &[u8] = b" \n\t\r";

/// The string a C caller would see: up to the first NUL.
fn cstr(bytes: &[u8]) -> &[u8] {
    match bytes.iter().position(|&byte| byte == 0) {
        Some(len) => &bytes[..len],
        None => bytes,
    }
}

/// `av_isdigit()`: ASCII `0`-`9`.
#[must_use]
pub const fn av_isdigit(c: i32) -> bool {
    c >= b'0' as i32 && c <= b'9' as i32
}

/// `av_isgraph()`: printable ASCII except space.
#[must_use]
pub const fn av_isgraph(c: i32) -> bool {
    c > 32 && c < 127
}

/// `av_isspace()`: the C locale whitespace set.
#[must_use]
pub const fn av_isspace(c: i32) -> bool {
    c == b' ' as i32
        || c == 0x0c
        || c == b'\n' as i32
        || c == b'\r' as i32
        || c == b'\t' as i32
        || c == 0x0b
}

/// `av_toupper()`: ASCII-only uppercase conversion.
#[must_use]
pub const fn av_toupper(c: i32) -> i32 {
    if c >= b'a' as i32 && c <= b'z' as i32 {
        c ^ 0x20
    } else {
        c
    }
}

/// `av_tolower()`: ASCII-only lowercase conversion.
#[must_use]
pub const fn av_tolower(c: i32) -> i32 {
    if c >= b'A' as i32 && c <= b'Z' as i32 {
        c ^ 0x20
    } else {
        c
    }
}

/// `av_isxdigit()`: ASCII hexadecimal digit.
#[must_use]
pub const fn av_isxdigit(c: i32) -> bool {
    let c = av_tolower(c);
    av_isdigit(c) || (c >= b'a' as i32 && c <= b'f' as i32)
}

/// `av_strstart()`: return the text after `prefix` when it starts `s`.
///
/// The C function returns non-zero and sets `*ptr` on a match; this returns
/// `None` otherwise.
#[must_use]
pub fn av_strstart<'a>(s: &'a [u8], prefix: &[u8]) -> Option<&'a [u8]> {
    let s = cstr(s);
    let prefix = cstr(prefix);
    s.starts_with(prefix).then(|| &s[prefix.len()..])
}

/// `av_stristart()`: ASCII case-insensitive form of [`av_strstart`].
#[must_use]
pub fn av_stristart<'a>(s: &'a [u8], prefix: &[u8]) -> Option<&'a [u8]> {
    let s = cstr(s);
    let prefix = cstr(prefix);
    if s.len() < prefix.len() {
        return None;
    }
    s[..prefix.len()]
        .iter()
        .zip(prefix)
        .all(|(&a, &b)| av_toupper(i32::from(a)) == av_toupper(i32::from(b)))
        .then(|| &s[prefix.len()..])
}

/// `av_stristr()`: the first ASCII case-insensitive occurrence of `needle`.
///
/// An empty needle matches at the start, as in the original.
#[must_use]
pub fn av_stristr<'a>(haystack: &'a [u8], needle: &[u8]) -> Option<&'a [u8]> {
    let haystack = cstr(haystack);
    let needle = cstr(needle);
    find_ignore_case(haystack, needle).map(|offset| &haystack[offset..])
}

/// `av_strnstr()`: `needle` in at most `hay_length` bytes of `haystack`.
///
/// The original reads exactly `hay_length` bytes, so the caller must make them
/// readable; here the slice supplies the readable bytes, and a `hay_length`
/// larger than the slice searches the whole slice.
#[must_use]
pub fn av_strnstr<'a>(haystack: &'a [u8], needle: &[u8], hay_length: usize) -> Option<&'a [u8]> {
    let needle = cstr(needle);
    if needle.is_empty() {
        return Some(haystack);
    }
    let limit = hay_length.min(haystack.len());
    if needle.len() > limit {
        return None;
    }
    (0..=limit - needle.len())
        .find(|&i| &haystack[i..i + needle.len()] == needle)
        .map(|i| &haystack[i..])
}

/// `av_strlcpy()`: copy `src`, NUL-terminating when the buffer has room.
///
/// Returns the length of `src`, which is what the original returns; an empty
/// destination is left untouched.
pub fn av_strlcpy(dst: &mut [u8], src: &[u8]) -> usize {
    let src = cstr(src);
    if dst.is_empty() {
        return src.len();
    }
    let len = src.len().min(dst.len() - 1);
    dst[..len].copy_from_slice(&src[..len]);
    dst[len] = 0;
    src.len()
}

/// `av_strlcat()`: append `src` to the NUL-terminated `dst`.
///
/// Returns the total length `strlen(dst) + strlen(src)`. Nothing is written
/// when `dst.len() <= strlen(dst) + 1`, matching the original.
pub fn av_strlcat(dst: &mut [u8], src: &[u8]) -> usize {
    let dst_len = cstr(dst).len();
    let src_len = cstr(src).len();
    if dst.len() <= dst_len + 1 {
        return dst_len + src_len;
    }
    av_strlcpy(&mut dst[dst_len..], &src[..src_len]);
    dst_len + src_len
}

/// `av_strlcatf()`: append formatted text, like the original's `vsnprintf()`.
///
/// The original is variadic; pass `format_args!(...)` instead. Returns
/// `strlen(dst)` plus the length the text would occupy, even when truncated.
pub fn av_strlcatf(dst: &mut [u8], args: core::fmt::Arguments<'_>) -> usize {
    let text = format!("{args}");
    let dst_len = cstr(dst).len();
    if dst_len < dst.len() {
        av_strlcpy(&mut dst[dst_len..], text.as_bytes());
    }
    dst_len + text.len()
}

/// `av_asprintf()`: format into a new string.
///
/// The original is variadic and returns an `av_malloc()`ed buffer; pass
/// `format_args!(...)` and receive an owned `String`.
#[must_use]
pub fn av_asprintf(args: core::fmt::Arguments<'_>) -> String {
    format!("{args}")
}

/// `av_strnlen()`: the length of `s`, looking at no more than `len` bytes.
#[must_use]
pub fn av_strnlen(s: &[u8], len: usize) -> usize {
    s.iter().take(len).take_while(|&&byte| byte != 0).count()
}

/// `av_get_token()`: unescape one token and advance `buf`.
///
/// Backslash escapes the next character and `'...'` quotes a run, with the
/// quotes removed. Leading whitespace is skipped and trailing whitespace is
/// removed unless it was escaped or quoted. `buf` is advanced to the
/// terminating character, which is not consumed.
pub fn av_get_token(buf: &mut &[u8], term: &[u8]) -> Vec<u8> {
    let input = *buf;
    let term = cstr(term);
    let mut pos = 0;
    while pos < input.len() && input[pos] != 0 && TOKEN_WHITESPACE.contains(&input[pos]) {
        pos += 1;
    }

    let mut out = Vec::new();
    let mut end = 0;
    while pos < input.len() && input[pos] != 0 && !term.contains(&input[pos]) {
        let byte = input[pos];
        pos += 1;
        if byte == b'\\' && pos < input.len() && input[pos] != 0 {
            out.push(input[pos]);
            pos += 1;
            end = out.len();
        } else if byte == b'\'' {
            while pos < input.len() && input[pos] != 0 && input[pos] != b'\'' {
                out.push(input[pos]);
                pos += 1;
            }
            if pos < input.len() && input[pos] == b'\'' {
                pos += 1;
                end = out.len();
            }
        } else {
            out.push(byte);
        }
    }

    while out.len() > end && TOKEN_WHITESPACE.contains(&out[out.len() - 1]) {
        out.pop();
    }

    *buf = &input[pos..];
    out
}

/// `av_strtok()`: split `buf` on any of `delim`, continuing from `pos`.
///
/// `pos` is the C `saveptr`: initialize it to 0 and pass the same buffer on
/// every call. Delimiters are overwritten with NUL exactly as the original
/// does, and the returned slice is the token without its terminator.
pub fn av_strtok<'a>(buf: &'a mut [u8], delim: &[u8], pos: &mut usize) -> Option<&'a mut [u8]> {
    let delim = cstr(delim);
    let mut i = *pos;
    while i < buf.len() && buf[i] != 0 && delim.contains(&buf[i]) {
        i += 1;
    }
    if i >= buf.len() || buf[i] == 0 {
        *pos = buf.len();
        return None;
    }

    let start = i;
    while i < buf.len() && buf[i] != 0 && !delim.contains(&buf[i]) {
        i += 1;
    }
    let end = i;
    if i < buf.len() && buf[i] != 0 {
        buf[i] = 0;
        *pos = i + 1;
    } else {
        *pos = buf.len();
    }
    Some(&mut buf[start..end])
}

/// `av_strcasecmp()`: ASCII case-insensitive comparison.
#[must_use]
pub fn av_strcasecmp(a: &[u8], b: &[u8]) -> i32 {
    let a = cstr(a);
    let b = cstr(b);
    let mut i = 0;
    loop {
        let c1 = av_tolower(i32::from(a.get(i).copied().unwrap_or(0)));
        let c2 = av_tolower(i32::from(b.get(i).copied().unwrap_or(0)));
        if c1 == 0 || c1 != c2 {
            return c1 - c2;
        }
        i += 1;
    }
}

/// `av_strncasecmp()`: ASCII case-insensitive comparison of at most `n` bytes.
#[must_use]
pub fn av_strncasecmp(a: &[u8], b: &[u8], n: usize) -> i32 {
    if n == 0 {
        return 0;
    }
    let a = cstr(a);
    let b = cstr(b);
    let mut remaining = n;
    let mut i = 0;
    loop {
        let c1 = av_tolower(i32::from(a.get(i).copied().unwrap_or(0)));
        let c2 = av_tolower(i32::from(b.get(i).copied().unwrap_or(0)));
        i += 1;
        remaining -= 1;
        if remaining == 0 || c1 == 0 || c1 != c2 {
            return c1 - c2;
        }
    }
}

/// `av_strireplace()`: replace every ASCII case-insensitive `from` with `to`.
///
/// An empty `from` returns a copy of the input, as the original does.
#[must_use]
pub fn av_strireplace(s: &[u8], from: &[u8], to: &[u8]) -> Vec<u8> {
    let s = cstr(s);
    let from = cstr(from);
    let to = cstr(to);
    if from.is_empty() {
        return s.to_vec();
    }

    let mut out = Vec::new();
    let mut pos = 0;
    while let Some(offset) = find_ignore_case(&s[pos..], from) {
        out.extend_from_slice(&s[pos..pos + offset]);
        out.extend_from_slice(to);
        pos += offset + from.len();
    }
    out.extend_from_slice(&s[pos..]);
    out
}

/// `av_basename()`: the final component of a DOS or POSIX path.
///
/// Returns `"."` for an empty path and the whole path when it has no
/// separator, matching the original with `HAVE_DOS_PATHS` set.
#[must_use]
pub fn av_basename(path: &[u8]) -> &[u8] {
    let path = cstr(path);
    if path.is_empty() {
        return b".";
    }
    match path
        .iter()
        .rposition(|&byte| byte == b'/' || byte == b'\\' || byte == b':')
    {
        Some(separator) => &path[separator + 1..],
        None => path,
    }
}

/// `av_dirname()`: truncate `path` at its last separator and return it.
///
/// `path` is modified in place, as in the original, which replaces the
/// separator with a NUL. Returns `"."` when no separator exists.
pub fn av_dirname(path: &mut [u8]) -> &[u8] {
    let len = cstr(path).len();
    let mut cut = path[..len]
        .iter()
        .rposition(|&byte| byte == b'/' || byte == b'\\');
    if let Some(colon) = path[..len].iter().position(|&byte| byte == b':') {
        let after_colon = colon + 1;
        cut = Some(cut.map_or(after_colon, |cut| cut.max(after_colon)));
    }

    match cut {
        Some(cut) => {
            if cut < path.len() {
                path[cut] = 0;
            }
            &path[..cut]
        }
        None => b".",
    }
}

/// `av_match_name()`: match `name` against a comma-separated list of names.
///
/// A leading `-` negates an entry, and `ALL` matches every name.
#[must_use]
pub fn av_match_name(name: &[u8], names: &[u8]) -> bool {
    let name = cstr(name);
    let names = cstr(names);
    let mut pos = 0;
    while pos < names.len() {
        let negate = names[pos] == b'-';
        let entry_start = pos + usize::from(negate);
        let comma = names[pos..].iter().position(|&byte| byte == b',');
        let entry_end = comma.map_or(names.len(), |comma| pos + comma);
        let entry_len = entry_end.saturating_sub(entry_start);

        if av_strncasecmp(name, &names[entry_start..], entry_len.max(name.len())) == 0 {
            return !negate;
        }
        // The original compares `"ALL"` with `strncmp()`, so the comparison is
        // case-sensitive and reads the entry plus whatever follows it.
        if c_strncmp(b"ALL", &names[entry_start..], entry_len.max(3)) == 0 {
            return !negate;
        }

        pos = entry_end;
        if comma.is_some() {
            pos += 1;
        }
    }
    false
}

/// `av_append_path_component()`: join a path and a component with `/`.
///
/// Either argument may be `None`, which the original spells as `NULL` and
/// returns a copy of the other string. Returns the joined path.
#[must_use]
pub fn av_append_path_component(path: Option<&[u8]>, component: Option<&[u8]>) -> Vec<u8> {
    let (Some(path), Some(component)) = (path, component) else {
        return cstr(path.or(component).unwrap_or_default()).to_vec();
    };
    let path = cstr(path);
    let component = cstr(component);

    let mut out = Vec::with_capacity(path.len() + component.len() + 2);
    out.extend_from_slice(path);
    if !path.is_empty() && !component.is_empty() {
        if path[path.len() - 1] != b'/' && component[0] != b'/' {
            out.push(b'/');
        } else if path[path.len() - 1] == b'/' && component[0] == b'/' {
            out.pop();
        }
    }
    out.extend_from_slice(component);
    out
}

/// `av_escape()`: escape `src` and return the escaped bytes.
///
/// The original fills an `AVBPrint` and hands back an allocated string; here
/// the result is owned directly. `special_chars` is `NULL` when `None`, and an
/// unknown mode behaves like backslash escaping.
#[must_use]
pub fn av_escape(src: &[u8], special_chars: Option<&[u8]>, mode: i32, flags: i32) -> Vec<u8> {
    let src = cstr(src);
    let special_chars = special_chars.map(cstr);
    let mut out = Vec::new();

    match mode {
        AV_ESCAPE_MODE_QUOTE => {
            out.push(b'\'');
            for &byte in src {
                if byte == b'\'' {
                    out.extend_from_slice(b"'\\''");
                } else {
                    out.push(byte);
                }
            }
            out.push(b'\'');
        }
        AV_ESCAPE_MODE_XML => {
            for &byte in src {
                match byte {
                    b'&' => out.extend_from_slice(b"&amp;"),
                    b'<' => out.extend_from_slice(b"&lt;"),
                    b'>' => out.extend_from_slice(b"&gt;"),
                    b'\'' if flags & AV_ESCAPE_FLAG_XML_SINGLE_QUOTES != 0 => {
                        out.extend_from_slice(b"&apos;");
                    }
                    b'"' if flags & AV_ESCAPE_FLAG_XML_DOUBLE_QUOTES != 0 => {
                        out.extend_from_slice(b"&quot;");
                    }
                    _ => out.push(byte),
                }
            }
        }
        // AV_ESCAPE_MODE_AUTO, AV_ESCAPE_MODE_BACKSLASH and unknown modes.
        _ => {
            for (i, &byte) in src.iter().enumerate() {
                let first_or_last = i == 0 || i + 1 == src.len();
                let is_whitespace = ESCAPE_WHITESPACE.contains(&byte);
                let is_strictly_special =
                    special_chars.is_some_and(|special| special.contains(&byte));
                let is_special = is_strictly_special
                    || byte == b'\''
                    || byte == b'\\'
                    || (is_whitespace && flags & AV_ESCAPE_FLAG_WHITESPACE != 0);
                if is_strictly_special
                    || (flags & AV_ESCAPE_FLAG_STRICT == 0
                        && (is_special || (is_whitespace && first_or_last)))
                {
                    out.push(b'\\');
                }
                out.push(byte);
            }
        }
    }

    out
}

/// `av_utf8_decode()`: decode one UTF-8 code point and advance `buf`.
///
/// `buf` holds the readable bytes; it is advanced past the sequence on success
/// and past the invalid byte on the error paths, matching the original's
/// `*bufp` updates. Returns 0 or `AVERROR(EILSEQ)`. Even on a range error the
/// decoded value is stored in `codep`, as the header documents.
pub fn av_utf8_decode(codep: &mut i32, buf: &mut &[u8], flags: u32) -> i32 {
    const OVERLONG_MINS: [u32; 6] = [
        0x0000_0000,
        0x0000_0080,
        0x0000_0800,
        0x0001_0000,
        0x0020_0000,
        0x0400_0000,
    ];

    let input = *buf;
    let end = input.len();
    let mut pos = 0;
    if pos >= end {
        return 0;
    }

    let mut code = u64::from(input[pos]);
    pos += 1;

    // A continuation byte or 0xFE/0xFF cannot start a sequence.
    if (code & 0xc0) == 0x80 || code >= 0xfe {
        *buf = &input[pos..];
        return AVERROR_EILSEQ;
    }
    let mut top = ((code & 128) >> 1) as u32;

    let mut tail_len = 0;
    while code & u64::from(top) != 0 {
        tail_len += 1;
        if pos >= end {
            *buf = &input[1..];
            return AVERROR_EILSEQ; // incomplete sequence
        }
        let tail = i32::from(input[pos]) - 128;
        pos += 1;
        if tail >> 6 != 0 {
            *buf = &input[1..];
            return AVERROR_EILSEQ;
        }
        code = (code << 6).wrapping_add(tail as u64);
        top = top.wrapping_shl(5);
    }
    code &= u64::from(top.wrapping_shl(1).wrapping_sub(1));

    // Overlong encodings and values that do not fit in 31 bits.
    if code < u64::from(OVERLONG_MINS[tail_len]) || code >= 1u64 << 31 {
        *buf = &input[pos..];
        return AVERROR_EILSEQ;
    }

    *codep = code as i32;

    let mut ret = 0;
    if code > 0x10_ffff && flags & AV_UTF8_FLAG_ACCEPT_INVALID_BIG_CODES == 0 {
        ret = AVERROR_EILSEQ;
    }
    if code < 0x20
        && code != 0x9
        && code != 0xa
        && code != 0xd
        && flags & AV_UTF8_FLAG_EXCLUDE_XML_INVALID_CONTROL_CODES != 0
    {
        ret = AVERROR_EILSEQ;
    }
    if (0xd800..=0xdfff).contains(&code) && flags & AV_UTF8_FLAG_ACCEPT_SURROGATES == 0 {
        ret = AVERROR_EILSEQ;
    }
    if (code == 0xfffe || code == 0xffff) && flags & AV_UTF8_FLAG_ACCEPT_NON_CHARACTERS == 0 {
        ret = AVERROR_EILSEQ;
    }

    *buf = &input[pos..];
    ret
}

/// `av_match_list()`: whether one `separator`-delimited name matches `list`.
///
/// Both strings are lists separated by `separator`, and an entry matches when
/// it equals `name`. Returns `true` for the first match.
#[must_use]
pub fn av_match_list(name: &[u8], list: &[u8], separator: u8) -> bool {
    let name = cstr(name);
    let list = cstr(list);

    let mut p = 0;
    while p < name.len() && name[p] != 0 {
        let mut q = 0;
        while q < list.len() && list[q] != 0 {
            let mut k = 0;
            loop {
                let p_k = name.get(p + k).copied().unwrap_or(0);
                let q_k = list.get(q + k).copied().unwrap_or(0);
                let equal = p_k == q_k
                    || (u16::from(p_k) * u16::from(q_k) == 0
                        && u16::from(p_k) + u16::from(q_k) == u16::from(separator));
                if !equal {
                    break;
                }
                if k > 0 && (p_k == 0 || p_k == separator) {
                    return true;
                }
                k += 1;
            }

            match list[q..].iter().position(|&byte| byte == separator) {
                Some(offset) => q += offset + 1,
                None => break,
            }
        }

        match name[p..].iter().position(|&byte| byte == separator) {
            Some(offset) => p += offset + 1,
            None => break,
        }
    }
    false
}

/// `av_stristr()` without the empty-needle special case.
fn find_ignore_case(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    if needle.len() > haystack.len() {
        return None;
    }
    (0..=haystack.len() - needle.len()).find(|&i| {
        haystack[i..i + needle.len()]
            .iter()
            .zip(needle)
            .all(|(&a, &b)| av_tolower(i32::from(a)) == av_tolower(i32::from(b)))
    })
}

/// `strncmp()` over two NUL-terminated byte strings.
fn c_strncmp(a: &[u8], b: &[u8], n: usize) -> i32 {
    for i in 0..n {
        let ca = i32::from(a.get(i).copied().unwrap_or(0));
        let cb = i32::from(b.get(i).copied().unwrap_or(0));
        if ca != cb || ca == 0 {
            return ca - cb;
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefixes_match_like_the_original() {
        assert_eq!(av_strstart(b"foobar", b"foo"), Some(&b"bar"[..]));
        assert_eq!(av_strstart(b"foobar", b"bar"), None);
        assert_eq!(av_strstart(b"foobar", b""), Some(&b"foobar"[..]));
        assert_eq!(av_strstart(b"foo", b"foobar"), None);
        assert_eq!(av_strstart(b"foo\0bar", b"foo"), Some(&b""[..]));

        assert_eq!(av_stristart(b"FooBar", b"foo"), Some(&b"Bar"[..]));
        assert_eq!(av_stristart(b"FooBar", b"BAR"), None);
        assert_eq!(av_stristart(b"ab", b"abc"), None);
    }

    #[test]
    fn case_insensitive_search_matches_the_original() {
        assert_eq!(av_stristr(b"FooBar", b"bar"), Some(&b"Bar"[..]));
        assert_eq!(av_stristr(b"FooBar", b""), Some(&b"FooBar"[..]));
        assert_eq!(av_stristr(b"ab", b"abc"), None);
        assert_eq!(av_stristr(b"", b"a"), None);

        assert_eq!(av_strnstr(b"abcabc", b"abc", 8), Some(&b"abcabc"[..]));
        assert_eq!(av_strnstr(b"abcabc", b"abc", 2), None);
        assert_eq!(av_strnstr(b"abcabc", b"", 0), Some(&b"abcabc"[..]));
        assert_eq!(av_strnstr(b"abcabc", b"cab", 5), Some(&b"cabc"[..]));
    }

    #[test]
    fn copy_and_append_match_the_original() {
        let mut dst = [0xaau8; 8];
        assert_eq!(av_strlcpy(&mut dst, b"hello"), 5);
        assert_eq!(&dst, b"hello\0\xaa\xaa");

        let mut dst = [0xaau8; 4];
        assert_eq!(av_strlcpy(&mut dst, b"hello"), 5);
        assert_eq!(&dst, b"hel\0");

        let mut empty: [u8; 0] = [];
        assert_eq!(av_strlcpy(&mut empty, b"hello"), 5);

        let mut dst = [0u8; 8];
        av_strlcpy(&mut dst, b"ab");
        assert_eq!(av_strlcat(&mut dst, b"cd"), 4);
        assert_eq!(&dst, b"abcd\0\0\0\0");
        assert_eq!(av_strlcat(&mut dst, b"ef"), 6);
        assert_eq!(&dst, b"abcdef\0\0");
        assert_eq!(av_strlcat(&mut dst, b"ghij"), 10);
        assert_eq!(&dst, b"abcdefg\0");

        let mut dst = [0u8; 8];
        av_strlcpy(&mut dst, b"ab");
        assert_eq!(av_strlcatf(&mut dst, format_args!("{}:{}", "c", -7)), 6);
        assert_eq!(&dst[..7], b"abc:-7\0");
        let mut dst = [0u8; 8];
        av_strlcpy(&mut dst, b"a");
        assert_eq!(av_strlcatf(&mut dst, format_args!("{}", "xyz")), 4);
        assert_eq!(&dst, b"axyz\0\0\0\0");

        assert_eq!(av_asprintf(format_args!("{}:{}", "xy", 42)), "xy:42");
        assert_eq!(av_strnlen(b"abc\0def", 8), 3);
        assert_eq!(av_strnlen(b"abcdef", 4), 4);
    }

    #[test]
    fn tokenizer_handles_escapes_quotes_and_terminators() {
        let mut input: &[u8] = b"  a\\ b'c d'  ,rest";
        assert_eq!(av_get_token(&mut input, b","), b"a bc d".to_vec());
        assert_eq!(input, &b",rest"[..]);

        let mut input: &[u8] = b"   '  '  ,";
        assert_eq!(av_get_token(&mut input, b","), b"  ".to_vec());

        let mut input: &[u8] = b"\\  x";
        assert_eq!(av_get_token(&mut input, b","), b"  x".to_vec());

        let mut input: &[u8] = b"plain";
        assert_eq!(av_get_token(&mut input, b","), b"plain".to_vec());
        assert_eq!(input, &b""[..]);

        let mut input: &[u8] = b"unterminated'quote";
        assert_eq!(
            av_get_token(&mut input, b","),
            b"unterminatedquote".to_vec()
        );
    }

    #[test]
    fn strtok_splits_in_place() {
        let mut buf = *b",,a,bc,,d,";
        let mut pos = 0;
        let mut tokens = Vec::new();
        while let Some(token) = av_strtok(&mut buf, b",", &mut pos) {
            tokens.push(token.to_vec());
        }
        assert_eq!(tokens, vec![b"a".to_vec(), b"bc".to_vec(), b"d".to_vec()]);
        assert_eq!(&buf[..7], b",,a\0bc\0");

        let mut empty = *b",,,";
        let mut pos = 0;
        assert_eq!(av_strtok(&mut empty, b",", &mut pos), None);
    }

    #[test]
    fn case_comparisons_match_the_original() {
        assert_eq!(av_strcasecmp(b"abc", b"ABC"), 0);
        assert_eq!(av_strcasecmp(b"abc", b"abd"), -1);
        assert_eq!(av_strcasecmp(b"", b"a"), -(b'a' as i32));
        assert_eq!(av_strcasecmp(b"a", b""), b'a' as i32);

        assert_eq!(av_strncasecmp(b"abc", b"ABD", 2), 0);
        assert_eq!(av_strncasecmp(b"abc", b"ABD", 3), -1);
        assert_eq!(av_strncasecmp(b"abc", b"abd", 0), 0);
        assert_eq!(av_strncasecmp(b"ab", b"abc", 2), 0);
        assert_eq!(av_strncasecmp(b"ab", b"abc", 3), -(b'c' as i32));
    }

    #[test]
    fn replace_and_name_matching_match_the_original() {
        assert_eq!(av_strireplace(b"aBcabc", b"AB", b"x"), b"xcxc".to_vec());
        assert_eq!(av_strireplace(b"aBcabc", b"BC", b"xy"), b"axyaxy".to_vec());
        assert_eq!(av_strireplace(b"abc", b"", b"x"), b"abc".to_vec());
        assert_eq!(av_strireplace(b"abc", b"b", b""), b"ac".to_vec());

        assert!(av_match_name(b"H264", b"MPEG4,H264"));
        assert!(av_match_name(b"h264", b"MPEG4,h264"));
        assert!(av_match_name(b"anything", b"ALL"));
        assert!(!av_match_name(b"H264", b"-H264,ALL"));
        assert!(av_match_name(b"H265", b"-H264,ALL"));
        assert!(!av_match_name(b"H264", b"MPEG4,HEVC"));
        assert!(!av_match_name(b"H264", b""));
        assert!(av_match_name(b"h264", b"mpeg4,H264,hevc"));
    }

    #[test]
    fn basename_and_dirname_use_dos_separators() {
        assert_eq!(av_basename(b"a/b/c"), &b"c"[..]);
        assert_eq!(av_basename(b"a\\b\\c"), &b"c"[..]);
        assert_eq!(av_basename(b"C:file"), &b"file"[..]);
        assert_eq!(av_basename(b"C:\\dir\\"), &b""[..]);
        assert_eq!(av_basename(b"plain"), &b"plain"[..]);
        assert_eq!(av_basename(b""), &b"."[..]);

        let mut path = *b"a/b/c";
        assert_eq!(av_dirname(&mut path), &b"a/b"[..]);
        assert_eq!(&path[..4], b"a/b\0");

        let mut path = *b"C:\\dir\\file";
        assert_eq!(av_dirname(&mut path), &b"C:\\dir"[..]);

        let mut path = *b"C:file";
        assert_eq!(av_dirname(&mut path), &b"C:"[..]);

        let mut path = *b"plain";
        assert_eq!(av_dirname(&mut path), &b"."[..]);
        assert_eq!(path, *b"plain");
    }

    #[test]
    fn path_components_join_with_one_slash() {
        assert_eq!(
            av_append_path_component(Some(b"a"), Some(b"b")),
            b"a/b".to_vec()
        );
        assert_eq!(
            av_append_path_component(Some(b"a/"), Some(b"b")),
            b"a/b".to_vec()
        );
        assert_eq!(
            av_append_path_component(Some(b"a"), Some(b"/b")),
            b"a/b".to_vec()
        );
        assert_eq!(
            av_append_path_component(Some(b"a/"), Some(b"/b")),
            b"a/b".to_vec()
        );
        assert_eq!(
            av_append_path_component(Some(b""), Some(b"b")),
            b"b".to_vec()
        );
        assert_eq!(
            av_append_path_component(Some(b"a"), Some(b"")),
            b"a".to_vec()
        );
        assert_eq!(av_append_path_component(None, Some(b"b")), b"b".to_vec());
        assert_eq!(av_append_path_component(Some(b"a"), None), b"a".to_vec());
    }

    #[test]
    fn escaping_matches_all_three_modes() {
        assert_eq!(
            av_escape(b"a b", None, AV_ESCAPE_MODE_BACKSLASH, 0),
            b"a b".to_vec()
        );
        assert_eq!(
            av_escape(
                b"a b",
                None,
                AV_ESCAPE_MODE_BACKSLASH,
                AV_ESCAPE_FLAG_WHITESPACE
            ),
            b"a\\ b".to_vec()
        );
        assert_eq!(
            av_escape(b" a ", None, AV_ESCAPE_MODE_BACKSLASH, 0),
            b"\\ a\\ ".to_vec()
        );
        assert_eq!(
            av_escape(
                b" a ",
                None,
                AV_ESCAPE_MODE_BACKSLASH,
                AV_ESCAPE_FLAG_STRICT
            ),
            b" a ".to_vec()
        );
        assert_eq!(
            av_escape(b"x,y", Some(b","), AV_ESCAPE_MODE_BACKSLASH, 0),
            b"x\\,y"
        );
        assert_eq!(
            av_escape(
                b"x,y",
                Some(b","),
                AV_ESCAPE_MODE_BACKSLASH,
                AV_ESCAPE_FLAG_STRICT
            ),
            b"x\\,y"
        );
        assert_eq!(
            av_escape(b"it's", None, AV_ESCAPE_MODE_BACKSLASH, 0),
            b"it\\'s".to_vec()
        );
        assert_eq!(
            av_escape(b"it's", None, AV_ESCAPE_MODE_QUOTE, 0),
            b"'it'\\''s'".to_vec()
        );
        assert_eq!(
            av_escape(b"a\nb", None, AV_ESCAPE_MODE_BACKSLASH, 0),
            b"a\nb".to_vec()
        );
        assert_eq!(
            av_escape(b"\na", None, AV_ESCAPE_MODE_BACKSLASH, 0),
            b"\\\na".to_vec()
        );
        assert_eq!(
            av_escape(b"", None, AV_ESCAPE_MODE_BACKSLASH, 0),
            b"".to_vec()
        );
        assert_eq!(av_escape(b"x", None, AV_ESCAPE_MODE_AUTO, 0), b"x".to_vec());
        assert_eq!(av_escape(b"x", None, 99, 0), b"x".to_vec());

        assert_eq!(
            av_escape(b"<a&b>", None, AV_ESCAPE_MODE_XML, 0),
            b"&lt;a&amp;b&gt;".to_vec()
        );
        assert_eq!(
            av_escape(b"\"'", None, AV_ESCAPE_MODE_XML, 0),
            b"\"'".to_vec()
        );
        assert_eq!(
            av_escape(
                b"\"'",
                None,
                AV_ESCAPE_MODE_XML,
                AV_ESCAPE_FLAG_XML_SINGLE_QUOTES | AV_ESCAPE_FLAG_XML_DOUBLE_QUOTES
            ),
            b"&quot;&apos;".to_vec()
        );
    }

    #[test]
    fn utf8_decode_matches_the_state_machine() {
        let mut codep = 0;
        let mut rest: &[u8] = b"\xc3\xa9x";
        assert_eq!(av_utf8_decode(&mut codep, &mut rest, 0), 0);
        assert_eq!(codep, 0xe9);
        assert_eq!(rest, b"x");

        let mut codep = 0;
        let mut rest: &[u8] = b"plain";
        assert_eq!(av_utf8_decode(&mut codep, &mut rest, 0), 0);
        assert_eq!(codep, b'p' as i32);
        assert_eq!(rest, b"lain");

        // Continuation byte as lead: the pointer advances one byte.
        let mut codep = 0;
        let mut rest: &[u8] = b"\x80x";
        assert_eq!(av_utf8_decode(&mut codep, &mut rest, 0), AVERROR_EILSEQ);
        assert_eq!(rest, b"x");

        // Incomplete sequence: one byte skipped.
        let mut codep = 0;
        let mut rest: &[u8] = b"\xc3";
        assert_eq!(av_utf8_decode(&mut codep, &mut rest, 0), AVERROR_EILSEQ);
        assert_eq!(rest, b"");

        // Overlong encoding.
        let mut codep = 0;
        let mut rest: &[u8] = b"\xc0\xaf";
        assert_eq!(av_utf8_decode(&mut codep, &mut rest, 0), AVERROR_EILSEQ);

        // Surrogate: rejected by default, accepted with the flag.
        let mut codep = 0;
        let mut rest: &[u8] = b"\xed\xa0\x80";
        assert_eq!(av_utf8_decode(&mut codep, &mut rest, 0), AVERROR_EILSEQ);
        assert_eq!(codep, 0xd800);
        let mut codep = 0;
        let mut rest: &[u8] = b"\xed\xa0\x80";
        assert_eq!(
            av_utf8_decode(&mut codep, &mut rest, AV_UTF8_FLAG_ACCEPT_SURROGATES),
            0
        );

        // U+FFFF is a non-character.
        let mut codep = 0;
        let mut rest: &[u8] = b"\xef\xbf\xbf";
        assert_eq!(av_utf8_decode(&mut codep, &mut rest, 0), AVERROR_EILSEQ);
        assert_eq!(codep, 0xffff);

        // Control codes only fail with the XML flag.
        let mut codep = 0;
        let mut rest: &[u8] = b"\x01";
        assert_eq!(av_utf8_decode(&mut codep, &mut rest, 0), 0);
        let mut codep = 0;
        let mut rest: &[u8] = b"\x01";
        assert_eq!(
            av_utf8_decode(
                &mut codep,
                &mut rest,
                AV_UTF8_FLAG_EXCLUDE_XML_INVALID_CONTROL_CODES
            ),
            AVERROR_EILSEQ
        );

        // Out of range: rejected, and accepted only as a big code.
        let mut codep = 0;
        let mut rest: &[u8] = b"\xf4\x90\x80\x80";
        assert_eq!(av_utf8_decode(&mut codep, &mut rest, 0), AVERROR_EILSEQ);
        assert_eq!(codep, 0x110000);
        let mut codep = 0;
        let mut rest: &[u8] = b"\xf4\x90\x80\x80";
        assert_eq!(
            av_utf8_decode(&mut codep, &mut rest, AV_UTF8_FLAG_ACCEPT_ALL),
            0
        );

        let mut codep = 7;
        let mut rest: &[u8] = b"";
        assert_eq!(av_utf8_decode(&mut codep, &mut rest, 0), 0);
        assert_eq!(codep, 7);
    }

    #[test]
    fn match_list_and_character_classes() {
        assert!(av_match_list(b"a", b"a|b|c", b'|'));
        assert!(av_match_list(b"b", b"a|b|c", b'|'));
        assert!(!av_match_list(b"d", b"a|b|c", b'|'));
        assert!(!av_match_list(b"a", b"", b'|'));
        assert!(av_match_list(b"aa", b"aa,bb", b','));
        assert!(!av_match_list(b"a", b"aa,bb", b','));

        assert!(av_isdigit(b'0' as i32));
        assert!(!av_isdigit(b'a' as i32));
        assert!(av_isgraph(b'!' as i32));
        assert!(!av_isgraph(b' ' as i32));
        assert!(av_isspace(b'\n' as i32));
        assert!(!av_isspace(0));
        assert_eq!(av_toupper(b'a' as i32), b'A' as i32);
        assert_eq!(av_tolower(b'Z' as i32), b'z' as i32);
        assert!(av_isxdigit(b'F' as i32));
        assert!(!av_isxdigit(b'g' as i32));
    }
}
