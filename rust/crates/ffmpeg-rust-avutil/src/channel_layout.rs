//! Audio channel layouts.
//!
//! Rust counterpart of `libavutil/channel_layout.c` and the core of
//! `libavutil/channel_layout.h`: channel and layout naming, parsing,
//! description, comparison and the native/custom/ambisonic conversions.
//!
//! The C type stores a union of a mask and a heap-allocated custom map. The
//! safe port uses one struct with a `mask` field and a `Vec` of custom
//! channels; only the field selected by `order` is meaningful. The `opaque`
//! pointer is omitted because the port has no native ABI yet. `AVBPrint`
//! output is appended through the ported [`crate::bprint`] module.

use crate::avstring::av_strlcpy;
use crate::bprint::{AVBPrint, av_bprint_append_data, av_bprint_init, av_bprintf};
use crate::error::{AVERROR_EINVAL, AVERROR_ENOMEM, AVERROR_ENOSYS};

/// `AV_CHAN_NONE`.
pub const AV_CHAN_NONE: i32 = -1;
/// `AV_CHAN_UNUSED`.
pub const AV_CHAN_UNUSED: i32 = 0x200;
/// `AV_CHAN_UNKNOWN`.
pub const AV_CHAN_UNKNOWN: i32 = 0x300;
/// `AV_CHAN_AMBISONIC_BASE`.
pub const AV_CHAN_AMBISONIC_BASE: i32 = 0x400;
/// `AV_CHAN_AMBISONIC_END`.
pub const AV_CHAN_AMBISONIC_END: i32 = 0x7ff;

/// `AV_CHANNEL_LAYOUT_RETYPE_FLAG_LOSSLESS`.
pub const AV_CHANNEL_LAYOUT_RETYPE_FLAG_LOSSLESS: i32 = 1 << 0;
/// `AV_CHANNEL_LAYOUT_RETYPE_FLAG_CANONICAL`.
pub const AV_CHANNEL_LAYOUT_RETYPE_FLAG_CANONICAL: i32 = 1 << 1;

/// `enum AVChannel` values used by the name and layout tables.
pub const AV_CHAN_FRONT_LEFT: i32 = 0;
pub const AV_CHAN_FRONT_RIGHT: i32 = 1;
pub const AV_CHAN_FRONT_CENTER: i32 = 2;
pub const AV_CHAN_LOW_FREQUENCY: i32 = 3;
pub const AV_CHAN_BACK_LEFT: i32 = 4;
pub const AV_CHAN_BACK_RIGHT: i32 = 5;
pub const AV_CHAN_FRONT_LEFT_OF_CENTER: i32 = 6;
pub const AV_CHAN_FRONT_RIGHT_OF_CENTER: i32 = 7;
pub const AV_CHAN_BACK_CENTER: i32 = 8;
pub const AV_CHAN_SIDE_LEFT: i32 = 9;
pub const AV_CHAN_SIDE_RIGHT: i32 = 10;
pub const AV_CHAN_TOP_CENTER: i32 = 11;
pub const AV_CHAN_TOP_FRONT_LEFT: i32 = 12;
pub const AV_CHAN_TOP_FRONT_CENTER: i32 = 13;
pub const AV_CHAN_TOP_FRONT_RIGHT: i32 = 14;
pub const AV_CHAN_TOP_BACK_LEFT: i32 = 15;
pub const AV_CHAN_TOP_BACK_CENTER: i32 = 16;
pub const AV_CHAN_TOP_BACK_RIGHT: i32 = 17;
pub const AV_CHAN_STEREO_LEFT: i32 = 29;
pub const AV_CHAN_STEREO_RIGHT: i32 = 30;
pub const AV_CHAN_WIDE_LEFT: i32 = 31;
pub const AV_CHAN_WIDE_RIGHT: i32 = 32;
pub const AV_CHAN_SURROUND_DIRECT_LEFT: i32 = 33;
pub const AV_CHAN_SURROUND_DIRECT_RIGHT: i32 = 34;
pub const AV_CHAN_LOW_FREQUENCY_2: i32 = 35;
pub const AV_CHAN_TOP_SIDE_LEFT: i32 = 36;
pub const AV_CHAN_TOP_SIDE_RIGHT: i32 = 37;
pub const AV_CHAN_BOTTOM_FRONT_CENTER: i32 = 38;
pub const AV_CHAN_BOTTOM_FRONT_LEFT: i32 = 39;
pub const AV_CHAN_BOTTOM_FRONT_RIGHT: i32 = 40;
pub const AV_CHAN_SIDE_SURROUND_LEFT: i32 = 41;
pub const AV_CHAN_SIDE_SURROUND_RIGHT: i32 = 42;
pub const AV_CHAN_TOP_SURROUND_LEFT: i32 = 43;
pub const AV_CHAN_TOP_SURROUND_RIGHT: i32 = 44;
pub const AV_CHAN_BINAURAL_LEFT: i32 = 61;
pub const AV_CHAN_BINAURAL_RIGHT: i32 = 62;

const AV_CH_FRONT_LEFT: u64 = 1 << AV_CHAN_FRONT_LEFT;
const AV_CH_FRONT_RIGHT: u64 = 1 << AV_CHAN_FRONT_RIGHT;
const AV_CH_FRONT_CENTER: u64 = 1 << AV_CHAN_FRONT_CENTER;
const AV_CH_LOW_FREQUENCY: u64 = 1 << AV_CHAN_LOW_FREQUENCY;
const AV_CH_BACK_LEFT: u64 = 1 << AV_CHAN_BACK_LEFT;
const AV_CH_BACK_RIGHT: u64 = 1 << AV_CHAN_BACK_RIGHT;
const AV_CH_FRONT_LEFT_OF_CENTER: u64 = 1 << AV_CHAN_FRONT_LEFT_OF_CENTER;
const AV_CH_FRONT_RIGHT_OF_CENTER: u64 = 1 << AV_CHAN_FRONT_RIGHT_OF_CENTER;
const AV_CH_BACK_CENTER: u64 = 1 << AV_CHAN_BACK_CENTER;
const AV_CH_SIDE_LEFT: u64 = 1 << AV_CHAN_SIDE_LEFT;
const AV_CH_SIDE_RIGHT: u64 = 1 << AV_CHAN_SIDE_RIGHT;
const AV_CH_TOP_CENTER: u64 = 1 << AV_CHAN_TOP_CENTER;
const AV_CH_TOP_FRONT_LEFT: u64 = 1 << AV_CHAN_TOP_FRONT_LEFT;
const AV_CH_TOP_FRONT_CENTER: u64 = 1 << AV_CHAN_TOP_FRONT_CENTER;
const AV_CH_TOP_FRONT_RIGHT: u64 = 1 << AV_CHAN_TOP_FRONT_RIGHT;
const AV_CH_TOP_BACK_LEFT: u64 = 1 << AV_CHAN_TOP_BACK_LEFT;
const AV_CH_TOP_BACK_CENTER: u64 = 1 << AV_CHAN_TOP_BACK_CENTER;
const AV_CH_TOP_BACK_RIGHT: u64 = 1 << AV_CHAN_TOP_BACK_RIGHT;
const AV_CH_STEREO_LEFT: u64 = 1 << AV_CHAN_STEREO_LEFT;
const AV_CH_STEREO_RIGHT: u64 = 1 << AV_CHAN_STEREO_RIGHT;
const AV_CH_WIDE_LEFT: u64 = 1 << AV_CHAN_WIDE_LEFT;
const AV_CH_WIDE_RIGHT: u64 = 1 << AV_CHAN_WIDE_RIGHT;
const AV_CH_LOW_FREQUENCY_2: u64 = 1 << AV_CHAN_LOW_FREQUENCY_2;
const AV_CH_TOP_SIDE_LEFT: u64 = 1 << AV_CHAN_TOP_SIDE_LEFT;
const AV_CH_TOP_SIDE_RIGHT: u64 = 1 << AV_CHAN_TOP_SIDE_RIGHT;
const AV_CH_BOTTOM_FRONT_CENTER: u64 = 1 << AV_CHAN_BOTTOM_FRONT_CENTER;
const AV_CH_BOTTOM_FRONT_LEFT: u64 = 1 << AV_CHAN_BOTTOM_FRONT_LEFT;
const AV_CH_BOTTOM_FRONT_RIGHT: u64 = 1 << AV_CHAN_BOTTOM_FRONT_RIGHT;
const AV_CH_BINAURAL_LEFT: u64 = 1 << AV_CHAN_BINAURAL_LEFT;
const AV_CH_BINAURAL_RIGHT: u64 = 1 << AV_CHAN_BINAURAL_RIGHT;

