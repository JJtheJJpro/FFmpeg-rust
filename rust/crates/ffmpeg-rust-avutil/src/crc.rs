//! CRC (cyclic redundancy check).
//!
//! Rust counterpart of `libavutil/crc.c` and `libavutil/crc.h`.
//!
//! The original files are licensed under the GNU Lesser General Public License;
//! see `libavutil/crc.c` in the original tree for the full notice.

use std::sync::OnceLock;

/// One table entry.
pub type AvCrc = u32;

/// Number of entries in a checksum table, including the marker at index 256.
pub const CRC_TABLE_SIZE: usize = 257;

/// Standard polynomials, in the order of `AVCRCId`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(usize)]
pub enum AvCrcId {
    Crc8Atm = 0,
    Crc16Ansi = 1,
    Crc16Ccitt = 2,
    Crc32Ieee = 3,
    Crc32IeeeLe = 4,
    Crc16AnsiLe = 5,
    Crc24Ieee = 6,
    Crc8Ebu = 7,
}

impl AvCrcId {
    const COUNT: usize = 8;

    /// `(le, bits, poly)` as passed to `av_crc_init()` by `av_crc_get_table()`.
    const fn params(self) -> (bool, u32, u32) {
        match self {
            AvCrcId::Crc8Atm => (false, 8, 0x07),
            AvCrcId::Crc8Ebu => (false, 8, 0x1D),
            AvCrcId::Crc16Ansi => (false, 16, 0x8005),
            AvCrcId::Crc16Ccitt => (false, 16, 0x1021),
            AvCrcId::Crc24Ieee => (false, 24, 0x86_4CFB),
            AvCrcId::Crc32Ieee => (false, 32, 0x04C1_1DB7),
            AvCrcId::Crc32IeeeLe => (true, 32, 0xEDB8_8320),
            AvCrcId::Crc16AnsiLe => (true, 16, 0xA001),
        }
    }
}

/// A checksum table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CrcTable {
    entries: [AvCrc; CRC_TABLE_SIZE],
}

impl CrcTable {
    /// Build a table, equivalent to `av_crc_init()`.
    ///
    /// Returns `None` for the same inputs the original rejects: `bits` outside
    /// 8..=32, or a polynomial that does not fit in `bits`.
    pub fn new(le: bool, bits: u32, poly: u32) -> Option<Self> {
        if !(8..=32).contains(&bits) || u64::from(poly) >= (1u64 << bits) {
            return None;
        }

        let mut entries = [0u32; CRC_TABLE_SIZE];
        for (i, entry) in entries.iter_mut().take(256).enumerate() {
            let c = if le {
                let mut c = i as u32;
                for _ in 0..8 {
                    c = (c >> 1) ^ (poly & (c & 1).wrapping_neg());
                }
                c
            } else {
                let mut c = (i as u32) << 24;
                for _ in 0..8 {
                    // `((int32_t) c) >> 31`: all ones when the top bit is set.
                    let mask = if c & 0x8000_0000 != 0 { u32::MAX } else { 0 };
                    c = (c << 1) ^ ((poly << (32 - bits)) & mask);
                }
                c.swap_bytes()
            };
            *entry = c;
        }
        entries[256] = 1;

        Some(CrcTable { entries })
    }

    /// The table for a standard CRC.
    ///
    /// Equivalent to `av_crc_get_table()`. The original builds these lazily
    /// behind a once-guard too.
    pub fn for_id(id: AvCrcId) -> &'static CrcTable {
        static TABLES: [OnceLock<CrcTable>; AvCrcId::COUNT] =
            [const { OnceLock::new() }; AvCrcId::COUNT];

        let (le, bits, poly) = id.params();
        TABLES[id as usize].get_or_init(|| {
            CrcTable::new(le, bits, poly).expect("standard CRC parameters are valid")
        })
    }

    /// Entry at `index`, for tests and for callers that inspect the table.
    pub fn entry(&self, index: usize) -> AvCrc {
        self.entries[index]
    }
}

