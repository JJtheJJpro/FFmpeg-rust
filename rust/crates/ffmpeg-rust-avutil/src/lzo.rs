//! LZO 1x decompression.
//!
//! Rust counterpart of `libavutil/lzo.c` and `libavutil/lzo.h`.
//!
//! The original files are licensed under the GNU Lesser General Public License;
//! see `libavutil/lzo.c` in the original tree for the full notice.
//!
//! [`av_lzo1x_decode`] takes slices and returns the bytes written, the bytes
//! read, and the original error flags. It never reads or writes past the
//! slices, so the original input and output padding is not required. A short
//! input is reported with [`AV_LZO_INPUT_DEPLETED`] instead of being read as
//! padding.

use crate::mem;

/// End of the input buffer reached before decoding finished.
pub const AV_LZO_INPUT_DEPLETED: u32 = 1;
/// Decoded data did not fit into the output buffer.
pub const AV_LZO_OUTPUT_FULL: u32 = 2;
/// A reference to previously decoded data was wrong.
pub const AV_LZO_INVALID_BACKPTR: u32 = 4;
/// A non-specific error in the compressed bitstream.
pub const AV_LZO_ERROR: u32 = 8;

/// Result of one [`av_lzo1x_decode`] call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DecodeResult {
    /// Number of bytes written to the output slice.
    pub written: usize,
    /// Number of input bytes read.
    pub read: usize,
    /// A combination of the `AV_LZO_*` error flags.
    pub error: u32,
}

struct Decoder<'a> {
    input: &'a [u8],
    pos: usize,
    output: &'a mut [u8],
    written: usize,
    error: u32,
}

impl Decoder<'_> {
    fn get_byte(&mut self) -> u8 {
        if self.pos < self.input.len() {
            let byte = self.input[self.pos];
            self.pos += 1;
            byte
        } else {
            self.error |= AV_LZO_INPUT_DEPLETED;
            1
        }
    }

    fn get_len(&mut self, x: u8, mask: u8) -> usize {
        let mut count = usize::from(x & mask);
        if count == 0 {
            let mut next = self.get_byte();
            while next == 0 {
                // Keep the original INT_MAX guard before another 255 is added.
                if count >= i32::MAX as usize - 1000 {
                    self.error |= AV_LZO_ERROR;
                    break;
                }
                count += 255;
                next = self.get_byte();
            }
            count += usize::from(mask) + usize::from(next);
        }
        count
    }

    fn copy(&mut self, mut count: usize) {
        let input_left = self.input.len() - self.pos;
        if count > input_left {
            count = input_left;
            self.error |= AV_LZO_INPUT_DEPLETED;
        }
        let output_left = self.output.len() - self.written;
        if count > output_left {
            count = output_left;
            self.error |= AV_LZO_OUTPUT_FULL;
        }
        self.output[self.written..self.written + count]
            .copy_from_slice(&self.input[self.pos..self.pos + count]);
        self.pos += count;
        self.written += count;
    }

    fn copy_backptr(&mut self, back: usize, count: usize) {
        if self.written < back {
            self.error |= AV_LZO_INVALID_BACKPTR;
            return;
        }
        let output_left = self.output.len() - self.written;
        let count = if count > output_left {
            self.error |= AV_LZO_OUTPUT_FULL;
            output_left
        } else {
            count
        };
        mem::av_memcpy_backptr(self.output, self.written, back, count)
            .expect("back-reference was checked");
        self.written += count;
    }
}

