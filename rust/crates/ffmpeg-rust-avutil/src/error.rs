//! Error codes and their descriptions.
//!
//! Rust counterpart of `libavutil/error.c` and `libavutil/error.h`.
//!
//! The original files are licensed under the GNU Lesser General Public License;
//! see `libavutil/error.c` in the original tree for the full notice.

use crate::avstring::av_strlcpy;

/// `AV_ERROR_MAX_STRING_SIZE`: the buffer size `av_err2str()` uses.
pub const AV_ERROR_MAX_STRING_SIZE: usize = 64;

/// `MKTAG(a, b, c, d)` from `libavutil/macros.h`.
const fn mktag(a: u32, b: u32, c: u32, d: u32) -> u32 {
    a | (b << 8) | (c << 16) | (d << 24)
}

/// `FFERRTAG(a, b, c, d)`: the negated tag a library function returns.
const fn fferrtag(a: u8, b: u8, c: u8, d: u8) -> i32 {
    (mktag(a as u32, b as u32, c as u32, d as u32) as i32).wrapping_neg()
}

/// `AVERROR(e)`: a negative error code from a POSIX error number.
///
/// The original selects this form when `EDOM > 0`, which holds on the recorded
/// target; the other branch is the identity.
#[must_use]
pub const fn averror(e: i32) -> i32 {
    e.wrapping_neg()
}

/// `AVUNERROR(e)`: a POSIX error number from a library error code.
#[must_use]
pub const fn avunerror(e: i32) -> i32 {
    e.wrapping_neg()
}

// AVERROR_* from `libavutil/error.h`, in header order.
pub const AVERROR_BSF_NOT_FOUND: i32 = fferrtag(0xF8, b'B', b'S', b'F');
pub const AVERROR_BUG: i32 = fferrtag(b'B', b'U', b'G', b'!');
pub const AVERROR_BUFFER_TOO_SMALL: i32 = fferrtag(b'B', b'U', b'F', b'S');
pub const AVERROR_DECODER_NOT_FOUND: i32 = fferrtag(0xF8, b'D', b'E', b'C');
pub const AVERROR_DEMUXER_NOT_FOUND: i32 = fferrtag(0xF8, b'D', b'E', b'M');
pub const AVERROR_ENCODER_NOT_FOUND: i32 = fferrtag(0xF8, b'E', b'N', b'C');
pub const AVERROR_EOF: i32 = fferrtag(b'E', b'O', b'F', b' ');
pub const AVERROR_EXIT: i32 = fferrtag(b'E', b'X', b'I', b'T');
pub const AVERROR_EXTERNAL: i32 = fferrtag(b'E', b'X', b'T', b' ');
pub const AVERROR_FILTER_NOT_FOUND: i32 = fferrtag(0xF8, b'F', b'I', b'L');
pub const AVERROR_INVALIDDATA: i32 = fferrtag(b'I', b'N', b'D', b'A');
pub const AVERROR_MUXER_NOT_FOUND: i32 = fferrtag(0xF8, b'M', b'U', b'X');
pub const AVERROR_OPTION_NOT_FOUND: i32 = fferrtag(0xF8, b'O', b'P', b'T');
pub const AVERROR_PATCHWELCOME: i32 = fferrtag(b'P', b'A', b'W', b'E');
pub const AVERROR_PROTOCOL_NOT_FOUND: i32 = fferrtag(0xF8, b'P', b'R', b'O');
pub const AVERROR_STREAM_NOT_FOUND: i32 = fferrtag(0xF8, b'S', b'T', b'R');
pub const AVERROR_BUG2: i32 = fferrtag(b'B', b'U', b'G', b' ');
pub const AVERROR_UNKNOWN: i32 = fferrtag(b'U', b'N', b'K', b'N');
pub const AVERROR_EXPERIMENTAL: i32 = -0x2bb2_afa8;
pub const AVERROR_INPUT_CHANGED: i32 = -0x636e_6701;
pub const AVERROR_OUTPUT_CHANGED: i32 = -0x636e_6702;
// The HTTP status tags from `libavutil/error.h`.
pub const AVERROR_HTTP_BAD_REQUEST: i32 = fferrtag(0xF8, b'4', b'0', b'0');
pub const AVERROR_HTTP_UNAUTHORIZED: i32 = fferrtag(0xF8, b'4', b'0', b'1');
pub const AVERROR_HTTP_FORBIDDEN: i32 = fferrtag(0xF8, b'4', b'0', b'3');
pub const AVERROR_HTTP_NOT_FOUND: i32 = fferrtag(0xF8, b'4', b'0', b'4');
pub const AVERROR_HTTP_TOO_MANY_REQUESTS: i32 = fferrtag(0xF8, b'4', b'2', b'9');
pub const AVERROR_HTTP_OTHER_4XX: i32 = fferrtag(0xF8, b'4', b'X', b'X');
pub const AVERROR_HTTP_SERVER_ERROR: i32 = fferrtag(0xF8, b'5', b'X', b'X');

