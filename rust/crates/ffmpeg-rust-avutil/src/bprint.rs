//! Progressive string buffers.
//!
//! Rust counterpart of `libavutil/bprint.c` and `libavutil/bprint.h`.
//!
//! The original files are licensed under the GNU Lesser General Public License;
//! see `libavutil/bprint.c` in the original tree for the full notice.
//!
//! The C `AVBPrint` points at either the structure's internal storage or an
//! `av_malloc()`ed buffer, and `len`, `size` and `size_max` may disagree once
//! writes are truncated. The port owns a `Vec<u8>` of exactly `size` bytes and
//! keeps those three counters, so truncation, count-only mode and the doubling
//! growth rule behave the same. `av_bprint_init_for_buffer()` becomes a bounded
//! owned buffer of the requested size: callers take the bytes from
//! [`av_bprint_finalize()`] instead of a caller-provided C array (which the
//! original's finalize would hand to `av_realloc()`).
//!
//! `av_bprint_strftime()` calls the C runtime's `strftime()` on Windows, where
//! [`Tm`] matches the CRT's `struct tm`, through the single safe wrapper in
//! `crt`; other targets do not expose it. That wrapper is the module's only
//! `unsafe` code (see `docs/architecture.md`).

#[cfg(windows)]
use std::ffi::CString;

use crate::avstring::cstr;
use crate::avstring::{
    AV_ESCAPE_FLAG_STRICT, AV_ESCAPE_FLAG_WHITESPACE, AV_ESCAPE_FLAG_XML_DOUBLE_QUOTES,
    AV_ESCAPE_FLAG_XML_SINGLE_QUOTES, AV_ESCAPE_MODE_AUTO, AV_ESCAPE_MODE_BACKSLASH,
    AV_ESCAPE_MODE_QUOTE, AV_ESCAPE_MODE_XML,
};
use crate::error::{AVERROR_EIO, AVERROR_ENOMEM, AVERROR_INVALIDDATA};

/// `AV_BPRINT_SIZE_UNLIMITED`: grow the buffer as needed.
pub const AV_BPRINT_SIZE_UNLIMITED: u32 = u32::MAX;
/// `AV_BPRINT_SIZE_AUTOMATIC`: use the structure's internal capacity.
pub const AV_BPRINT_SIZE_AUTOMATIC: u32 = 1;
/// `AV_BPRINT_SIZE_COUNT_ONLY`: count the length without storing bytes.
pub const AV_BPRINT_SIZE_COUNT_ONLY: u32 = 0;

/// `sizeof(AVBPrint) - offsetof(AVBPrint, reserved_internal_buffer)` in the
/// recorded win64 layout: 1024 - 20.
const INTERNAL_SIZE: u32 = 1004;

/// The whitespace set `av_bprint_escape()` tests: `WHITESPACES` in `bprint.c`.
const ESCAPE_WHITESPACE: &[u8] = b" \n\t\r";

/// A progressively built string.
///
/// `buffer` always holds exactly `size` bytes, the counterpart of the C
/// struct's `str` array. `len` records what would have been written even when
/// the buffer is truncated.
pub struct AVBPrint {
    buffer: Vec<u8>,
    len: u32,
    size_max: u32,
}

impl AVBPrint {
    /// `av_bprint_is_complete()`: whether everything written fit.
    #[must_use]
    pub fn is_complete(&self) -> bool {
        self.len < self.size()
    }

    /// The total length written, which may exceed the buffer size.
    #[must_use]
    pub fn len(&self) -> u32 {
        self.len
    }

    /// Whether nothing has been written.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// The allocated buffer size, including the terminator's slot.
    #[must_use]
    pub fn size(&self) -> u32 {
        self.buffer.len() as u32
    }

    /// The C `size_max` limit.
    #[must_use]
    pub fn size_max(&self) -> u32 {
        self.size_max
    }

    /// `av_bprint_room()`: writable room including the terminator's slot.
    #[must_use]
    pub fn room(&self) -> u32 {
        self.size() - self.len.min(self.size())
    }