/// `av_lzo1x_decode()`: decode one LZO 1x stream.
///
/// `output` is the destination buffer and `input` is the compressed stream.
/// The result's `error` field is zero on success. `read` and `written` replace
/// the original `inlen` and `outlen` output parameters.
pub fn av_lzo1x_decode(output: &mut [u8], input: &[u8]) -> DecodeResult {
    if output.is_empty() || input.is_empty() {
        let mut error = 0;
        if output.is_empty() {
            error |= AV_LZO_OUTPUT_FULL;
        }
        if input.is_empty() {
            error |= AV_LZO_INPUT_DEPLETED;
        }
        return DecodeResult {
            written: 0,
            read: 0,
            error,
        };
    }

    let mut decoder = Decoder {
        input,
        pos: 0,
        output,
        written: 0,
        error: 0,
    };
    // The original stores x & 3, but only tests whether it is zero.
    let mut state = false;
    let mut x = decoder.get_byte();

    if x > 17 {
        decoder.copy(usize::from(x - 17));
        x = decoder.get_byte();
        if x < 16 {
            decoder.error |= AV_LZO_ERROR;
        }
    }

    while decoder.error == 0 {
        let mut count;
        let mut back;

        if x > 15 {
            if x > 63 {
                count = usize::from((x >> 5) - 1);
                back = (usize::from(decoder.get_byte()) << 3) + usize::from((x >> 2) & 7) + 1;
            } else if x > 31 {
                count = decoder.get_len(x, 31);
                x = decoder.get_byte();
                back = (usize::from(decoder.get_byte()) << 6) + usize::from(x >> 2) + 1;
            } else {
                count = decoder.get_len(x, 7);
                back = (1 << 14) + (usize::from(x & 8) << 11);
                x = decoder.get_byte();
                back += (usize::from(decoder.get_byte()) << 6) + usize::from(x >> 2);
                if back == (1 << 14) {
                    if count != 1 {
                        decoder.error |= AV_LZO_ERROR;
                    }
                    break;
                }
            }
        } else if !state {
            count = decoder.get_len(x, 15);
            decoder.copy(count + 3);
            x = decoder.get_byte();
            if x > 15 {
                continue;
            }
            count = 1;
            back = (1 << 11) + (usize::from(decoder.get_byte()) << 2) + usize::from(x >> 2) + 1;
        } else {
            count = 0;
            back = (usize::from(decoder.get_byte()) << 2) + usize::from(x >> 2) + 1;
        }

        decoder.copy_backptr(back, count + 2);
        let low = x & 3;
        state = low != 0;
        count = usize::from(low);
        decoder.copy(count);
        x = decoder.get_byte();
    }

    DecodeResult {
        written: decoder.written,
        read: decoder.pos,
        error: decoder.error,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PATTERN: &str = "510b30557a9fc4e90e33587da2c7ec11365b80a5caef14395e83a8cdf2173c6186abd0f51a3f6489aed3f81d42678cb1d6fb20456a8fb4d9fe23486d92b7dc0126110000";
    const ZEROS: &str = "02000000000020cb10000c000000000000000000000000000000110000";
    const REPEAT: &str =
        "05414243444142434420c31c0000024142434441424344414243444142434441424344110000";

    fn hex_decode(text: &str) -> Vec<u8> {
        text.as_bytes()
            .chunks(2)
            .map(|pair| u8::from_str_radix(core::str::from_utf8(pair).unwrap(), 16).unwrap())
            .collect()
    }

    #[test]
    fn generated_streams_decode() {
        let mut out = [0u8; 256];
        let result = av_lzo1x_decode(&mut out, &hex_decode(PATTERN));
        assert_eq!(
            result,
            DecodeResult {
                written: 64,
                read: 68,
                error: 0
            }
        );
        for (i, byte) in out[..64].iter().enumerate() {
            assert_eq!(*byte, (i * 37 + 11) as u8);
        }

        let result = av_lzo1x_decode(&mut out, &hex_decode(ZEROS));
        assert_eq!(
            result,
            DecodeResult {
                written: 256,
                read: 29,
                error: 0
            }
        );
        assert_eq!(out, [0u8; 256]);

        let result = av_lzo1x_decode(&mut out, &hex_decode(REPEAT));
        assert_eq!(
            result,
            DecodeResult {
                written: 256,
                read: 38,
                error: 0
            }
        );
        assert!(out.iter().enumerate().all(|(i, b)| *b == b"ABCD"[i % 4]));
    }

    #[test]
    fn short_output_and_input_are_flagged() {
        let mut short = [0u8; 16];
        let result = av_lzo1x_decode(&mut short, &hex_decode(ZEROS));
        assert_eq!(result.written, 16);
        assert_eq!(result.error, AV_LZO_OUTPUT_FULL);

        let result = av_lzo1x_decode(&mut [0u8; 16], &[]);
        assert_eq!(
            result,
            DecodeResult {
                written: 0,
                read: 0,
                error: AV_LZO_INPUT_DEPLETED
            }
        );

        let result = av_lzo1x_decode(&mut [], &hex_decode(PATTERN));
        assert_eq!(result.error, AV_LZO_OUTPUT_FULL);
    }

    #[test]
    fn invalid_streams_are_flagged() {
        let mut out = [0u8; 16];
        let result = av_lzo1x_decode(&mut out, &hex_decode("11040000"));
        assert_eq!(result.written, 0);
        assert_eq!(result.read, 4);
        assert_eq!(result.error, AV_LZO_INVALID_BACKPTR);

        let mut bad_header = vec![0x20];
        bad_header.extend_from_slice(&[0x41; 15]);
        bad_header.push(0x00);
        let result = av_lzo1x_decode(&mut out, &bad_header);
        assert_eq!(
            result,
            DecodeResult {
                written: 15,
                read: 17,
                error: AV_LZO_ERROR
            }
        );
    }
}