const LAYOUT_MONO: u64 = AV_CH_FRONT_CENTER;
const LAYOUT_STEREO: u64 = AV_CH_FRONT_LEFT | AV_CH_FRONT_RIGHT;
const LAYOUT_2POINT1: u64 = LAYOUT_STEREO | AV_CH_LOW_FREQUENCY;
const LAYOUT_2_1: u64 = LAYOUT_STEREO | AV_CH_BACK_CENTER;
const LAYOUT_SURROUND: u64 = LAYOUT_STEREO | AV_CH_FRONT_CENTER;
const LAYOUT_3POINT1: u64 = LAYOUT_SURROUND | AV_CH_LOW_FREQUENCY;
const LAYOUT_4POINT0: u64 = LAYOUT_SURROUND | AV_CH_BACK_CENTER;
const LAYOUT_4POINT1: u64 = LAYOUT_4POINT0 | AV_CH_LOW_FREQUENCY;
const LAYOUT_2_2: u64 = LAYOUT_STEREO | AV_CH_SIDE_LEFT | AV_CH_SIDE_RIGHT;
const LAYOUT_QUAD: u64 = LAYOUT_STEREO | AV_CH_BACK_LEFT | AV_CH_BACK_RIGHT;
const LAYOUT_5POINT0: u64 = LAYOUT_SURROUND | AV_CH_SIDE_LEFT | AV_CH_SIDE_RIGHT;
const LAYOUT_5POINT1: u64 = LAYOUT_5POINT0 | AV_CH_LOW_FREQUENCY;
const LAYOUT_5POINT0_BACK: u64 = LAYOUT_SURROUND | AV_CH_BACK_LEFT | AV_CH_BACK_RIGHT;
const LAYOUT_5POINT1_BACK: u64 = LAYOUT_5POINT0_BACK | AV_CH_LOW_FREQUENCY;
const LAYOUT_6POINT0: u64 = LAYOUT_5POINT0 | AV_CH_BACK_CENTER;
const LAYOUT_6POINT0_FRONT: u64 =
    LAYOUT_2_2 | AV_CH_FRONT_LEFT_OF_CENTER | AV_CH_FRONT_RIGHT_OF_CENTER;
const LAYOUT_HEXAGONAL: u64 = LAYOUT_5POINT0_BACK | AV_CH_BACK_CENTER;
const LAYOUT_3POINT1POINT2: u64 = LAYOUT_3POINT1 | AV_CH_TOP_FRONT_LEFT | AV_CH_TOP_FRONT_RIGHT;
const LAYOUT_6POINT1: u64 = LAYOUT_5POINT1 | AV_CH_BACK_CENTER;
const LAYOUT_6POINT1_BACK: u64 = LAYOUT_5POINT1_BACK | AV_CH_BACK_CENTER;
const LAYOUT_6POINT1_FRONT: u64 = LAYOUT_6POINT0_FRONT | AV_CH_LOW_FREQUENCY;
const LAYOUT_7POINT0: u64 = LAYOUT_5POINT0 | AV_CH_BACK_LEFT | AV_CH_BACK_RIGHT;
const LAYOUT_7POINT0_FRONT: u64 =
    LAYOUT_5POINT0 | AV_CH_FRONT_LEFT_OF_CENTER | AV_CH_FRONT_RIGHT_OF_CENTER;
const LAYOUT_7POINT1: u64 = LAYOUT_5POINT1 | AV_CH_BACK_LEFT | AV_CH_BACK_RIGHT;
const LAYOUT_7POINT1_WIDE: u64 =
    LAYOUT_5POINT1 | AV_CH_FRONT_LEFT_OF_CENTER | AV_CH_FRONT_RIGHT_OF_CENTER;
const LAYOUT_7POINT1_WIDE_BACK: u64 =
    LAYOUT_5POINT1_BACK | AV_CH_FRONT_LEFT_OF_CENTER | AV_CH_FRONT_RIGHT_OF_CENTER;
const LAYOUT_5POINT1POINT2: u64 = LAYOUT_5POINT1 | AV_CH_TOP_FRONT_LEFT | AV_CH_TOP_FRONT_RIGHT;
const LAYOUT_5POINT1POINT2_BACK: u64 =
    LAYOUT_5POINT1_BACK | AV_CH_TOP_FRONT_LEFT | AV_CH_TOP_FRONT_RIGHT;
const LAYOUT_OCTAGONAL: u64 =
    LAYOUT_5POINT0 | AV_CH_BACK_LEFT | AV_CH_BACK_CENTER | AV_CH_BACK_RIGHT;
const LAYOUT_CUBE: u64 = LAYOUT_QUAD
    | AV_CH_TOP_FRONT_LEFT
    | AV_CH_TOP_FRONT_RIGHT
    | AV_CH_TOP_BACK_LEFT
    | AV_CH_TOP_BACK_RIGHT;
const LAYOUT_5POINT1POINT4: u64 = LAYOUT_5POINT1POINT2 | AV_CH_TOP_BACK_LEFT | AV_CH_TOP_BACK_RIGHT;
const LAYOUT_5POINT1POINT6: u64 = LAYOUT_5POINT1POINT4 | AV_CH_TOP_FRONT_CENTER | AV_CH_TOP_CENTER;
const LAYOUT_7POINT1POINT2: u64 = LAYOUT_7POINT1 | AV_CH_TOP_FRONT_LEFT | AV_CH_TOP_FRONT_RIGHT;
const LAYOUT_7POINT1POINT4: u64 = LAYOUT_7POINT1POINT2 | AV_CH_TOP_BACK_LEFT | AV_CH_TOP_BACK_RIGHT;
const LAYOUT_7POINT1POINT6: u64 = LAYOUT_7POINT1POINT4 | AV_CH_TOP_FRONT_CENTER | AV_CH_TOP_CENTER;
const LAYOUT_7POINT2POINT3: u64 =
    LAYOUT_7POINT1POINT2 | AV_CH_TOP_BACK_CENTER | AV_CH_LOW_FREQUENCY_2;
const LAYOUT_9POINT1POINT4: u64 =
    LAYOUT_7POINT1POINT4 | AV_CH_FRONT_LEFT_OF_CENTER | AV_CH_FRONT_RIGHT_OF_CENTER;
const LAYOUT_9POINT1POINT6: u64 = LAYOUT_9POINT1POINT4 | AV_CH_TOP_SIDE_LEFT | AV_CH_TOP_SIDE_RIGHT;
const LAYOUT_HEXADECAGONAL: u64 = LAYOUT_OCTAGONAL
    | AV_CH_WIDE_LEFT
    | AV_CH_WIDE_RIGHT
    | AV_CH_TOP_BACK_LEFT
    | AV_CH_TOP_BACK_RIGHT
    | AV_CH_TOP_BACK_CENTER
    | AV_CH_TOP_FRONT_CENTER
    | AV_CH_TOP_FRONT_LEFT
    | AV_CH_TOP_FRONT_RIGHT;