    /// The bytes a C caller would see in the buffer, without the terminator.
    #[must_use]
    pub fn contents(&self) -> &[u8] {
        let end = (self.len as usize).min(self.buffer.len().saturating_sub(1));
        &self.buffer[..end]
    }

    /// `av_bprint_grow()`: account for `extra` more bytes and terminate.
    fn grow(&mut self, extra: u32) {
        let extra = extra.min(u32::MAX.wrapping_sub(5).wrapping_sub(self.len));
        self.len = self.len.wrapping_add(extra);
        let size = self.size();
        if size != 0 {
            let index = self.len.min(size - 1) as usize;
            self.buffer[index] = 0;
        }
    }

    /// `av_bprint_alloc()`: make room for `room` more bytes.
    fn alloc(&mut self, room: u32) -> i32 {
        if self.size() == self.size_max {
            return AVERROR_EIO;
        }
        if !self.is_complete() {
            return AVERROR_INVALIDDATA;
        }

        let min_size = self
            .len
            .wrapping_add(1)
            .wrapping_add(u32::MAX.wrapping_sub(self.len).wrapping_sub(1).min(room));
        let mut new_size = if self.size() > self.size_max / 2 {
            self.size_max
        } else {
            self.size() * 2
        };
        if new_size < min_size {
            new_size = self.size_max.min(min_size);
        }

        let new_len = new_size as usize;
        if new_len > self.buffer.len()
            && self
                .buffer
                .try_reserve_exact(new_len - self.buffer.len())
                .is_err()
        {
            return AVERROR_ENOMEM;
        }
        self.buffer.resize(new_len, 0);
        0
    }
}

/// `av_bprint_init()`: create a buffer with an initial and a maximum size.
///
/// `size_max` is `AV_BPRINT_SIZE_UNLIMITED`, `AV_BPRINT_SIZE_AUTOMATIC`,
/// `AV_BPRINT_SIZE_COUNT_ONLY`, or a byte limit including the terminator.
#[must_use]
pub fn av_bprint_init(size_init: u32, size_max: u32) -> AVBPrint {
    let size_max = if size_max == AV_BPRINT_SIZE_AUTOMATIC {
        INTERNAL_SIZE
    } else {
        size_max
    };
    let size = INTERNAL_SIZE.min(size_max);
    let mut buf = AVBPrint {
        buffer: vec![0; size as usize],
        len: 0,
        size_max,
    };
    if size_init > size {
        // The original ignores this failure and keeps the internal capacity.
        let _ = buf.alloc(size_init - 1);
    }
    buf
}

/// `av_bprint_init_for_buffer()`: a buffer that cannot grow past `size`.
///
/// The C function borrows the caller's array. The port owns a buffer of the
/// same size and returns the bytes from [`av_bprint_finalize()`]; a `size` of 0
/// means count-only, as in the original.
#[must_use]
pub fn av_bprint_init_for_buffer(size: u32) -> AVBPrint {
    if size == 0 {
        return av_bprint_init(0, AV_BPRINT_SIZE_COUNT_ONLY);
    }
    AVBPrint {
        buffer: vec![0; size as usize],
        len: 0,
        size_max: size,
    }
}

/// `av_bprint_chars()`: append `c` `n` times.
pub fn av_bprint_chars(buf: &mut AVBPrint, c: u8, n: u32) {
    loop {
        let room = buf.room();
        if n < room {
            break;
        }
        if buf.alloc(n) != 0 {
            break;
        }
    }

    let room = buf.room();
    if room > 0 {
        let len = buf.len as usize;
        let real_n = n.min(room - 1) as usize;
        buf.buffer[len..len + real_n].fill(c);
    }
    buf.grow(n);
}

/// `av_bprint_append_data()`: append the bytes of `data`.
pub fn av_bprint_append_data(buf: &mut AVBPrint, data: &[u8]) {
    let size = u32::try_from(data.len()).unwrap_or(u32::MAX);
    loop {
        let room = buf.room();
        if size < room {
            break;
        }
        if buf.alloc(size) != 0 {
            break;
        }
    }

    let room = buf.room();
    if room > 0 {
        let len = buf.len as usize;
        let real_n = size.min(room - 1) as usize;
        buf.buffer[len..len + real_n].copy_from_slice(&data[..real_n]);
    }
    buf.grow(size);
}

