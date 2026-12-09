//! HDR mastering-display and content-light metadata.
//!
//! Rust counterpart of `libavutil/mastering_display_metadata.c` and
//! `libavutil/mastering_display_metadata.h`.
//!
//! The original files are licensed under the GNU Lesser General Public License;
//! see `libavutil/mastering_display_metadata.c` in the original tree for the
//! full notice.
//!
//! The original returns pointers into frame side-data bytes. Here the C-layout
//! structs own their fields; [`AVMasteringDisplayMetadata::to_bytes`] and
//! [`AVMasteringDisplayMetadata::from_bytes`] convert to and from the payload
//! bytes, and the create-side-data functions return the [`FrameSideData`].
//! `av_mastering_display_metadata_alloc()` and the `_alloc_size` variants
//! become `Default` and the `*_METADATA_SIZE` constants.

use crate::frame::{self, Frame};
use crate::rational::Rational;
use crate::side_data::{
    AV_FRAME_DATA_CONTENT_LIGHT_LEVEL, AV_FRAME_DATA_MASTERING_DISPLAY_METADATA, FrameSideData,
};

/// `AVMasteringDisplayMetadata`: CIE chromaticity and luminance values.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AVMasteringDisplayMetadata {
    /// Primary chromaticity coordinates in r, g, b order.
    pub display_primaries: [[Rational; 2]; 3],
    /// White-point chromaticity coordinates.
    pub white_point: [Rational; 2],
    /// Minimum luminance.
    pub min_luminance: Rational,
    /// Maximum luminance.
    pub max_luminance: Rational,
    /// Nonzero when the primaries and white point are set.
    pub has_primaries: i32,
    /// Nonzero when the luminance values are set.
    pub has_luminance: i32,
}

impl Default for AVMasteringDisplayMetadata {
    fn default() -> Self {
        let zero = Rational { num: 0, den: 1 };
        Self {
            display_primaries: [[zero; 2]; 3],
            white_point: [zero; 2],
            min_luminance: zero,
            max_luminance: zero,
            has_primaries: 0,
            has_luminance: 0,
        }
    }
}

impl AVMasteringDisplayMetadata {
    /// Serialize the C layout, the bytes `create_side_data()` exposes.
    #[must_use]
    pub fn to_bytes(self) -> [u8; MASTERING_DISPLAY_METADATA_SIZE] {
        let mut bytes = [0u8; MASTERING_DISPLAY_METADATA_SIZE];
        let mut offset = 0;
        for rational in self.rationals() {
            bytes[offset..offset + 4].copy_from_slice(&rational.num.to_ne_bytes());
            bytes[offset + 4..offset + 8].copy_from_slice(&rational.den.to_ne_bytes());
            offset += 8;
        }
        bytes[offset..offset + 4].copy_from_slice(&self.has_primaries.to_ne_bytes());
        bytes[offset + 4..offset + 8].copy_from_slice(&self.has_luminance.to_ne_bytes());
        bytes
    }

    /// Read the C layout; `None` when the length does not match.
    #[must_use]
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        if bytes.len() != MASTERING_DISPLAY_METADATA_SIZE {
            return None;
        }
        let rational = |i: usize| Rational {
            num: i32::from_ne_bytes(bytes[i * 8..i * 8 + 4].try_into().unwrap()),
            den: i32::from_ne_bytes(bytes[i * 8 + 4..i * 8 + 8].try_into().unwrap()),
        };
        let rationals: [Rational; 10] = std::array::from_fn(rational);
        let flags = 10 * 8;
        Some(Self {
            display_primaries: [
                [rationals[0], rationals[1]],
                [rationals[2], rationals[3]],
                [rationals[4], rationals[5]],
            ],
            white_point: [rationals[6], rationals[7]],
            min_luminance: rationals[8],
            max_luminance: rationals[9],
            has_primaries: i32::from_ne_bytes(bytes[flags..flags + 4].try_into().unwrap()),
            has_luminance: i32::from_ne_bytes(bytes[flags + 4..flags + 8].try_into().unwrap()),
        })
    }

    fn rationals(&self) -> impl Iterator<Item = Rational> + '_ {
        self.display_primaries
            .iter()
            .flatten()
            .copied()
            .chain([self.white_point[0], self.white_point[1]])
            .chain([self.min_luminance, self.max_luminance])
    }
}