/// The POSIX `errno` values `libavutil/error.c` puts in `STRERROR_LIST`.
///
/// The recorded configure run defines `HAVE_STRERROR_R` to 0 (Windows has no
/// XSI `strerror_r`), so those descriptions are compiled into the error table
/// and are checked before the platform fallback. The numbers are the ones that
/// build sees.
mod errno {
    pub const E2BIG: i32 = 7;
    pub const EACCES: i32 = 13;
    pub const EAGAIN: i32 = 11;
    pub const EBADF: i32 = 9;
    pub const EBUSY: i32 = 16;
    pub const ECHILD: i32 = 10;
    pub const EDEADLK: i32 = 36;
    pub const EDOM: i32 = 33;
    pub const EEXIST: i32 = 17;
    pub const EFAULT: i32 = 14;
    pub const EFBIG: i32 = 27;
    pub const EILSEQ: i32 = 42;
    pub const EINTR: i32 = 4;
    pub const EINVAL: i32 = 22;
    pub const EIO: i32 = 5;
    pub const EISDIR: i32 = 21;
    pub const EMFILE: i32 = 24;
    pub const EMLINK: i32 = 31;
    pub const ENAMETOOLONG: i32 = 38;
    pub const ENFILE: i32 = 23;
    pub const ENODEV: i32 = 19;
    pub const ENOENT: i32 = 2;
    pub const ENOEXEC: i32 = 8;
    pub const ENOLCK: i32 = 39;
    pub const ENOMEM: i32 = 12;
    pub const ENOSPC: i32 = 28;
    pub const ENOSYS: i32 = 40;
    pub const ENOTDIR: i32 = 20;
    pub const ENOTEMPTY: i32 = 41;
    pub const ENOTTY: i32 = 25;
    pub const ENXIO: i32 = 6;
    pub const EPERM: i32 = 1;
    pub const EPIPE: i32 = 32;
    pub const ERANGE: i32 = 34;
    pub const EROFS: i32 = 30;
    pub const ESPIPE: i32 = 29;
    pub const ESRCH: i32 = 3;
    pub const EXDEV: i32 = 18;
}

/// `AVERROR(EILSEQ)`: the invalid-byte-sequence code `av_utf8_decode()` returns.
///
/// The recorded Windows build defines `EILSEQ` as 42; `STRERROR_LIST` above
/// carries the same value.
pub const AVERROR_EILSEQ: i32 = averror(errno::EILSEQ);

/// `AVERROR(EIO)`: the code `av_bprint_alloc()` returns at `size == size_max`.
pub const AVERROR_EIO: i32 = averror(errno::EIO);

/// `AVERROR(ENOMEM)`: the allocation-failure code used by the bprint buffer.
pub const AVERROR_ENOMEM: i32 = averror(errno::ENOMEM);

/// `AVERROR(ENOSPC)`: the full-FIFO code.
pub const AVERROR_ENOSPC: i32 = averror(errno::ENOSPC);

/// `AVERROR(EINVAL)`: the invalid-argument code the dictionary returns.
pub const AVERROR_EINVAL: i32 = averror(errno::EINVAL);
/// `AVERROR(EEXIST)`: the already-exists code side-data cloning returns.
pub const AVERROR_EEXIST: i32 = averror(errno::EEXIST);
/// `AVERROR(ERANGE)`: the out-of-range code option values return.
pub const AVERROR_ERANGE: i32 = averror(errno::ERANGE);
/// `AVERROR(ENOSYS)`: the unimplemented code the pixel-format helpers return.
pub const AVERROR_ENOSYS: i32 = averror(errno::ENOSYS);