/// `av_bprintf()`: append formatted text.
///
/// The original is variadic and has a `va_list` form (`av_vbprintf()`); in Rust
/// both are this function, called with `format_args!(...)`.
pub fn av_bprintf(buf: &mut AVBPrint, args: core::fmt::Arguments<'_>) {
    av_bprint_append_data(buf, format!("{args}").as_bytes());
}

/// The C runtime's `struct tm` on the recorded Windows target.
#[cfg(windows)]
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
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

#[cfg(windows)]
mod crt {
    use super::Tm;
    use core::ffi::c_char;
    use std::ffi::CStr;

    unsafe extern "C" {
        fn strftime(dst: *mut c_char, max: usize, format: *const c_char, tm: *const Tm) -> usize;
    }

    /// Call the CRT's `strftime()` into `dst`.
    ///
    /// `format` is a C string, so its pointer is NUL-terminated by the type,
    /// and `dst` supplies both the pointer and the maximum size. Returns 0
    /// when the output is empty or does not fit.
    pub fn strftime_into(dst: &mut [u8], format: &CStr, tm: &Tm) -> usize {
        // SAFETY: `dst` is valid for `dst.len()` bytes, `format.as_ptr()` is
        // NUL-terminated, and `Tm` is `#[repr(C)]` with the Windows CRT's
        // `struct tm` layout, checked by the compiled-C strftime records.
        unsafe { strftime(dst.as_mut_ptr().cast(), dst.len(), format.as_ptr(), tm) }
    }
}

/// `av_bprint_strftime()`: append a `strftime()`-formatted date and time.
///
/// Only available on Windows, where [`Tm`] matches the CRT's `struct tm`; the
/// retry, 1 KiB fallback and truncation-marker rules follow `bprint.c`.
#[cfg(windows)]
pub fn av_bprint_strftime(buf: &mut AVBPrint, fmt: &[u8], tm: &Tm) {
    let fmt = cstr(fmt);
    if fmt.is_empty() {
        return;
    }
    let format = CString::new(fmt).expect("cstr() leaves no interior NUL");
    let fmt_len = fmt.len() as u32;

    loop {
        let room = buf.room();
        if room > 0 {
            let len = buf.len as usize;
            let room_len = room as usize;
            let written = crt::strftime_into(&mut buf.buffer[len..len + room_len], &format, tm);
            if written > 0 {
                // `written` is smaller than `room`, so this cast is exact.
                buf.grow(written as u32);
                return;
            }
        }
        if room >> 8 > fmt_len {
            // The original breaks out and calls av_bprint_grow(buf, 0).
            buf.grow(0);
            return;
        }

        let retry = if room == 0 {
            fmt_len + 1
        } else if room <= i32::MAX as u32 / 2 {
            room * 2
        } else {
            i32::MAX as u32
        };
        if buf.alloc(retry) != 0 {
            // Growing failed: try a local 1 KiB buffer, then force truncation.
            let room = buf.room();
            if room < 1024 {
                let mut local = [0u8; 1024];
                let local_len = crt::strftime_into(&mut local, &format, tm);
                if local_len > 0 {
                    av_bprint_append_data(buf, &local[..local_len]);
                    return;
                }
            }
            if room > 0 {
                const TXT: &[u8] = b"[truncated strftime output]";
                let len = buf.len as usize;
                let room_len = room as usize;
                buf.buffer[len..len + room_len].fill(b'!');
                let n = TXT.len().min(room_len);
                buf.buffer[len..len + n].copy_from_slice(&TXT[..n]);
                buf.grow(room);
            }
            return;
        }
    }
}

/// `av_bprint_get_buffer()`: room for at least `size` bytes of direct writes.
///
/// The returned slice is the writable room, like the C function's `mem` and
/// `actual_size` outputs. Report the bytes written with
/// [`av_bprint_advance()`], which is what C callers do with `buf->len += n`.
#[must_use]
pub fn av_bprint_get_buffer(buf: &mut AVBPrint, size: u32) -> &mut [u8] {
    if size > buf.room() {
        let _ = buf.alloc(size);
    }
    let room = buf.room() as usize;
    if room == 0 {
        return &mut [];
    }
    let len = buf.len as usize;
    &mut buf.buffer[len..len + room]
}