const LAYOUT_BINAURAL: u64 = AV_CH_BINAURAL_LEFT | AV_CH_BINAURAL_RIGHT;
const LAYOUT_STEREO_DOWNMIX: u64 = AV_CH_STEREO_LEFT | AV_CH_STEREO_RIGHT;
const LAYOUT_22POINT2: u64 = LAYOUT_9POINT1POINT6
    | AV_CH_BACK_CENTER
    | AV_CH_LOW_FREQUENCY_2
    | AV_CH_TOP_FRONT_CENTER
    | AV_CH_TOP_CENTER
    | AV_CH_TOP_BACK_CENTER
    | AV_CH_BOTTOM_FRONT_CENTER
    | AV_CH_BOTTOM_FRONT_LEFT
    | AV_CH_BOTTOM_FRONT_RIGHT;

/// One entry of `channel_layout_map`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StandardLayout {
    pub name: &'static str,
    pub nb_channels: i32,
    pub mask: u64,
}

/// The standard layouts in `channel_layout_map` order.
pub static STANDARD_LAYOUTS: &[StandardLayout] = &[
    StandardLayout {
        name: "mono",
        nb_channels: 1,
        mask: LAYOUT_MONO,
    },
    StandardLayout {
        name: "stereo",
        nb_channels: 2,
        mask: LAYOUT_STEREO,
    },
    StandardLayout {
        name: "2.1",
        nb_channels: 3,
        mask: LAYOUT_2POINT1,
    },
    StandardLayout {
        name: "3.0",
        nb_channels: 3,
        mask: LAYOUT_SURROUND,
    },
    StandardLayout {
        name: "3.0(back)",
        nb_channels: 3,
        mask: LAYOUT_2_1,
    },
    StandardLayout {
        name: "4.0",
        nb_channels: 4,
        mask: LAYOUT_4POINT0,
    },
    StandardLayout {
        name: "quad",
        nb_channels: 4,
        mask: LAYOUT_QUAD,
    },
    StandardLayout {
        name: "quad(side)",
        nb_channels: 4,
        mask: LAYOUT_2_2,
    },
    StandardLayout {
        name: "3.1",
        nb_channels: 4,
        mask: LAYOUT_3POINT1,
    },
    StandardLayout {
        name: "5.0",
        nb_channels: 5,
        mask: LAYOUT_5POINT0_BACK,
    },
    StandardLayout {
        name: "5.0(side)",
        nb_channels: 5,
        mask: LAYOUT_5POINT0,
    },
    StandardLayout {
        name: "4.1",
        nb_channels: 5,
        mask: LAYOUT_4POINT1,
    },
    StandardLayout {
        name: "5.1",
        nb_channels: 6,
        mask: LAYOUT_5POINT1_BACK,
    },
    StandardLayout {
        name: "5.1(side)",
        nb_channels: 6,
        mask: LAYOUT_5POINT1,
    },
    StandardLayout {
        name: "6.0",
        nb_channels: 6,
        mask: LAYOUT_6POINT0,
    },
    StandardLayout {
        name: "6.0(front)",
        nb_channels: 6,
        mask: LAYOUT_6POINT0_FRONT,
    },
    StandardLayout {
        name: "3.1.2",
        nb_channels: 6,
        mask: LAYOUT_3POINT1POINT2,
    },
    StandardLayout {
        name: "hexagonal",
        nb_channels: 6,
        mask: LAYOUT_HEXAGONAL,
    },
    StandardLayout {
        name: "6.1",
        nb_channels: 7,
        mask: LAYOUT_6POINT1,
    },
    StandardLayout {
        name: "6.1(back)",
        nb_channels: 7,
        mask: LAYOUT_6POINT1_BACK,
    },
    StandardLayout {
        name: "6.1(front)",
        nb_channels: 7,
        mask: LAYOUT_6POINT1_FRONT,
    },
    StandardLayout {
        name: "7.0",
        nb_channels: 7,
        mask: LAYOUT_7POINT0,
    },
    StandardLayout {
        name: "7.0(front)",
        nb_channels: 7,
        mask: LAYOUT_7POINT0_FRONT,
    },
    StandardLayout {
        name: "7.1",
        nb_channels: 8,
        mask: LAYOUT_7POINT1,
    },
    StandardLayout {
        name: "7.1(wide)",
        nb_channels: 8,
        mask: LAYOUT_7POINT1_WIDE_BACK,
    },
    StandardLayout {
        name: "7.1(wide-side)",
        nb_channels: 8,
        mask: LAYOUT_7POINT1_WIDE,
    },
    StandardLayout {
        name: "5.1.2",
        nb_channels: 8,
        mask: LAYOUT_5POINT1POINT2,
    },
    StandardLayout {
        name: "5.1.2(back)",
        nb_channels: 8,
        mask: LAYOUT_5POINT1POINT2_BACK,
    },
    StandardLayout {
        name: "octagonal",
        nb_channels: 8,
        mask: LAYOUT_OCTAGONAL,
    },
    StandardLayout {
        name: "cube",
        nb_channels: 8,
        mask: LAYOUT_CUBE,
    },
    StandardLayout {
        name: "5.1.4",
        nb_channels: 10,
        mask: LAYOUT_5POINT1POINT4,
    },
    StandardLayout {
        name: "5.1.6",
        nb_channels: 12,
        mask: LAYOUT_5POINT1POINT6,
    },
    StandardLayout {
        name: "7.1.2",
        nb_channels: 10,
        mask: LAYOUT_7POINT1POINT2,
    },
    StandardLayout {
        name: "7.1.4",
        nb_channels: 12,
        mask: LAYOUT_7POINT1POINT4,
    },
    StandardLayout {
        name: "7.1.6",
        nb_channels: 14,
        mask: LAYOUT_7POINT1POINT6,
    },
    StandardLayout {
        name: "7.2.3",
        nb_channels: 12,
        mask: LAYOUT_7POINT2POINT3,
    },
    StandardLayout {
        name: "9.1.4",
        nb_channels: 14,
        mask: LAYOUT_9POINT1POINT4,
    },
    StandardLayout {
        name: "9.1.6",
        nb_channels: 16,
        mask: LAYOUT_9POINT1POINT6,
    },
    StandardLayout {
        name: "hexadecagonal",
        nb_channels: 16,
        mask: LAYOUT_HEXADECAGONAL,
    },
    StandardLayout {
        name: "binaural",
        nb_channels: 2,
        mask: LAYOUT_BINAURAL,
    },
    StandardLayout {
        name: "downmix",
        nb_channels: 2,
        mask: LAYOUT_STEREO_DOWNMIX,
    },
    StandardLayout {
        name: "22.2",
        nb_channels: 24,
        mask: LAYOUT_22POINT2,
    },
];

/// `enum AVChannelOrder`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AVChannelOrder {
    #[default]
    Unspec,
    Native,
    Custom,
    Ambisonic,
}

impl AVChannelOrder {
    #[must_use]
    pub fn from_i32(value: i32) -> Option<Self> {
        match value {
            0 => Some(Self::Unspec),
            1 => Some(Self::Native),
            2 => Some(Self::Custom),
            3 => Some(Self::Ambisonic),
            _ => None,
        }
    }
}

/// `AVChannelCustom`: one channel of a custom layout.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AVChannelCustom {
    pub id: i32,
    pub name: [u8; 16],
}

impl Default for AVChannelCustom {
    fn default() -> Self {
        Self {
            id: AV_CHAN_UNKNOWN,
            name: [0; 16],
        }
    }
}

impl AVChannelCustom {
    /// The NUL-terminated custom name as bytes.
    #[must_use]
    pub fn name_bytes(&self) -> &[u8] {
        let end = self.name.iter().position(|byte| *byte == 0).unwrap_or(16);
        &self.name[..end]
    }

    /// Store a custom name with the C field's 16-byte truncation.
    fn set_name(&mut self, name: &[u8]) {
        let mut buffer = [0; 16];
        av_strlcpy(&mut buffer, name);
        self.name = buffer;
    }
}

