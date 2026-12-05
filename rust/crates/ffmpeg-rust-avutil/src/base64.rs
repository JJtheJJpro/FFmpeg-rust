//! Base64 encoding and decoding.
//!
//! Rust counterpart of `libavutil/base64.c`, `libavutil/base64.h` and
//! `libavutil/base64_internal.h`.
//!
//! The original files are licensed under the GNU Lesser General Public License;
//! see `libavutil/base64.c` in the original tree for the full notice.

use crate::error::AVERROR_INVALIDDATA;

/// `map2[256]` transcribed from `libavutil/base64.c`.
///
/// `0xfe` marks an end-of-data character (NUL or `'='`), `0xff` an invalid
/// byte, and values below `0x40` the decoded six-bit group.
const MAP2: [u8; 256] = [
    0xfe, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, //
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, //
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, //
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x3e, 0xff, 0xff, 0xff, 0x3f, //
    0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3a, 0x3b, 0x3c, 0x3d, 0xff, 0xff, //
    0xff, 0xfe, 0xff, 0xff, 0xff, 0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, //
    0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c, 0x0d, 0x0e, 0x0f, 0x10, 0x11, 0x12, //
    0x13, 0x14, 0x15, 0x16, 0x17, 0x18, 0x19, 0xff, 0xff, 0xff, 0xff, 0xff, //
    0xff, 0x1a, 0x1b, 0x1c, 0x1d, 0x1e, 0x1f, 0x20, 0x21, 0x22, 0x23, 0x24, //
    0x25, 0x26, 0x27, 0x28, 0x29, 0x2a, 0x2b, 0x2c, 0x2d, 0x2e, 0x2f, 0x30, //
    0x31, 0x32, 0x33, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, //
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, //
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, //
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, //
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, //
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, //
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, //
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, //
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, //
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, //
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, //
    0xff, 0xff, 0xff, 0xff,
];

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Decoded failure details: the position within the group that failed, the
/// value `map2` produced, and the bits accumulated from the preceding bytes.
struct GroupError {
    pos: usize,
    bits: u8,
    v: u32,
}

/// Decode one four-character group into 24 bits.
///
/// Bytes past the end of the input are treated as NUL, matching the original's
/// reads of its NUL-terminated string.
fn decode_group(input: &[u8], inpos: usize) -> Result<u32, GroupError> {
    let mut v = 0u32;
    for i in 0..4 {
        let byte = input.get(inpos + i).copied().unwrap_or(0);
        let bits = MAP2[usize::from(byte)];
        if bits & 0x80 != 0 {
            return Err(GroupError { pos: i, bits, v });
        }
        v = if i == 0 {
            u32::from(bits)
        } else {
            (v << 6) + u32::from(bits)
        };
    }
    Ok(v)
}

/// Store the low byte of `value` if the output buffer still has room, exactly
/// like the original's guarded `*dst++ = value` stores.
fn put(out: &mut [u8], dst: &mut usize, value: u32) {
    if *dst < out.len() {
        out[*dst] = value as u8;
        *dst += 1;
    }
}

/// Emit whatever the trailing group still contributes and report the result.
///
/// This is the `out3`/`out2`/`out1`/`out0` tail of the original.
fn finish(out: &mut [u8], mut dst: usize, err: &GroupError) -> i32 {
    match err.pos {
        3 => {
            put(out, &mut dst, err.v >> 10);
            put(out, &mut dst, err.v << 2 >> 4);
        }
        2 => put(out, &mut dst, err.v >> 4),
        _ => {}
    }

    if err.bits & 1 != 0 {
        AVERROR_INVALIDDATA
    } else {
        dst as i32
    }
}

/// Decode a base64 string.
///
/// Mirrors `av_base64_decode()`: `input` is read up to its first NUL, and the
/// returned value is the number of bytes written, or a negative error code for
/// invalid input. Passing an empty `out` performs the validity check only,
/// like passing `NULL` as the output buffer in the original.
pub fn base64_decode(out: &mut [u8], input: &[u8]) -> i32 {
    let end = input.iter().position(|&b| b == 0).unwrap_or(input.len());
    let input = &input[..end];

    let mut dst = 0usize;
    let mut inpos = 0usize;
    let out_len = out.len();

    // Whole groups, while at least four bytes of room remain.
    while out_len - dst > 3 {
        match decode_group(input, inpos) {
            Ok(v) => {
                out[dst] = (v >> 16) as u8;
                out[dst + 1] = (v >> 8) as u8;
                out[dst + 2] = v as u8;
                dst += 3;
                inpos += 4;
            }
            Err(err) => return finish(out, dst, &err),
        }
    }

    // One more group if any room is left: only the bytes that fit are written.
    if out_len - dst > 0 {
        match decode_group(input, inpos) {
            Ok(v) => {
                for shift in [16, 8, 0] {
                    if dst < out_len {
                        out[dst] = (v >> shift) as u8;
                        dst += 1;
                    }
                }
                inpos += 4;
            }
            Err(err) => return finish(out, dst, &err),
        }
    }

    // Validity check: keep consuming groups until the data ends or is invalid.
    loop {
        match decode_group(input, inpos) {
            Ok(_) => inpos += 4,
            Err(err) => return finish(out, dst, &err),
        }
    }
}

/// Output size in bytes needed to encode `in_size` bytes, including the NUL
/// terminator. Equivalent to `AV_BASE64_SIZE`.
pub const fn base64_encode_size(in_size: usize) -> usize {
    in_size.div_ceil(3) * 4 + 1
}