/// `error_entries` from `libavutil/error.c`, in table order.
///
/// `BUG2` reuses `BUG`'s description but has its own code. The entries after
/// the `AVERROR_*` tags are the `STRERROR_LIST` entries, present because the
/// recorded build has no XSI `strerror_r`.
///
/// The original also has an `AVERROR_INPUT_AND_OUTPUT_CHANGED` entry, but that
/// constant is the bitwise OR of the two negative change codes and equals
/// `AVERROR_INPUT_CHANGED`. Its entry is therefore unreachable behind the
/// earlier `AVERROR_INPUT_CHANGED` row and is omitted here.
const ERROR_ENTRIES: &[(i32, &str)] = &[
    (AVERROR_BSF_NOT_FOUND, "Bitstream filter not found"),
    (AVERROR_BUG, "Internal bug, should not have happened"),
    (AVERROR_BUG2, "Internal bug, should not have happened"),
    (AVERROR_BUFFER_TOO_SMALL, "Buffer too small"),
    (AVERROR_DECODER_NOT_FOUND, "Decoder not found"),
    (AVERROR_DEMUXER_NOT_FOUND, "Demuxer not found"),
    (AVERROR_ENCODER_NOT_FOUND, "Encoder not found"),
    (AVERROR_EOF, "End of file"),
    (AVERROR_EXIT, "Immediate exit requested"),
    (AVERROR_EXTERNAL, "Generic error in an external library"),
    (AVERROR_FILTER_NOT_FOUND, "Filter not found"),
    (AVERROR_INPUT_CHANGED, "Input changed"),
    (
        AVERROR_INVALIDDATA,
        "Invalid data found when processing input",
    ),
    (AVERROR_MUXER_NOT_FOUND, "Muxer not found"),
    (AVERROR_OPTION_NOT_FOUND, "Option not found"),
    (AVERROR_OUTPUT_CHANGED, "Output changed"),
    (
        AVERROR_PATCHWELCOME,
        "Not yet implemented in FFmpeg, patches welcome",
    ),
    (AVERROR_PROTOCOL_NOT_FOUND, "Protocol not found"),
    (AVERROR_STREAM_NOT_FOUND, "Stream not found"),
    (AVERROR_UNKNOWN, "Unknown error occurred"),
    (AVERROR_EXPERIMENTAL, "Experimental feature"),
    (AVERROR_HTTP_BAD_REQUEST, "Server returned 400 Bad Request"),
    (
        AVERROR_HTTP_UNAUTHORIZED,
        "Server returned 401 Unauthorized (authorization failed)",
    ),
    (
        AVERROR_HTTP_FORBIDDEN,
        "Server returned 403 Forbidden (access denied)",
    ),
    (AVERROR_HTTP_NOT_FOUND, "Server returned 404 Not Found"),
    (
        AVERROR_HTTP_TOO_MANY_REQUESTS,
        "Server returned 429 Too Many Requests",
    ),
    (
        AVERROR_HTTP_OTHER_4XX,
        "Server returned 4XX Client Error, but not one of 40{0,1,3,4}",
    ),
    (
        AVERROR_HTTP_SERVER_ERROR,
        "Server returned 5XX Server Error reply",
    ),
    (averror(errno::E2BIG), "Argument list too long"),
    (averror(errno::EACCES), "Permission denied"),
    (averror(errno::EAGAIN), "Resource temporarily unavailable"),
    (averror(errno::EBADF), "Bad file descriptor"),
    (averror(errno::EBUSY), "Device or resource busy"),
    (averror(errno::ECHILD), "No child processes"),
    (averror(errno::EDEADLK), "Resource deadlock avoided"),
    (averror(errno::EDOM), "Numerical argument out of domain"),
    (averror(errno::EEXIST), "File exists"),
    (averror(errno::EFAULT), "Bad address"),
    (averror(errno::EFBIG), "File too large"),
    (averror(errno::EILSEQ), "Illegal byte sequence"),
    (averror(errno::EINTR), "Interrupted system call"),
    (averror(errno::EINVAL), "Invalid argument"),
    (averror(errno::EIO), "I/O error"),
    (averror(errno::EISDIR), "Is a directory"),
    (averror(errno::EMFILE), "Too many open files"),
    (averror(errno::EMLINK), "Too many links"),
    (averror(errno::ENAMETOOLONG), "File name too long"),
    (averror(errno::ENFILE), "Too many open files in system"),
    (averror(errno::ENODEV), "No such device"),
    (averror(errno::ENOENT), "No such file or directory"),
    (averror(errno::ENOEXEC), "Exec format error"),
    (averror(errno::ENOLCK), "No locks available"),
    (averror(errno::ENOMEM), "Cannot allocate memory"),
    (averror(errno::ENOSPC), "No space left on device"),
    (averror(errno::ENOSYS), "Function not implemented"),
    (averror(errno::ENOTDIR), "Not a directory"),
    (averror(errno::ENOTEMPTY), "Directory not empty"),
    (
        averror(errno::ENOTTY),
        "Inappropriate I/O control operation",
    ),
    (averror(errno::ENXIO), "No such device or address"),
    (averror(errno::EPERM), "Operation not permitted"),
    (averror(errno::EPIPE), "Broken pipe"),
    (averror(errno::ERANGE), "Result too large"),
    (averror(errno::EROFS), "Read-only file system"),
    (averror(errno::ESPIPE), "Illegal seek"),
    (averror(errno::ESRCH), "No such process"),
    (averror(errno::EXDEV), "Cross-device link"),
];

/// The description recorded for `errnum`, if the table has one.
fn error_entry(errnum: i32) -> Option<&'static str> {
    ERROR_ENTRIES
        .iter()
        .find_map(|&(code, message)| (code == errnum).then_some(message))
}