/// `AVChannelLayout`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AVChannelLayout {
    pub order: AVChannelOrder,
    pub nb_channels: i32,
    pub mask: u64,
    pub map: Vec<AVChannelCustom>,
}

impl AVChannelLayout {
    /// A zero-initialized layout (`{ 0 }` in C).
    #[must_use]
    pub fn uninit() -> Self {
        Self::default()
    }

    /// `av_channel_layout_custom_init()`.
    pub fn custom_init(nb_channels: i32) -> Result<Self, i32> {
        if nb_channels <= 0 {
            return Err(AVERROR_EINVAL);
        }
        let mut map = Vec::new();
        map.try_reserve_exact(nb_channels as usize)
            .map_err(|_| AVERROR_ENOMEM)?;
        map.resize(nb_channels as usize, AVChannelCustom::default());
        Ok(Self {
            order: AVChannelOrder::Custom,
            nb_channels,
            mask: 0,
            map,
        })
    }

    /// `av_channel_layout_from_mask()`.
    pub fn from_mask(mask: u64) -> Result<Self, i32> {
        if mask == 0 {
            return Err(AVERROR_EINVAL);
        }
        Ok(Self {
            order: AVChannelOrder::Native,
            nb_channels: mask.count_ones() as i32,
            mask,
            map: Vec::new(),
        })
    }

    /// `av_channel_layout_default()`.
    #[must_use]
    pub fn default_for(nb_channels: i32) -> Self {
        if let Some(layout) = STANDARD_LAYOUTS
            .iter()
            .find(|layout| layout.nb_channels == nb_channels)
        {
            return Self {
                order: AVChannelOrder::Native,
                nb_channels,
                mask: layout.mask,
                map: Vec::new(),
            };
        }
        Self {
            order: AVChannelOrder::Unspec,
            nb_channels,
            mask: 0,
            map: Vec::new(),
        }
    }