/// Output size in bytes needed to decode a string of `len` characters.
/// Equivalent to `AV_BASE64_DECODE_SIZE`.
pub const fn base64_decode_size(len: usize) -> usize {
    len * 3 / 4
}

/// Encode data to base64, NUL-terminating the result.
///
/// Returns the number of characters written (excluding the terminator), or
/// `None` when the output buffer is too small, mirroring the original's
/// `NULL` return. The AArch64 NEON path in `av_base64_encode()` is an
/// optimization with identical output; this port implements the C reference
/// encoder it falls back to.
pub fn base64_encode(out: &mut [u8], input: &[u8]) -> Option<usize> {
    if input.len() >= (u32::MAX / 4) as usize || out.len() < base64_encode_size(input.len()) {
        return None;
    }

    let mut dst = 0usize;
    let mut i = 0usize;

    // `AV_RB32(in)` reads four bytes; only the first three are consumed.
    while input.len() - i > 3 {
        let bits = u32::from_be_bytes([input[i], input[i + 1], input[i + 2], input[i + 3]]);
        i += 3;
        out[dst] = B64[(bits >> 26) as usize];
        out[dst + 1] = B64[((bits >> 20) & 0x3f) as usize];
        out[dst + 2] = B64[((bits >> 14) & 0x3f) as usize];
        out[dst + 3] = B64[((bits >> 8) & 0x3f) as usize];
        dst += 4;
    }

    let mut bits = 0u32;
    let mut shift = 0i32;
    while i < input.len() {
        bits = (bits << 8) + u32::from(input[i]);
        i += 1;
        shift += 8;
    }
    while shift > 0 {
        out[dst] = B64[(((bits << 6) >> shift) & 0x3f) as usize];
        dst += 1;
        shift -= 6;
    }
    while dst & 3 != 0 {
        out[dst] = b'=';
        dst += 1;
    }
    out[dst] = 0;

    Some(dst)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decode_str(input: &str) -> (i32, Vec<u8>) {
        let mut out = vec![0u8; base64_decode_size(input.len())];
        let n = base64_decode(&mut out, input.as_bytes());
        if n < 0 {
            return (n, Vec::new());
        }
        out.truncate(n as usize);
        (n, out)
    }

    fn encode_str(input: &[u8]) -> String {
        let mut out = vec![0u8; base64_encode_size(input.len())];
        let n = base64_encode(&mut out, input).expect("buffer sized by base64_encode_size");
        assert_eq!(out[n], 0, "missing NUL terminator");
        String::from_utf8(out[..n].to_vec()).unwrap()
    }

    #[test]
    fn rfc4648_decode_vectors() {
        assert_eq!(decode_str("").1, b"");
        assert_eq!(decode_str("Zg==").1, b"f");
        assert_eq!(decode_str("Zm8=").1, b"fo");
        assert_eq!(decode_str("Zm9v").1, b"foo");
        assert_eq!(decode_str("Zm9vYg==").1, b"foob");
        assert_eq!(decode_str("Zm9vYmE=").1, b"fooba");
        assert_eq!(decode_str("Zm9vYmFy").1, b"foobar");
    }

    #[test]
    fn rfc4648_encode_vectors() {
        assert_eq!(encode_str(b""), "");
        assert_eq!(encode_str(b"f"), "Zg==");
        assert_eq!(encode_str(b"fo"), "Zm8=");
        assert_eq!(encode_str(b"foo"), "Zm9v");
        assert_eq!(encode_str(b"foob"), "Zm9vYg==");
        assert_eq!(encode_str(b"fooba"), "Zm9vYmE=");
        assert_eq!(encode_str(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn round_trip_across_group_boundaries() {
        let data: Vec<u8> = (0..512u32).map(|i| (i * 37 + 11) as u8).collect();
        for len in 0..64 {
            let slice = &data[..len];
            let encoded = encode_str(slice);
            let (n, decoded) = decode_str(&encoded);
            assert_eq!(n, len as i32, "length {len} encode/decode length");
            assert_eq!(decoded, slice, "length {len} round trip");
        }
    }

    #[test]
    fn invalid_character_is_reported() {
        // 0xff marks a byte outside the base64 alphabet.
        assert_eq!(decode_str("Zm9v!").0, AVERROR_INVALIDDATA);
        assert_eq!(decode_str("!!!!").0, AVERROR_INVALIDDATA);
        // A NUL in the middle ends decoding, as in the original.
        assert_eq!(decode_str("Zm9v\0YmFy").1, b"foo");
    }

    #[test]
    fn short_output_buffer_truncates() {
        let mut out = [0u8; 2];
        let n = base64_decode(&mut out, b"Zm9vYmFy");
        assert_eq!(n, 2);
        assert_eq!(&out, b"fo");
    }

    #[test]
    fn empty_output_buffer_is_a_validity_check() {
        let mut nothing: [u8; 0] = [];
        assert_eq!(base64_decode(&mut nothing, b"Zm9vYmFy"), 0);
        assert_eq!(base64_decode(&mut nothing, b"Zm9v!"), AVERROR_INVALIDDATA);
    }

    #[test]
    fn encode_reports_insufficient_space() {
        let mut small = [0u8; 4];
        assert_eq!(base64_encode(&mut small, b"foo"), None);
        assert_eq!(base64_encode_size(3), 5);
    }
}