/// `AVContentLightMetadata`: CTA-861.3 light levels.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AVContentLightMetadata {
    /// `MaxCLL`: maximum content light level.
    pub max_cll: u32,
    /// `MaxFALL`: maximum frame-average light level.
    pub max_fall: u32,
}

/// `sizeof(AVMasteringDisplayMetadata)`.
pub const MASTERING_DISPLAY_METADATA_SIZE: usize =
    std::mem::size_of::<AVMasteringDisplayMetadata>();

/// `sizeof(AVContentLightMetadata)`.
pub const CONTENT_LIGHT_METADATA_SIZE: usize = std::mem::size_of::<AVContentLightMetadata>();

/// `av_mastering_display_metadata_create_side_data()`: attach the default
/// payload to `frame` and return the new side-data entry.
pub fn av_mastering_display_metadata_create_side_data(
    frame: &mut Frame,
) -> Result<&mut FrameSideData, i32> {
    let side_data = frame::av_frame_new_side_data(
        frame,
        AV_FRAME_DATA_MASTERING_DISPLAY_METADATA,
        MASTERING_DISPLAY_METADATA_SIZE,
    )?;
    side_data
        .data_mut()?
        .copy_from_slice(&AVMasteringDisplayMetadata::default().to_bytes());
    Ok(side_data)
}

/// `av_content_light_metadata_create_side_data()`: attach the zeroed payload
/// to `frame` and return the new side-data entry.
pub fn av_content_light_metadata_create_side_data(
    frame: &mut Frame,
) -> Result<&mut FrameSideData, i32> {
    let side_data = frame::av_frame_new_side_data(
        frame,
        AV_FRAME_DATA_CONTENT_LIGHT_LEVEL,
        CONTENT_LIGHT_METADATA_SIZE,
    )?;
    Ok(side_data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_the_original() {
        let md = AVMasteringDisplayMetadata::default();
        for pair in md.display_primaries {
            for value in pair {
                assert_eq!(value, Rational { num: 0, den: 1 });
            }
        }
        assert_eq!(md.white_point, [Rational { num: 0, den: 1 }; 2]);
        assert_eq!(md.min_luminance, Rational { num: 0, den: 1 });
        assert_eq!(md.max_luminance, Rational { num: 0, den: 1 });
        assert_eq!(md.has_primaries, 0);
        assert_eq!(md.has_luminance, 0);

        let cl = AVContentLightMetadata::default();
        assert_eq!(cl.max_cll, 0);
        assert_eq!(cl.max_fall, 0);
        assert_eq!(CONTENT_LIGHT_METADATA_SIZE, 8);
    }

    #[test]
    fn bytes_round_trip() {
        let md = AVMasteringDisplayMetadata {
            display_primaries: [
                [
                    Rational {
                        num: 34_000,
                        den: 50_000,
                    },
                    Rational {
                        num: 16_000,
                        den: 50_000,
                    },
                ],
                [
                    Rational {
                        num: 13_250,
                        den: 50_000,
                    },
                    Rational {
                        num: 34_500,
                        den: 50_000,
                    },
                ],
                [
                    Rational {
                        num: 7_500,
                        den: 50_000,
                    },
                    Rational {
                        num: 3_000,
                        den: 50_000,
                    },
                ],
            ],
            white_point: [
                Rational {
                    num: 15_635,
                    den: 50_000,
                },
                Rational {
                    num: 16_450,
                    den: 50_000,
                },
            ],
            min_luminance: Rational {
                num: 50,
                den: 10_000,
            },
            max_luminance: Rational {
                num: 10_000,
                den: 1,
            },
            has_primaries: 1,
            has_luminance: 1,
        };
        assert_eq!(
            AVMasteringDisplayMetadata::from_bytes(&md.to_bytes()),
            Some(md)
        );
        assert_eq!(AVMasteringDisplayMetadata::from_bytes(&[0; 4]), None);
    }
}