    /// `av_channel_layout_standard()`: the next standard layout, updating
    /// `index` as the C function updates its opaque iterator.
    #[must_use]
    pub fn standard_next(index: &mut usize) -> Option<&'static StandardLayout> {
        let layout = STANDARD_LAYOUTS.get(*index)?;
        *index += 1;
        Some(layout)
    }

    /// `av_channel_layout_uninit()`: clear the layout to `{ 0 }`.
    pub fn uninit_layout(&mut self) {
        *self = Self::default();
    }

    /// `av_channel_layout_copy()`: a deep copy (custom maps are cloned).
    #[must_use]
    pub fn copy_layout(&self) -> Self {
        self.clone()
    }

    /// `av_channel_layout_check()`.
    #[must_use]
    pub fn check(&self) -> bool {
        if self.nb_channels <= 0 {
            return false;
        }
        match self.order {
            AVChannelOrder::Native => self.mask.count_ones() as i32 == self.nb_channels,
            AVChannelOrder::Custom => {
                self.map.len() == self.nb_channels as usize
                    && self.map.iter().all(|channel| channel.id != AV_CHAN_NONE)
            }
            AVChannelOrder::Ambisonic => (self.mask.count_ones() as i32) < self.nb_channels,
            AVChannelOrder::Unspec => true,
        }
    }

    /// `av_channel_layout_channel_from_index()`.
    #[must_use]
    pub fn channel_from_index(&self, index: i32) -> i32 {
        if index < 0 || index >= self.nb_channels {
            return AV_CHAN_NONE;
        }
        match self.order {
            AVChannelOrder::Custom => self
                .map
                .get(index as usize)
                .map_or(AV_CHAN_NONE, |channel| channel.id),
            AVChannelOrder::Ambisonic => {
                let ambi_channels = self.nb_channels - self.mask.count_ones() as i32;
                if index < ambi_channels {
                    return AV_CHAN_AMBISONIC_BASE + index;
                }
                let mut remaining = index - ambi_channels;
                for channel in 0..64 {
                    if self.mask & (1u64 << channel) != 0 {
                        if remaining == 0 {
                            return channel;
                        }
                        remaining -= 1;
                    }
                }
                AV_CHAN_NONE
            }
            AVChannelOrder::Native => {
                let mut remaining = index;
                for channel in 0..64 {
                    if self.mask & (1u64 << channel) != 0 {
                        if remaining == 0 {
                            return channel;
                        }
                        remaining -= 1;
                    }
                }
                AV_CHAN_NONE
            }
            AVChannelOrder::Unspec => AV_CHAN_NONE,
        }
    }

    /// `av_channel_layout_index_from_channel()`.
    pub fn index_from_channel(&self, channel: i32) -> Result<i32, i32> {
        if channel == AV_CHAN_NONE {
            return Err(AVERROR_EINVAL);
        }
        match self.order {
            AVChannelOrder::Custom => self
                .map
                .iter()
                .position(|current| current.id == channel)
                .map(|index| index as i32)
                .ok_or(AVERROR_EINVAL),
            AVChannelOrder::Ambisonic | AVChannelOrder::Native => {
                let ambi_channels = self.nb_channels - self.mask.count_ones() as i32;
                if self.order == AVChannelOrder::Ambisonic && channel >= AV_CHAN_AMBISONIC_BASE {
                    let index = channel - AV_CHAN_AMBISONIC_BASE;
                    if index >= ambi_channels {
                        return Err(AVERROR_EINVAL);
                    }
                    return Ok(index);
                }
                if !(0..64).contains(&channel) || self.mask & (1u64 << channel) == 0 {
                    return Err(AVERROR_EINVAL);
                }
                let below = self.mask & ((1u64 << channel) - 1);
                Ok(below.count_ones() as i32 + ambi_channels)
            }
            AVChannelOrder::Unspec => Err(AVERROR_EINVAL),
        }
    }

    /// `av_channel_layout_index_from_string()`.
    pub fn index_from_string(&self, name: &[u8]) -> Result<i32, i32> {
        let name = nul_terminated(name);
        match self.order {
            AVChannelOrder::Custom => {
                let at = name.iter().position(|byte| *byte == b'@');
                let mut channel = AV_CHAN_NONE;
                let mut custom_name = None;
                if let Some(at) = at {
                    let prefix = &name[..at];
                    let suffix = &name[at + 1..];
                    channel = channel_from_string(prefix);
                    if channel == AV_CHAN_NONE && !prefix.is_empty() {
                        return Err(AVERROR_EINVAL);
                    }
                    if !suffix.is_empty() {
                        custom_name = Some(suffix);
                    }
                }
                if let Some(custom_name) = custom_name {
                    for (index, current) in self.map.iter().enumerate() {
                        if current.name_bytes() == custom_name
                            && (channel == AV_CHAN_NONE || channel == current.id)
                        {
                            return Ok(index as i32);
                        }
                    }
                }
                let parsed = channel_from_string(name);
                if parsed == AV_CHAN_NONE {
                    return Err(AVERROR_EINVAL);
                }
                self.index_from_channel(parsed)
            }
            AVChannelOrder::Ambisonic | AVChannelOrder::Native => {
                let channel = channel_from_string(name);
                if channel == AV_CHAN_NONE {
                    return Err(AVERROR_EINVAL);
                }
                self.index_from_channel(channel)
            }
            AVChannelOrder::Unspec => Err(AVERROR_EINVAL),
        }
    }

    /// `av_channel_layout_channel_from_string()`.
    #[must_use]
    pub fn channel_from_string(&self, name: &[u8]) -> i32 {
        match self.index_from_string(name) {
            Ok(index) => self.channel_from_index(index),
            Err(_) => AV_CHAN_NONE,
        }
    }

    /// `av_channel_layout_subset()`.
    #[must_use]
    pub fn subset(&self, mask: u64) -> u64 {
        match self.order {
            AVChannelOrder::Native | AVChannelOrder::Ambisonic => self.mask & mask,
            AVChannelOrder::Custom => {
                let mut result = 0;
                for channel in 0..64 {
                    if mask & (1u64 << channel) != 0 && self.index_from_channel(channel).is_ok() {
                        result |= 1u64 << channel;
                    }
                }
                result
            }
            AVChannelOrder::Unspec => 0,
        }
    }

    /// `av_channel_layout_compare()`.
    #[must_use]
    pub fn compare(&self, other: &Self) -> i32 {
        if self.nb_channels != other.nb_channels {
            return 1;
        }
        if (self.order == AVChannelOrder::Unspec) != (other.order == AVChannelOrder::Unspec) {
            return 1;
        }
        if self.order == AVChannelOrder::Unspec {
            return 0;
        }
        if matches!(
            self.order,
            AVChannelOrder::Native | AVChannelOrder::Ambisonic
        ) && self.order == other.order
        {
            return i32::from(self.mask != other.mask);
        }
        for index in 0..self.nb_channels {
            if self.channel_from_index(index) != other.channel_from_index(index) {
                return 1;
            }
        }
        0
    }

    /// `av_channel_layout_ambisonic_order()`.
    pub fn ambisonic_order(&self) -> Result<i32, i32> {
        if !matches!(
            self.order,
            AVChannelOrder::Ambisonic | AVChannelOrder::Custom
        ) {
            return Err(AVERROR_EINVAL);
        }
        let mut highest_ambi = -1;
        if self.order == AVChannelOrder::Ambisonic {
            highest_ambi = self.nb_channels - self.mask.count_ones() as i32 - 1;
        } else {
            for (index, channel) in self.map.iter().enumerate() {
                let is_ambi = is_ambisonic(channel.id);
                if index > 0 && is_ambi && !is_ambisonic(self.map[index - 1].id) {
                    return Err(AVERROR_EINVAL);
                }
                if is_ambi && channel.id - AV_CHAN_AMBISONIC_BASE != index as i32 {
                    return Err(AVERROR_EINVAL);
                }
                if is_ambi {
                    highest_ambi = index as i32;
                }
            }
        }
        if highest_ambi < 0 {
            return Err(AVERROR_EINVAL);
        }
        let order = (highest_ambi as f64).sqrt().floor() as i32;
        if (order + 1) * (order + 1) != highest_ambi + 1 {
            return Err(AVERROR_EINVAL);
        }
        Ok(order)
    }

    fn has_channel_names(&self) -> bool {
        self.order == AVChannelOrder::Custom
            && self
                .map
                .iter()
                .any(|channel| !channel.name_bytes().is_empty())
    }

    fn masked_description(&self, start: usize) -> Result<u64, i32> {
        let mut mask = 0;
        for channel in self.map.iter().skip(start) {
            if (0..63).contains(&channel.id) && mask < (1u64 << channel.id) {
                mask |= 1u64 << channel.id;
            } else {
                return Err(AVERROR_EINVAL);
            }
        }
        Ok(mask)
    }

    fn canonical_order(&self) -> AVChannelOrder {
        if self.order != AVChannelOrder::Custom {
            return self.order;
        }
        if self.has_channel_names() {
            return AVChannelOrder::Custom;
        }
        if self.map.iter().all(|channel| channel.id == AV_CHAN_UNKNOWN) {
            return AVChannelOrder::Unspec;
        }
        if self.masked_description(0).is_ok_and(|mask| mask > 0) {
            return AVChannelOrder::Native;
        }
        if let Ok(order) = self.ambisonic_order() {
            let first_extra = ((order + 1) * (order + 1)) as usize;
            if self.masked_description(first_extra).is_ok() {
                return AVChannelOrder::Ambisonic;
            }
        }
        AVChannelOrder::Custom
    }

    /// `av_channel_layout_retype()`.
    ///
    /// Returns 0 for a lossless conversion, 1 for a lossy one, or a negative
    /// AVERROR value, as the original.
    pub fn retype(&mut self, order: AVChannelOrder, flags: i32) -> Result<i32, i32> {
        if !self.check() {
            return Err(AVERROR_EINVAL);
        }
        let order = if flags & AV_CHANNEL_LAYOUT_RETYPE_FLAG_CANONICAL != 0 {
            self.canonical_order()
        } else {
            order
        };
        if self.order == order {
            return Ok(0);
        }
        let allow_lossy = flags & AV_CHANNEL_LAYOUT_RETYPE_FLAG_LOSSLESS == 0;
        match order {
            AVChannelOrder::Unspec => {
                let lossy = if self.order == AVChannelOrder::Custom {
                    self.map.iter().any(|channel| {
                        channel.id != AV_CHAN_UNKNOWN || !channel.name_bytes().is_empty()
                    })
                } else {
                    true
                };
                if lossy && !allow_lossy {
                    return Err(AVERROR_ENOSYS);
                }
                let nb_channels = self.nb_channels;
                *self = Self {
                    order: AVChannelOrder::Unspec,
                    nb_channels,
                    ..Self::default()
                };
                Ok(i32::from(lossy))
            }
            AVChannelOrder::Native => {
                if self.order != AVChannelOrder::Custom {
                    return Err(AVERROR_ENOSYS);
                }
                let mask = self.masked_description(0).map_err(|_| AVERROR_ENOSYS)?;
                if mask == 0 {
                    return Err(AVERROR_ENOSYS);
                }
                let lossy = self.has_channel_names();
                if lossy && !allow_lossy {
                    return Err(AVERROR_ENOSYS);
                }
                *self = Self::from_mask(mask)?;
                Ok(i32::from(lossy))
            }
            AVChannelOrder::Custom => {
                let mut custom = Self::custom_init(self.nb_channels)?;
                if self.order != AVChannelOrder::Unspec {
                    for index in 0..self.nb_channels {
                        let channel = self.channel_from_index(index);
                        custom.map[index as usize].id = channel;
                    }
                }
                *self = custom;
                Ok(0)
            }
            AVChannelOrder::Ambisonic => {
                if self.order != AVChannelOrder::Custom {
                    return Err(AVERROR_ENOSYS);
                }
                let order = self.ambisonic_order().map_err(|_| AVERROR_ENOSYS)?;
                let first_extra = ((order + 1) * (order + 1)) as usize;
                let mask = self
                    .masked_description(first_extra)
                    .map_err(|_| AVERROR_ENOSYS)?;
                let lossy = self.has_channel_names();
                if lossy && !allow_lossy {
                    return Err(AVERROR_ENOSYS);
                }
                self.order = AVChannelOrder::Ambisonic;
                self.mask = mask;
                self.map.clear();
                Ok(i32::from(lossy))
            }
        }
    }

    /// `av_channel_layout_from_string()`.
    pub fn from_string(value: &[u8]) -> Result<Self, i32> {
        let value = nul_terminated(value);

        for layout in STANDARD_LAYOUTS {
            if value == layout.name.as_bytes() {
                return Ok(Self {
                    order: AVChannelOrder::Native,
                    nb_channels: layout.nb_channels,
                    mask: layout.mask,
                    map: Vec::new(),
                });
            }
        }

        if let Some(rest) = value.strip_prefix(b"ambisonic ") {
            let (order, tail) = parse_i64_prefix(rest, 0);
            let Some(order_plus_one) = order.checked_add(1) else {
                return Err(AVERROR_EINVAL);
            };
            if order < 0
                || order_plus_one > i32::MAX as i64 / order_plus_one
                || (!tail.is_empty() && tail[0] != b'+')
            {
                return Err(AVERROR_EINVAL);
            }
            let order = order as i32;
            let mut layout = Self {
                order: AVChannelOrder::Ambisonic,
                nb_channels: (order + 1) * (order + 1),
                mask: 0,
                map: Vec::new(),
            };
            if !tail.is_empty() {
                let extra = Self::from_string(&tail[1..])?;
                if extra.nb_channels >= i32::MAX - layout.nb_channels {
                    return Err(AVERROR_EINVAL);
                }
                if extra.order == AVChannelOrder::Native {
                    layout.mask = extra.mask;
                } else {
                    let total = layout.nb_channels + extra.nb_channels;
                    let mut map = Vec::new();
                    map.try_reserve_exact(total as usize)
                        .map_err(|_| AVERROR_ENOMEM)?;
                    for index in 0..layout.nb_channels {
                        map.push(AVChannelCustom {
                            id: AV_CHAN_AMBISONIC_BASE + index,
                            name: [0; 16],
                        });
                    }
                    for index in 0..extra.nb_channels {
                        let channel = extra.channel_from_index(index);
                        if is_ambisonic(channel) {
                            return Err(AVERROR_EINVAL);
                        }
                        let mut custom = AVChannelCustom {
                            id: channel,
                            name: [0; 16],
                        };
                        if extra.order == AVChannelOrder::Custom {
                            custom.name = extra.map[index as usize].name;
                        }
                        map.push(custom);
                    }
                    layout.order = AVChannelOrder::Custom;
                    layout.map = map;
                }
                layout.nb_channels += extra.nb_channels;
            }
            return Ok(layout);
        }

        // The sscanf form: "%d channels (%[^)]".
        if let Some((nb_channels, list, end)) = parse_channels_form(value)
            && let Ok(mut layout) = parse_channel_list(list)
        {
            if nb_channels != layout.nb_channels || end.is_none() || !end.unwrap().is_empty() {
                return Err(AVERROR_EINVAL);
            }
            let _ = layout.retype(
                AVChannelOrder::Unspec,
                AV_CHANNEL_LAYOUT_RETYPE_FLAG_CANONICAL,
            );
            return Ok(layout);
        }

        if let Ok(mut layout) = parse_channel_list(value) {
            let _ = layout.retype(
                AVChannelOrder::Unspec,
                AV_CHANNEL_LAYOUT_RETYPE_FLAG_CANONICAL,
            );
            return Ok(layout);
        }

        if let Some((mask, tail)) = parse_u64_prefix(value, 0)
            && tail.is_empty()
            && !value.contains(&b'-')
            && mask != 0
        {
            return Self::from_mask(mask);
        }

        let (channels, tail) = parse_i64_prefix(value, 10);
        if tail == b"c" && channels > 0 {
            let layout = Self::default_for(channels as i32);
            if layout.order == AVChannelOrder::Native {
                return Ok(layout);
            }
        }
        if (tail == b"C" || tail == b" channels") && channels > 0 {
            return Ok(Self {
                order: AVChannelOrder::Unspec,
                nb_channels: channels as i32,
                mask: 0,
                map: Vec::new(),
            });
        }

        Err(AVERROR_EINVAL)
    }

    /// `av_channel_layout_describe_bprint()`.
    pub fn describe_bprint(&self, bp: &mut AVBPrint) -> Result<(), i32> {
        match self.order {
            AVChannelOrder::Native => {
                for layout in STANDARD_LAYOUTS {
                    if self.mask == layout.mask {
                        av_bprint_append_data(bp, layout.name.as_bytes());
                        return Ok(());
                    }
                }
                self.describe_channels(bp);
                Ok(())
            }
            AVChannelOrder::Custom => {
                if try_describe_ambisonic(bp, self)? {
                    return Ok(());
                }
                let masked = self.masked_description(0);
                if !self.has_channel_names() && masked.is_ok_and(|mask| mask > 0) {
                    let mask = masked?;
                    let native = Self {
                        order: AVChannelOrder::Native,
                        nb_channels: mask.count_ones() as i32,
                        mask,
                        map: Vec::new(),
                    };
                    return native.describe_bprint(bp);
                }
                self.describe_channels(bp);
                Ok(())
            }
            AVChannelOrder::Unspec => {
                av_bprintf(bp, format_args!("{} channels", self.nb_channels));
                Ok(())
            }
            AVChannelOrder::Ambisonic => {
                try_describe_ambisonic(bp, self)?;
                Ok(())
            }
        }
    }

    fn describe_channels(&self, bp: &mut AVBPrint) {
        if self.nb_channels > 0 {
            av_bprintf(bp, format_args!("{} channels (", self.nb_channels));
        }
        for index in 0..self.nb_channels {
            if index > 0 {
                av_bprint_append_data(bp, b"+");
            }
            let channel = self.channel_from_index(index);
            channel_name_bprint(bp, channel);
            if self.order == AVChannelOrder::Custom {
                let name = self.map[index as usize].name_bytes();
                if !name.is_empty() {
                    av_bprint_append_data(bp, b"@");
                    av_bprint_append_data(bp, name);
                }
            }
        }
        if self.nb_channels > 0 {
            av_bprint_append_data(bp, b")");
        } else {
            av_bprintf(bp, format_args!("{} channels", self.nb_channels));
        }
    }

    /// `av_channel_layout_describe()`: the complete description.
    pub fn describe(&self) -> Result<Vec<u8>, i32> {
        let mut bp = av_bprint_init(0, crate::bprint::AV_BPRINT_SIZE_UNLIMITED);
        self.describe_bprint(&mut bp)?;
        Ok(bp.contents().to_vec())
    }
}

