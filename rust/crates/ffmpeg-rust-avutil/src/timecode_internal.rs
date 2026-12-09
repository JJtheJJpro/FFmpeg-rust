//! Internal SMPTE timecode field parser.
//!
//! Rust counterpart of `libavutil/timecode_internal.c` and
//! `libavutil/timecode_internal.h`.

use crate::rational::{Rational, cmp_q, make_q};

/// The fields unpacked from a 32-bit SMPTE timecode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SmpteFields {
    pub drop: bool,
    pub hh: u32,
    pub mm: u32,
    pub ss: u32,
    pub ff: u32,
}

fn bcd2uint(bcd: u8) -> u32 {
    let low = u32::from(bcd & 0x0f);
    let high = u32::from(bcd >> 4);
    if low > 9 || high > 9 {
        0
    } else {
        low + 10 * high
    }
}

/// `ff_timecode_set_smpte()`: unpack SMPTE fields from a 32-bit timecode.
#[must_use]
pub fn ff_timecode_set_smpte(
    rate: Rational,
    tcsmpte: u32,
    prevent_df: bool,
    skip_field: bool,
) -> SmpteFields {
    let mut fields = SmpteFields {
        drop: tcsmpte & (1 << 30) != 0 && !prevent_df,
        hh: bcd2uint((tcsmpte & 0x3f) as u8),
        mm: bcd2uint(((tcsmpte >> 8) & 0x7f) as u8),
        ss: bcd2uint(((tcsmpte >> 16) & 0x7f) as u8),
        ff: bcd2uint(((tcsmpte >> 24) & 0x3f) as u8),
    };

    if cmp_q(rate, make_q(30, 1)) == 1 {
        fields.ff <<= 1;
        if !skip_field {
            if cmp_q(rate, make_q(50, 1)) == 0 {
                fields.ff += u32::from(tcsmpte & (1 << 7) != 0);
            } else {
                fields.ff += u32::from(tcsmpte & (1 << 23) != 0);
            }
        }
    }

    fields
}