/// Record `written` bytes placed through [`av_bprint_get_buffer()`].
pub fn av_bprint_advance(buf: &mut AVBPrint, written: u32) {
    buf.grow(written);
}

/// `av_bprint_clear()`: reset the string to empty but keep the allocation.
pub fn av_bprint_clear(buf: &mut AVBPrint) {
    if buf.len != 0 {
        if let Some(first) = buf.buffer.first_mut() {
            *first = 0;
        }
        buf.len = 0;
    }
}

/// `av_bprint_finalize()`: take the string and shrink the buffer to fit.
///
/// The original either reallocates (or duplicates) `real_size = min(len + 1,
/// size)` bytes and sets `size` to `real_size`; the port returns those bytes
/// without the terminator and leaves `len` unchanged.
pub fn av_bprint_finalize(buf: &mut AVBPrint) -> Vec<u8> {
    let real_size = buf.len.wrapping_add(1).min(buf.size());
    let content_len = real_size.saturating_sub(1) as usize;
    let out = buf.buffer[..content_len].to_vec();
    buf.buffer.truncate(real_size as usize);
    out
}

/// `av_bprint_escape()`: append `src` escaped with the requested mode.
///
/// `special_chars` is `None` when the C argument is `NULL`, and an unknown mode
/// behaves like backslash escaping, as in the original.
pub fn av_bprint_escape(
    dstbuf: &mut AVBPrint,
    src: &[u8],
    special_chars: Option<&[u8]>,
    mut mode: i32,
    flags: i32,
) {
    let src = cstr(src);
    let special_chars = special_chars.map(cstr);

    if mode == AV_ESCAPE_MODE_AUTO {
        mode = AV_ESCAPE_MODE_BACKSLASH;
    }

    match mode {
        AV_ESCAPE_MODE_QUOTE => {
            av_bprint_chars(dstbuf, b'\'', 1);
            for &byte in src {
                if byte == b'\'' {
                    av_bprint_append_data(dstbuf, b"'\\''");
                } else {
                    av_bprint_chars(dstbuf, byte, 1);
                }
            }
            av_bprint_chars(dstbuf, b'\'', 1);
        }
        AV_ESCAPE_MODE_XML => {
            for &byte in src {
                match byte {
                    b'&' => av_bprint_append_data(dstbuf, b"&amp;"),
                    b'<' => av_bprint_append_data(dstbuf, b"&lt;"),
                    b'>' => av_bprint_append_data(dstbuf, b"&gt;"),
                    b'\'' if flags & AV_ESCAPE_FLAG_XML_SINGLE_QUOTES != 0 => {
                        av_bprint_append_data(dstbuf, b"&apos;");
                    }
                    b'"' if flags & AV_ESCAPE_FLAG_XML_DOUBLE_QUOTES != 0 => {
                        av_bprint_append_data(dstbuf, b"&quot;");
                    }
                    _ => av_bprint_chars(dstbuf, byte, 1),
                }
            }
        }
        // AV_ESCAPE_MODE_BACKSLASH and unknown modes.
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
                    av_bprint_chars(dstbuf, b'\\', 1);
                }
                av_bprint_chars(dstbuf, byte, 1);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_reproduces_the_buffer_sizes() {
        let buf = av_bprint_init(0, AV_BPRINT_SIZE_COUNT_ONLY);
        assert_eq!((buf.len(), buf.size(), buf.size_max()), (0, 0, 0));

        let buf = av_bprint_init(0, AV_BPRINT_SIZE_AUTOMATIC);
        assert_eq!((buf.len(), buf.size(), buf.size_max()), (0, 1004, 1004));

        let buf = av_bprint_init(0, AV_BPRINT_SIZE_UNLIMITED);
        assert_eq!((buf.len(), buf.size(), buf.size_max()), (0, 1004, u32::MAX));

        // Automatic cannot grow past the internal capacity.
        let buf = av_bprint_init(2000, AV_BPRINT_SIZE_AUTOMATIC);
        assert_eq!((buf.size(), buf.size_max()), (1004, 1004));

        // A 2000-byte initial size with a 4000 limit doubles 1004 to 2008.
        let buf = av_bprint_init(2000, 4000);
        assert_eq!((buf.size(), buf.size_max()), (2008, 4000));
        assert_eq!(buf.len(), 0);
    }

    #[test]
    fn appends_truncate_at_size_max_but_count_the_full_length() {
        let mut buf = av_bprint_init(0, 8);
        av_bprint_append_data(&mut buf, b"abcdefghijklmnopqrst");
        assert_eq!(buf.len(), 20);
        assert_eq!(buf.size(), 8);
        assert!(!buf.is_complete());
        assert_eq!(buf.contents(), b"abcdefg");
        assert_eq!(av_bprint_finalize(&mut buf), b"abcdefg".to_vec());
        assert_eq!(buf.size(), 8);
    }

    #[test]
    fn unlimited_append_grows_to_twice_the_buffer() {
        let mut buf = av_bprint_init(0, AV_BPRINT_SIZE_UNLIMITED);
        let data: Vec<u8> = (0..2000).map(|i| (i % 251) as u8).collect();
        av_bprint_append_data(&mut buf, &data);
        assert_eq!(buf.len(), 2000);
        assert_eq!(buf.size(), 2008);
        assert!(buf.is_complete());
        assert_eq!(buf.contents(), &data[..]);
        assert_eq!(av_bprint_finalize(&mut buf), data);
        assert_eq!(buf.size(), 2001);
    }

    #[test]
    fn a_limit_equal_to_the_data_length_loses_the_terminator() {
        let mut buf = av_bprint_init(0, 2000);
        let data = vec![b'x'; 2000];
        av_bprint_append_data(&mut buf, &data);
        assert_eq!((buf.len(), buf.size()), (2000, 2000));
        assert!(!buf.is_complete());
        assert_eq!(buf.contents().len(), 1999);
        let out = av_bprint_finalize(&mut buf);
        assert_eq!(out.len(), 1999);
        assert!(out.iter().all(|&byte| byte == b'x'));
    }

    #[test]
    fn count_only_tracks_length_without_storing_bytes() {
        let mut buf = av_bprint_init(0, AV_BPRINT_SIZE_COUNT_ONLY);
        av_bprint_append_data(&mut buf, b"hello");
        assert_eq!((buf.len(), buf.size()), (5, 0));
        assert!(!buf.is_complete());
        assert!(buf.contents().is_empty());
        assert!(av_bprint_finalize(&mut buf).is_empty());
    }

    #[test]
    fn chars_printf_and_clear_match_the_original() {
        let mut buf = av_bprint_init(0, AV_BPRINT_SIZE_UNLIMITED);
        av_bprint_chars(&mut buf, b'-', 3);
        av_bprintf(&mut buf, format_args!("{}:{}", "ab", 42));
        assert_eq!(buf.contents(), b"---ab:42");
        av_bprint_clear(&mut buf);
        assert_eq!((buf.len(), buf.size()), (0, 1004));
        assert_eq!(buf.contents(), b"");
    }

    #[test]
    fn get_buffer_returns_the_room_and_can_grow() {
        let mut buf = av_bprint_init(0, 8);
        assert_eq!(av_bprint_get_buffer(&mut buf, 100).len(), 8);
        assert_eq!((buf.size(), buf.len()), (8, 0));

        let mut buf = av_bprint_init(0, 4000);
        assert_eq!(av_bprint_get_buffer(&mut buf, 2000).len(), 2008);
        assert_eq!(buf.size(), 2008);

        let mut buf = av_bprint_init(0, AV_BPRINT_SIZE_COUNT_ONLY);
        assert_eq!(av_bprint_get_buffer(&mut buf, 5).len(), 0);
    }

    #[test]
    fn advance_records_bytes_written_through_get_buffer() {
        let mut buf = av_bprint_init(0, 32);
        {
            let area = av_bprint_get_buffer(&mut buf, 4);
            area[..4].copy_from_slice(b"wxyz");
        }
        av_bprint_advance(&mut buf, 4);
        assert_eq!(buf.contents(), b"wxyz");
        assert_eq!(buf.len(), 4);
    }

    #[test]
    fn init_for_buffer_is_bounded() {
        let mut buf = av_bprint_init_for_buffer(8);
        av_bprint_append_data(&mut buf, b"abcdefghijklmnopqrst");
        assert_eq!((buf.len(), buf.size(), buf.size_max()), (20, 8, 8));
        assert!(!buf.is_complete());
        assert_eq!(buf.contents(), b"abcdefg");
        assert_eq!(av_bprint_finalize(&mut buf), b"abcdefg".to_vec());

        let buf = av_bprint_init_for_buffer(0);
        assert_eq!((buf.size(), buf.size_max()), (0, 0));
    }

    #[test]
    fn grow_wraps_like_unsigned_c() {
        let mut buf = av_bprint_init(0, AV_BPRINT_SIZE_COUNT_ONLY);
        av_bprint_chars(&mut buf, b'x', 0xFFFF_FFF0);
        assert_eq!(buf.len(), 0xFFFF_FFF0);
        av_bprint_chars(&mut buf, b'x', 0x20);
        assert_eq!(buf.len(), 0xFFFF_FFF0u32.wrapping_add(10));
    }

    #[test]
    fn escape_appends_like_av_bprint_escape() {
        let mut buf = av_bprint_init(1, AV_BPRINT_SIZE_UNLIMITED);
        av_bprint_escape(&mut buf, b"a b'c", None, AV_ESCAPE_MODE_BACKSLASH, 0);
        assert_eq!(buf.contents(), b"a b\\'c");

        let mut buf = av_bprint_init(1, AV_BPRINT_SIZE_UNLIMITED);
        av_bprint_escape(&mut buf, b"a'b", None, AV_ESCAPE_MODE_QUOTE, 0);
        assert_eq!(buf.contents(), b"'a'\\''b'");

        let mut buf = av_bprint_init(1, AV_BPRINT_SIZE_UNLIMITED);
        av_bprint_escape(
            &mut buf,
            b"a&b<c",
            None,
            AV_ESCAPE_MODE_XML,
            AV_ESCAPE_FLAG_XML_SINGLE_QUOTES,
        );
        assert_eq!(buf.contents(), b"a&amp;b&lt;c");
    }

    #[cfg(windows)]
    #[test]
    fn strftime_formats_the_broken_down_time() {
        let mut buf = av_bprint_init(0, AV_BPRINT_SIZE_UNLIMITED);
        let tm = Tm {
            tm_year: 124,
            tm_mon: 1,
            tm_mday: 29,
            tm_hour: 13,
            tm_min: 45,
            tm_sec: 6,
            ..Tm::default()
        };
        av_bprint_strftime(&mut buf, b"%Y-%m-%d %H:%M:%S", &tm);
        assert_eq!(buf.contents(), b"2024-02-29 13:45:06");
    }

    #[cfg(windows)]
    #[test]
    fn strftime_falls_back_for_a_bounded_buffer() {
        let mut buf = av_bprint_init(1, 8);
        let tm = Tm {
            tm_year: 124,
            tm_mon: 0,
            tm_mday: 2,
            ..Tm::default()
        };
        av_bprint_strftime(&mut buf, b"%Y-%m-%d", &tm);
        assert_eq!((buf.len(), buf.size()), (10, 8));
        assert!(!buf.is_complete());
        assert_eq!(buf.contents(), b"2024-01");
    }

    #[cfg(windows)]
    #[test]
    fn strftime_marks_output_that_cannot_fit() {
        let mut buf = av_bprint_init(1, 8);
        let fmt = b"%Y".repeat(300);
        let tm = Tm {
            tm_year: 124,
            ..Tm::default()
        };
        av_bprint_strftime(&mut buf, &fmt, &tm);
        assert_eq!((buf.len(), buf.size()), (8, 8));
        assert_eq!(buf.contents(), b"[trunca");
    }
}