fn is_ambisonic(channel: i32) -> bool {
    (AV_CHAN_AMBISONIC_BASE..=AV_CHAN_AMBISONIC_END).contains(&channel)
}

fn try_describe_ambisonic(bp: &mut AVBPrint, layout: &AVChannelLayout) -> Result<bool, i32> {
    let order = match layout.ambisonic_order() {
        Ok(order) => order,
        Err(_) => return Ok(false),
    };
    av_bprintf(bp, format_args!("ambisonic {}", order));
    let ambi_channels = ((order + 1) * (order + 1)) as usize;
    if ambi_channels < layout.nb_channels as usize {
        let extra = if layout.order == AVChannelOrder::Ambisonic {
            AVChannelLayout {
                order: AVChannelOrder::Native,
                nb_channels: layout.mask.count_ones() as i32,
                mask: layout.mask,
                map: Vec::new(),
            }
        } else if !layout.has_channel_names()
            && layout
                .masked_description(ambi_channels)
                .is_ok_and(|mask| mask > 0)
        {
            let mask = layout.masked_description(ambi_channels)?;
            AVChannelLayout {
                order: AVChannelOrder::Native,
                nb_channels: mask.count_ones() as i32,
                mask,
                map: Vec::new(),
            }
        } else {
            AVChannelLayout {
                order: AVChannelOrder::Custom,
                nb_channels: layout.nb_channels - ambi_channels as i32,
                mask: 0,
                map: layout.map[ambi_channels..].to_vec(),
            }
        };
        av_bprint_append_data(bp, b"+");
        extra.describe_bprint(bp)?;
    }
    Ok(true)
}

/// `av_channel_name_bprint()`.
pub fn channel_name_bprint(bp: &mut AVBPrint, channel: i32) {
    if is_ambisonic(channel) {
        av_bprintf(bp, format_args!("AMBI{}", channel - AV_CHAN_AMBISONIC_BASE));
    } else if let Some((_, name, _)) = CHANNEL_NAMES.iter().find(|(id, _, _)| *id == channel) {
        av_bprint_append_data(bp, name.as_bytes());
    } else if channel == AV_CHAN_NONE {
        av_bprint_append_data(bp, b"NONE");
    } else if channel == AV_CHAN_UNKNOWN {
        av_bprint_append_data(bp, b"UNK");
    } else if channel == AV_CHAN_UNUSED {
        av_bprint_append_data(bp, b"UNSD");
    } else {
        av_bprintf(bp, format_args!("USR{}", channel));
    }
}

/// `av_channel_name()`: the abbreviated channel name.
#[must_use]
pub fn channel_name(channel: i32) -> Vec<u8> {
    let mut bp = av_bprint_init(0, crate::bprint::AV_BPRINT_SIZE_UNLIMITED);
    channel_name_bprint(&mut bp, channel);
    bp.contents().to_vec()
}

