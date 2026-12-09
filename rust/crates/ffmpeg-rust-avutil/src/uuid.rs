//! UUID parsing and serialization.
//!
//! Rust counterpart of `libavutil/uuid.c` and `libavutil/uuid.h`.
//!
//! The original files are licensed under the GNU Lesser General Public License;
//! see `libavutil/uuid.c` in the original tree for the full notice.
//!
//! A UUID is an opaque 16-byte value. Parsing returns a fixed array and an
//! error code. Serialization returns an owned lowercase `String`; the caller
//! does not provide a 37-byte buffer.

use crate::error::AVERROR_EINVAL;

/// `AV_UUID_LEN`: the number of bytes in a UUID.
pub const AV_UUID_LEN: usize = 16;

/// `AVUUID`: the binary representation of a UUID.
pub type Uuid = [u8; AV_UUID_LEN];

const HEX_DIGITS: &[u8; 16] = b"0123456789abcdef";

fn xdigit_to_int(byte: u8) -> Option<u8> {
    let lower = byte.to_ascii_lowercase();
    match lower {
        b'0'..=b'9' => Some(lower - b'0'),
        b'a'..=b'f' => Some(lower - b'a' + 10),
        _ => None,
    }
}

/// `av_uuid_parse_range()`: parse exactly 36 bytes.
///
/// The C function takes start and end pointers. The Rust function takes the
/// complete byte range and rejects every length other than 36.
pub fn av_uuid_parse_range(input: &[u8]) -> Result<Uuid, i32> {
    if input.len() != 36 {
        return Err(AVERROR_EINVAL);
    }

    let mut uuid = [0; AV_UUID_LEN];
    let mut position = 0;
    for (index, byte) in uuid.iter_mut().enumerate() {
        if matches!(index, 4 | 6 | 8 | 10) {
            position += 1;
        }

        let high = xdigit_to_int(input[position]).ok_or(AVERROR_EINVAL)?;
        let low = xdigit_to_int(input[position + 1]).ok_or(AVERROR_EINVAL)?;
        *byte = (high << 4) | low;
        position += 2;
    }

    Ok(uuid)
}

/// `av_uuid_parse()`: parse the standard hyphenated representation.
///
/// An embedded NUL is rejected because the C function would see a shorter
/// string at that byte.
pub fn av_uuid_parse(input: &str) -> Result<Uuid, i32> {
    if input.as_bytes().contains(&0) {
        return Err(AVERROR_EINVAL);
    }
    av_uuid_parse_range(input.as_bytes())
}

/// `av_uuid_urn_parse()`: parse a `urn:uuid:` representation.
///
/// The prefix comparison is ASCII case-insensitive, as in the original.
pub fn av_uuid_urn_parse(input: &str) -> Result<Uuid, i32> {
    let bytes = input.as_bytes();
    if bytes.len() < 9 || !bytes[..9].eq_ignore_ascii_case(b"urn:uuid:") {
        return Err(AVERROR_EINVAL);
    }
    av_uuid_parse(&input[9..])
}

/// `av_uuid_unparse()`: serialize a UUID as lowercase hyphenated text.
#[must_use]
pub fn av_uuid_unparse(uuid: &Uuid) -> String {
    let mut output = String::with_capacity(36);

    for (index, byte) in uuid.iter().enumerate() {
        if matches!(index, 4 | 6 | 8 | 10) {
            output.push('-');
        }
        output.push(char::from(HEX_DIGITS[usize::from(byte >> 4)]));
        output.push(char::from(HEX_DIGITS[usize::from(byte & 15)]));
    }

    output
}

/// `av_uuid_equal()`.
#[must_use]
pub fn av_uuid_equal(left: &Uuid, right: &Uuid) -> bool {
    left == right
}

/// `av_uuid_copy()`.
pub fn av_uuid_copy(destination: &mut Uuid, source: &Uuid) {
    *destination = *source;
}

/// `av_uuid_nil()`: set a UUID to the all-zero value.
pub fn av_uuid_nil(uuid: &mut Uuid) {
    *uuid = [0; AV_UUID_LEN];
}

#[cfg(test)]
mod tests {
    use super::*;

    const UUID: Uuid = [
        0x60, 0x21, 0xb2, 0x1e, 0x89, 0x4e, 0x43, 0xff, 0x83, 0x17, 0x1c, 0xa8, 0x91, 0xc1, 0xc4,
        0x9b,
    ];
    const TEXT: &str = "6021b21e-894e-43ff-8317-1ca891c1c49b";
    const UUID_NIL: Uuid = [0; AV_UUID_LEN];

    #[test]
    fn parsing_is_case_insensitive_and_ignores_separator_bytes() {
        assert_eq!(av_uuid_parse(TEXT), Ok(UUID));
        assert_eq!(av_uuid_parse(&TEXT.to_uppercase()), Ok(UUID));
        assert_eq!(
            av_uuid_parse("6021b21e_894e_43ff_8317_1ca891c1c49b"),
            Ok(UUID)
        );
        assert_eq!(av_uuid_parse_range(TEXT.as_bytes()), Ok(UUID));
    }

    #[test]
    fn invalid_lengths_and_characters_are_rejected() {
        assert_eq!(av_uuid_parse(""), Err(AVERROR_EINVAL));
        assert_eq!(
            av_uuid_parse("6021b21e-894e-43ff-8317-1ca891c1c49"),
            Err(AVERROR_EINVAL)
        );
        assert_eq!(
            av_uuid_parse("6021b21e-894e-43ff-8317-1ca891c1c49g"),
            Err(AVERROR_EINVAL)
        );
        assert_eq!(
            av_uuid_parse_range(&TEXT.as_bytes()[..35]),
            Err(AVERROR_EINVAL)
        );
        let mut with_nul = TEXT.to_string();
        with_nul.replace_range(8..9, "\0");
        assert_eq!(av_uuid_parse(&with_nul), Err(AVERROR_EINVAL));

        let mut range_with_nul = TEXT.as_bytes().to_vec();
        range_with_nul[8] = 0;
        assert_eq!(av_uuid_parse_range(&range_with_nul), Ok(UUID));
    }

    #[test]
    fn urn_parsing_requires_the_prefix_at_the_start() {
        assert_eq!(
            av_uuid_urn_parse("urn:uuid:6021b21e-894e-43ff-8317-1ca891c1c49b"),
            Ok(UUID)
        );
        assert_eq!(
            av_uuid_urn_parse("URN:UUID:6021b21e-894e-43ff-8317-1ca891c1c49b"),
            Ok(UUID)
        );
        assert_eq!(
            av_uuid_urn_parse("xurn:uuid:6021b21e-894e-43ff-8317-1ca891c1c49b"),
            Err(AVERROR_EINVAL)
        );
    }

    #[test]
    fn unparse_is_lowercase_and_round_trips() {
        assert_eq!(av_uuid_unparse(&UUID), TEXT);
        assert_eq!(av_uuid_parse(&av_uuid_unparse(&UUID)).unwrap(), UUID);
        assert_eq!(
            av_uuid_unparse(&UUID_NIL),
            "00000000-0000-0000-0000-000000000000"
        );
    }

    #[test]
    fn equality_copy_and_nil_match_the_header_helpers() {
        let mut copy = [0xff; AV_UUID_LEN];
        av_uuid_copy(&mut copy, &UUID);
        assert!(av_uuid_equal(&copy, &UUID));
        assert!(!av_uuid_equal(&UUID, &UUID_NIL));

        av_uuid_nil(&mut copy);
        assert!(av_uuid_equal(&copy, &UUID_NIL));
    }
}