/// `av_strerror()`: write a description of `errnum` into `errbuf`.
///
/// The message is truncated to fit and NUL-terminated when the buffer is not
/// empty, matching the original's `av_strlcpy()` and `snprintf()` calls.
/// Returns 0 when the code has a known description.
///
/// With no XSI `strerror_r` (the recorded build), the original writes
/// `"Error number <errnum> occurred"` and returns -1 for anything not in its
/// table. The port keeps that behavior. A build with `strerror_r` would ask the
/// C library for unknown values instead; the standard `errno` names are all in
/// the table above, so the messages agree there.
pub fn av_strerror(errnum: i32, errbuf: &mut [u8]) -> i32 {
    if let Some(message) = error_entry(errnum) {
        av_strlcpy(errbuf, message.as_bytes());
        return 0;
    }

    // The original uses snprintf() here; both write the same truncated text.
    av_strlcpy(errbuf, format!("Error number {errnum} occurred").as_bytes());
    -1
}

/// `av_make_error_string()`: fill `errbuf` and return it, for chaining.
#[must_use]
pub fn av_make_error_string(errbuf: &mut [u8], errnum: i32) -> &mut [u8] {
    av_strerror(errnum, errbuf);
    errbuf
}

/// The `av_err2str()` macro: a fresh string for `errnum`.
#[must_use]
pub fn av_err2str(errnum: i32) -> String {
    let mut errbuf = [0u8; AV_ERROR_MAX_STRING_SIZE];
    av_strerror(errnum, &mut errbuf);
    let len = errbuf
        .iter()
        .position(|&byte| byte == 0)
        .unwrap_or(errbuf.len());
    String::from_utf8_lossy(&errbuf[..len]).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(buf: &[u8]) -> &str {
        let len = buf
            .iter()
            .position(|&byte| byte == 0)
            .expect("the buffer is NUL-terminated");
        core::str::from_utf8(&buf[..len]).unwrap()
    }

    #[test]
    fn combined_change_bits_resolve_to_input_changed() {
        // The original's `AVERROR_INPUT_AND_OUTPUT_CHANGED` is the bitwise OR
        // of two negative values and happens to equal `AVERROR_INPUT_CHANGED`,
        // so its own table entry is unreachable.
        let combined = AVERROR_INPUT_CHANGED | AVERROR_OUTPUT_CHANGED;
        assert_eq!(combined, AVERROR_INPUT_CHANGED);

        let mut buf = [0u8; AV_ERROR_MAX_STRING_SIZE];
        assert_eq!(av_strerror(combined, &mut buf), 0);
        assert_eq!(text(&buf), "Input changed");
    }

    #[test]
    fn known_codes_are_described_and_unknown_ones_are_numbered() {
        let mut buf = [0u8; AV_ERROR_MAX_STRING_SIZE];
        assert_eq!(av_strerror(AVERROR_EOF, &mut buf), 0);
        assert_eq!(text(&buf), "End of file");

        assert_eq!(av_strerror(AVERROR_INVALIDDATA, &mut buf), 0);
        assert_eq!(text(&buf), "Invalid data found when processing input");

        assert_eq!(av_strerror(averror(errno::ENOENT), &mut buf), 0);
        assert_eq!(text(&buf), "No such file or directory");

        assert_eq!(av_strerror(12345, &mut buf), -1);
        assert_eq!(text(&buf), "Error number 12345 occurred");

        assert_eq!(av_strerror(-12345, &mut buf), -1);
        assert_eq!(text(&buf), "Error number -12345 occurred");
    }

    #[test]
    fn truncation_matches_strlcpy_and_snprintf() {
        // size 0 writes nothing, size 1 only terminates.
        let mut empty: [u8; 0] = [];
        assert_eq!(av_strerror(AVERROR_EOF, &mut empty), 0);

        let mut one = [0xAAu8; 4];
        assert_eq!(av_strerror(AVERROR_EOF, &mut one[..1]), 0);
        assert_eq!(one, [0, 0xAA, 0xAA, 0xAA]);

        let mut four = [0xAAu8; 4];
        assert_eq!(av_strerror(AVERROR_EOF, &mut four), 0);
        assert_eq!(&four, b"End\0");

        // The generic message is truncated the same way.
        let mut generic = [0xAAu8; 8];
        assert_eq!(av_strerror(12345, &mut generic), -1);
        assert_eq!(&generic, b"Error n\0");
    }

    #[test]
    fn error_and_posix_codes_round_trip() {
        for errno_value in [1, 2, 22, 34, 42] {
            assert_eq!(avunerror(averror(errno_value)), errno_value);
        }
        assert_eq!(av_err2str(AVERROR_EOF), "End of file");
    }
}