/// `av_channel_description_bprint()`.
pub fn channel_description_bprint(bp: &mut AVBPrint, channel: i32) {
    if is_ambisonic(channel) {
        av_bprintf(
            bp,
            format_args!("ambisonic ACN {}", channel - AV_CHAN_AMBISONIC_BASE),
        );
    } else if let Some((_, _, description)) = CHANNEL_NAMES.iter().find(|(id, _, _)| *id == channel)
    {
        av_bprint_append_data(bp, description.as_bytes());
    } else if channel == AV_CHAN_NONE {
        av_bprint_append_data(bp, b"none");
    } else if channel == AV_CHAN_UNKNOWN {
        av_bprint_append_data(bp, b"unknown");
    } else if channel == AV_CHAN_UNUSED {
        av_bprint_append_data(bp, b"unused");
    } else {
        av_bprintf(bp, format_args!("user {}", channel));
    }
}

/// `av_channel_description()`.
#[must_use]
pub fn channel_description(channel: i32) -> Vec<u8> {
    let mut bp = av_bprint_init(0, crate::bprint::AV_BPRINT_SIZE_UNLIMITED);
    channel_description_bprint(&mut bp, channel);
    bp.contents().to_vec()
}

/// `av_channel_from_string()`.
#[must_use]
pub fn channel_from_string(value: &[u8]) -> i32 {
    let value = nul_terminated(value);
    if let Some(rest) = value.strip_prefix(b"AMBI") {
        // The original ignores anything after the number here.
        let (index, _) = parse_i64_prefix(rest, 0);
        if index >= 0 && index <= i64::from(AV_CHAN_AMBISONIC_END - AV_CHAN_AMBISONIC_BASE) {
            return AV_CHAN_AMBISONIC_BASE + index as i32;
        }
        return AV_CHAN_NONE;
    }
    if let Some((id, _, _)) = CHANNEL_NAMES
        .iter()
        .find(|(_, name, _)| name.as_bytes() == value)
    {
        return *id;
    }
    if value == b"UNK" {
        return AV_CHAN_UNKNOWN;
    }
    if value == b"UNSD" {
        return AV_CHAN_UNUSED;
    }
    if let Some(rest) = value.strip_prefix(b"USR") {
        let (id, tail) = parse_i64_prefix(rest, 0);
        if id >= 0 && tail.is_empty() {
            return id as i32;
        }
    }
    AV_CHAN_NONE
}

/// One channel's short name and long description.
static CHANNEL_NAMES: &[(i32, &str, &str)] = &[
    (AV_CHAN_FRONT_LEFT, "FL", "front left"),
    (AV_CHAN_FRONT_RIGHT, "FR", "front right"),
    (AV_CHAN_FRONT_CENTER, "FC", "front center"),
    (AV_CHAN_LOW_FREQUENCY, "LFE", "low frequency"),
    (AV_CHAN_BACK_LEFT, "BL", "back left"),
    (AV_CHAN_BACK_RIGHT, "BR", "back right"),
    (AV_CHAN_FRONT_LEFT_OF_CENTER, "FLC", "front left-of-center"),
    (
        AV_CHAN_FRONT_RIGHT_OF_CENTER,
        "FRC",
        "front right-of-center",
    ),
    (AV_CHAN_BACK_CENTER, "BC", "back center"),
    (AV_CHAN_SIDE_LEFT, "SL", "side left"),
    (AV_CHAN_SIDE_RIGHT, "SR", "side right"),
    (AV_CHAN_TOP_CENTER, "TC", "top center"),
    (AV_CHAN_TOP_FRONT_LEFT, "TFL", "top front left"),
    (AV_CHAN_TOP_FRONT_CENTER, "TFC", "top front center"),
    (AV_CHAN_TOP_FRONT_RIGHT, "TFR", "top front right"),
    (AV_CHAN_TOP_BACK_LEFT, "TBL", "top back left"),
    (AV_CHAN_TOP_BACK_CENTER, "TBC", "top back center"),
    (AV_CHAN_TOP_BACK_RIGHT, "TBR", "top back right"),
    (AV_CHAN_STEREO_LEFT, "DL", "downmix left"),
    (AV_CHAN_STEREO_RIGHT, "DR", "downmix right"),
    (AV_CHAN_WIDE_LEFT, "WL", "wide left"),
    (AV_CHAN_WIDE_RIGHT, "WR", "wide right"),
    (AV_CHAN_SURROUND_DIRECT_LEFT, "SDL", "surround direct left"),
    (
        AV_CHAN_SURROUND_DIRECT_RIGHT,
        "SDR",
        "surround direct right",
    ),
    (AV_CHAN_LOW_FREQUENCY_2, "LFE2", "low frequency 2"),
    (AV_CHAN_TOP_SIDE_LEFT, "TSL", "top side left"),
    (AV_CHAN_TOP_SIDE_RIGHT, "TSR", "top side right"),
    (AV_CHAN_BOTTOM_FRONT_CENTER, "BFC", "bottom front center"),
    (AV_CHAN_BOTTOM_FRONT_LEFT, "BFL", "bottom front left"),
    (AV_CHAN_BOTTOM_FRONT_RIGHT, "BFR", "bottom front right"),
    (AV_CHAN_SIDE_SURROUND_LEFT, "SSL", "side surround left"),
    (AV_CHAN_SIDE_SURROUND_RIGHT, "SSR", "side surround right"),
    (AV_CHAN_TOP_SURROUND_LEFT, "TTL", "top surround left"),
    (AV_CHAN_TOP_SURROUND_RIGHT, "TTR", "top surround right"),
    (AV_CHAN_BINAURAL_LEFT, "BIL", "binaural left"),
    (AV_CHAN_BINAURAL_RIGHT, "BIR", "binaural right"),
];

fn parse_channel_list(value: &[u8]) -> Result<AVChannelLayout, i32> {
    let mut channels = Vec::new();
    let mut rest = value;
    while !rest.is_empty() {
        let mut cursor = rest;
        let (key, val) = crate::opt::get_key_value(
            &mut cursor,
            b"@",
            b"+",
            crate::opt::AV_OPT_FLAG_IMPLICIT_KEY,
        )?;
        rest = cursor;
        if !rest.is_empty() {
            rest = &rest[1..];
        }
        let (channel_name, custom_name) = match key {
            Some(key) => (key, Some(val)),
            None => (val, None),
        };
        let channel = channel_from_string(&channel_name);
        if channel == AV_CHAN_NONE {
            return Err(AVERROR_EINVAL);
        }
        let mut custom = AVChannelCustom {
            id: channel,
            name: [0; 16],
        };
        if let Some(name) = custom_name {
            custom.set_name(&name);
        }
        channels.push(custom);
    }
    if channels.is_empty() {
        return Err(AVERROR_EINVAL);
    }
    let mut layout = AVChannelLayout {
        order: AVChannelOrder::Custom,
        nb_channels: channels.len() as i32,
        mask: 0,
        map: channels,
    };
    layout.retype(
        AVChannelOrder::Unspec,
        AV_CHANNEL_LAYOUT_RETYPE_FLAG_CANONICAL,
    )?;
    Ok(layout)
}

type ChannelsForm<'a> = Option<(i32, &'a [u8], Option<&'a [u8]>)>;

fn parse_channels_form(value: &[u8]) -> ChannelsForm<'_> {
    let (channels, tail) = parse_i64_prefix(value, 10);
    if channels <= i32::MIN as i64 || channels > i32::MAX as i64 {
        return None;
    }
    let rest = &value[value.len() - tail.len()..];
    let rest = rest.strip_prefix(b" channels (")?;
    let end = rest.iter().position(|byte| *byte == b')');
    let list = match end {
        Some(end) => &rest[..end],
        None => rest,
    };
    if list.is_empty() {
        return None;
    }
    let trailing = end.map(|end| &rest[end + 1..]);
    Some((channels as i32, list, trailing))
}