/// Calculate the CRC of a block, equivalent to `av_crc()`.
///
/// The original selects a slicing-by-four loop when the table has 1024 entries
/// and a byte-wise loop otherwise, plus architecture-specific implementations
/// on x86 and AArch64. All of them produce the same value; this port
/// implements the byte-wise loop that the 257-entry table uses.
pub fn crc(table: &CrcTable, mut crc: u32, buf: &[u8]) -> u32 {
    for &byte in buf {
        crc = table.entries[usize::from((crc as u8) ^ byte)] ^ (crc >> 8);
    }
    crc
}

#[cfg(test)]
mod tests {
    use super::*;

    // Expected values derived from the compiled tables in libavutil/crc.c:
    // the tables this module generates were checked entry-by-entry against the
    // hardcoded tables there before these numbers were recorded.

    #[test]
    fn generated_tables_match_the_original_hardcoded_tables() {
        // (id, index, value) triples read from the hardcoded tables in crc.c.
        let checks = [
            (AvCrcId::Crc8Atm, 1, 0x07),
            (AvCrcId::Crc8Ebu, 1, 0x1D),
            (AvCrcId::Crc16Ansi, 1, 0x0580),
            (AvCrcId::Crc16Ccitt, 1, 0x2110),
            (AvCrcId::Crc24Ieee, 1, 0xFB_4C86),
            (AvCrcId::Crc32Ieee, 1, 0xB71D_C104),
            (AvCrcId::Crc32IeeeLe, 1, 0x7707_3096),
            (AvCrcId::Crc16AnsiLe, 1, 0xC0C1),
        ];
        for (id, index, want) in checks {
            assert_eq!(
                CrcTable::for_id(id).entry(index),
                want,
                "{id:?} entry {index}"
            );
        }
    }

    #[test]
    fn known_checksums() {
        let cases = [
            (AvCrcId::Crc8Atm, 0x0000_00F4),
            (AvCrcId::Crc8Ebu, 0x0000_0037),
            (AvCrcId::Crc16Ansi, 0x0000_E8FE),
            (AvCrcId::Crc16Ccitt, 0x0000_C331),
            (AvCrcId::Crc24Ieee, 0x0003_E7CD),
            (AvCrcId::Crc32Ieee, 0x7F89_A189),
            (AvCrcId::Crc32IeeeLe, 0x2DFD_2D88),
            (AvCrcId::Crc16AnsiLe, 0x0000_BB3D),
        ];
        for (id, want) in cases {
            assert_eq!(crc(CrcTable::for_id(id), 0, b"123456789"), want, "{id:?}");
        }
    }

    #[test]
    fn empty_input_returns_the_initial_value() {
        assert_eq!(crc(CrcTable::for_id(AvCrcId::Crc32Ieee), 0, b""), 0);
        assert_eq!(crc(CrcTable::for_id(AvCrcId::Crc32Ieee), 42, b""), 42);
    }

    #[test]
    fn chaining_matches_one_shot() {
        let data = b"the quick brown fox jumps over the lazy dog";
        for id in [
            AvCrcId::Crc8Atm,
            AvCrcId::Crc16Ccitt,
            AvCrcId::Crc32Ieee,
            AvCrcId::Crc32IeeeLe,
        ] {
            let table = CrcTable::for_id(id);
            let one_shot = crc(table, 0, data);
            for split in 1..data.len() {
                let (a, b) = data.split_at(split);
                let chained = crc(table, crc(table, 0, a), b);
                assert_eq!(chained, one_shot, "{id:?} split at {split}");
            }
        }
    }

    #[test]
    fn ieee_le_matches_zlib() {
        // zlib's crc32() is this CRC with the documented pre- and post-inversion.
        assert_eq!(
            crc(
                CrcTable::for_id(AvCrcId::Crc32IeeeLe),
                u32::MAX,
                b"123456789"
            ) ^ u32::MAX,
            0xCBF4_3926
        );
    }

    #[test]
    fn init_rejects_invalid_parameters() {
        assert!(CrcTable::new(false, 7, 0x07).is_none());
        assert!(CrcTable::new(false, 33, 0x07).is_none());
        assert!(CrcTable::new(false, 8, 0x100).is_none());
        assert!(CrcTable::new(false, 32, 0x04C1_1DB7).is_some());
    }
}