fn parse_i64_prefix(value: &[u8], base: u32) -> (i64, &[u8]) {
    let mut index = 0;
    while value
        .get(index)
        .is_some_and(|byte| matches!(byte, b' ' | b'\t' | b'\n' | b'\x0b' | b'\x0c' | b'\r'))
    {
        index += 1;
    }
    let negative = value.get(index) == Some(&b'-');
    if matches!(value.get(index), Some(b'+' | b'-')) {
        index += 1;
    }

    let (base, mut cursor) = if base == 0 {
        if value.get(index) == Some(&b'0') {
            if matches!(value.get(index + 1), Some(b'x' | b'X'))
                && value.get(index + 2).is_some_and(u8::is_ascii_hexdigit)
            {
                (16, index + 2)
            } else {
                (8, index)
            }
        } else {
            (10, index)
        }
    } else {
        (base, index)
    };
    let digits = cursor;
    let mut magnitude = 0u64;
    while let Some(byte) = value.get(cursor) {
        let digit = match byte {
            b'0'..=b'9' => u32::from(byte - b'0'),
            b'a'..=b'f' => u32::from(byte - b'a') + 10,
            b'A'..=b'F' => u32::from(byte - b'A') + 10,
            _ => break,
        };
        if digit >= base {
            break;
        }
        magnitude = magnitude
            .saturating_mul(u64::from(base))
            .saturating_add(u64::from(digit));
        cursor += 1;
    }
    if cursor == digits {
        return (0, value);
    }
    let number = if negative {
        if magnitude >= 1 << 63 {
            i64::MIN
        } else {
            -(magnitude as i64)
        }
    } else if magnitude > i64::MAX as u64 {
        i64::MAX
    } else {
        magnitude as i64
    };
    (number, &value[cursor..])
}

fn parse_u64_prefix(value: &[u8], base: u32) -> Option<(u64, &[u8])> {
    let mut index = 0;
    while value
        .get(index)
        .is_some_and(|byte| matches!(byte, b' ' | b'\t' | b'\n' | b'\x0b' | b'\x0c' | b'\r'))
    {
        index += 1;
    }
    let negative = value.get(index) == Some(&b'-');
    if matches!(value.get(index), Some(b'+' | b'-')) {
        index += 1;
    }
    let (base, mut cursor) = if base == 0 {
        if value.get(index) == Some(&b'0') {
            if matches!(value.get(index + 1), Some(b'x' | b'X'))
                && value
                    .get(index + 2)
                    .is_some_and(|byte| byte.is_ascii_hexdigit())
            {
                (16, index + 2)
            } else {
                (8, index)
            }
        } else {
            (10, index)
        }
    } else {
        (base, index)
    };
    let digits = cursor;
    let mut magnitude: u64 = 0;
    while let Some(byte) = value.get(cursor) {
        let digit = match byte {
            b'0'..=b'9' => u32::from(byte - b'0'),
            b'a'..=b'f' => u32::from(byte - b'a') + 10,
            b'A'..=b'F' => u32::from(byte - b'A') + 10,
            _ => break,
        };
        if digit >= base {
            break;
        }
        magnitude = magnitude.checked_mul(u64::from(base))?;
        magnitude = magnitude.checked_add(u64::from(digit))?;
        cursor += 1;
    }
    if cursor == digits {
        return Some((0, value));
    }
    let magnitude = if negative {
        magnitude.wrapping_neg()
    } else {
        magnitude
    };
    Some((magnitude, &value[cursor..]))
}

fn nul_terminated(value: &[u8]) -> &[u8] {
    match value.iter().position(|byte| *byte == 0) {
        Some(end) => &value[..end],
        None => value,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_descriptions_match_the_tables() {
        assert_eq!(channel_name(AV_CHAN_FRONT_LEFT), b"FL");
        assert_eq!(channel_name(AV_CHAN_AMBISONIC_BASE + 3), b"AMBI3");
        assert_eq!(channel_name(AV_CHAN_UNKNOWN), b"UNK");
        assert_eq!(channel_name(AV_CHAN_UNUSED), b"UNSD");
        assert_eq!(channel_name(77), b"USR77");
        assert_eq!(
            channel_description(AV_CHAN_LOW_FREQUENCY_2),
            b"low frequency 2"
        );
        assert_eq!(channel_from_string(b"FL"), AV_CHAN_FRONT_LEFT);
        assert_eq!(channel_from_string(b"AMBI2"), AV_CHAN_AMBISONIC_BASE + 2);
        assert_eq!(channel_from_string(b"USR12"), 12);
        assert_eq!(channel_from_string(b"BOGUS"), AV_CHAN_NONE);
    }

    #[test]
    fn standard_layouts_round_trip() {
        for standard in STANDARD_LAYOUTS {
            let layout = AVChannelLayout::from_string(standard.name.as_bytes()).unwrap();
            assert_eq!(layout.order, AVChannelOrder::Native);
            assert_eq!(layout.nb_channels, standard.nb_channels);
            assert_eq!(layout.mask, standard.mask);
            assert_eq!(layout.describe().unwrap(), standard.name.as_bytes());
            assert!(layout.check());
        }
    }

    #[test]
    fn custom_lists_canonicalize_and_describe() {
        let layout = AVChannelLayout::from_string(b"FL+FR").unwrap();
        assert_eq!(layout.order, AVChannelOrder::Native);
        assert_eq!(layout.mask, LAYOUT_STEREO);
        assert_eq!(layout.describe().unwrap(), b"stereo");

        let layout = AVChannelLayout::from_string(b"FL@Left+FR@Right").unwrap();
        assert_eq!(layout.order, AVChannelOrder::Custom);
        assert_eq!(layout.describe().unwrap(), b"2 channels (FL@Left+FR@Right)");
        assert_eq!(layout.index_from_string(b"FL@Left"), Ok(0));

        let layout = AVChannelLayout::from_string(b"2 channels (FL+FR)").unwrap();
        assert_eq!(layout.describe().unwrap(), b"stereo");
    }

    #[test]
    fn masks_counts_and_ambisonic_forms_parse() {
        assert_eq!(
            AVChannelLayout::from_string(b"0x3").unwrap().mask,
            LAYOUT_STEREO
        );
        assert_eq!(AVChannelLayout::from_string(b"4C").unwrap().nb_channels, 4);
        assert_eq!(
            AVChannelLayout::from_string(b"4C").unwrap().order,
            AVChannelOrder::Unspec
        );
        assert_eq!(
            AVChannelLayout::from_string(b"4c").unwrap().mask,
            LAYOUT_4POINT0
        );
        let layout = AVChannelLayout::from_string(b"ambisonic 1").unwrap();
        assert_eq!(layout.order, AVChannelOrder::Ambisonic);
        assert_eq!(layout.nb_channels, 4);
        assert_eq!(layout.describe().unwrap(), b"ambisonic 1");
        assert!(AVChannelLayout::from_string(b"bogus").is_err());
        assert!(AVChannelLayout::from_string(b"ambisonic 9223372036854775807").is_err());
    }

    #[test]
    fn compare_and_indices_match_the_layout() {
        let stereo = AVChannelLayout::from_mask(LAYOUT_STEREO).unwrap();
        let side = AVChannelLayout::from_string(b"quad(side)").unwrap();
        assert_eq!(stereo.compare(&stereo.clone()), 0);
        assert_eq!(stereo.compare(&side), 1);
        assert_eq!(stereo.channel_from_index(0), AV_CHAN_FRONT_LEFT);
        assert_eq!(stereo.index_from_channel(AV_CHAN_FRONT_RIGHT), Ok(1));
        assert_eq!(stereo.channel_from_index(2), AV_CHAN_NONE);
        assert_eq!(stereo.subset(LAYOUT_STEREO | (1 << 8)), LAYOUT_STEREO);
    }
}
