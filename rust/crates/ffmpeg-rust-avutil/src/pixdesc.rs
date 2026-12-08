//! Pixel format descriptors.
//!
//! Rust counterpart of `libavutil/pixdesc.c` and `libavutil/pixdesc.h`.
//! The catalog contains every descriptor of the original `AV_PIX_FMT_NB`
//! array, in enum order; the lookup, iterator, derived-bit, image-line,
//! color metadata, loss/score and string helpers follow the original.

use crate::avstring::{av_match_name, cstr};
use crate::error::{AVERROR_EINVAL, AVERROR_ENOSYS};
use crate::pixfmt::*;

/// `AV_PIX_FMT_FLAG_BE`: the format is big-endian.
pub const AV_PIX_FMT_FLAG_BE: i32 = 1 << 0;
/// `AV_PIX_FMT_FLAG_PAL`: the format has a palette in data[1].
pub const AV_PIX_FMT_FLAG_PAL: i32 = 1 << 1;
/// `AV_PIX_FMT_FLAG_BITSTREAM`: the components are packed in a bitstream.
pub const AV_PIX_FMT_FLAG_BITSTREAM: i32 = 1 << 2;
/// `AV_PIX_FMT_FLAG_HWACCEL`: the format is an opaque hardware format.
pub const AV_PIX_FMT_FLAG_HWACCEL: i32 = 1 << 3;
/// `AV_PIX_FMT_FLAG_PLANAR`: the components are stored in separate planes.
pub const AV_PIX_FMT_FLAG_PLANAR: i32 = 1 << 4;
/// `AV_PIX_FMT_FLAG_RGB`: the format is RGB.
pub const AV_PIX_FMT_FLAG_RGB: i32 = 1 << 5;
/// `AV_PIX_FMT_FLAG_ALPHA`: the format has an alpha component.
pub const AV_PIX_FMT_FLAG_ALPHA: i32 = 1 << 7;
/// `AV_PIX_FMT_FLAG_BAYER`: the format is a Bayer pattern.
pub const AV_PIX_FMT_FLAG_BAYER: i32 = 1 << 8;
/// `AV_PIX_FMT_FLAG_FLOAT`: the components are floating point.
pub const AV_PIX_FMT_FLAG_FLOAT: i32 = 1 << 9;
/// `AV_PIX_FMT_FLAG_XYZ`: the format is XYZ.
pub const AV_PIX_FMT_FLAG_XYZ: i32 = 1 << 10;

/// `FF_LOSS_RESOLUTION`: loss due to resolution change.
pub const FF_LOSS_RESOLUTION: i32 = 0x0001;
/// `FF_LOSS_DEPTH`: loss due to color depth change.
pub const FF_LOSS_DEPTH: i32 = 0x0002;
/// `FF_LOSS_COLORSPACE`: loss due to color space conversion.
pub const FF_LOSS_COLORSPACE: i32 = 0x0004;
/// `FF_LOSS_ALPHA`: loss of alpha bits.
pub const FF_LOSS_ALPHA: i32 = 0x0008;
/// `FF_LOSS_COLORQUANT`: loss due to color quantization.
pub const FF_LOSS_COLORQUANT: i32 = 0x0010;
/// `FF_LOSS_CHROMA`: loss of chroma, for example RGB to gray.
pub const FF_LOSS_CHROMA: i32 = 0x0020;
/// `FF_LOSS_EXCESS_RESOLUTION`: loss due to unneeded extra resolution.
pub const FF_LOSS_EXCESS_RESOLUTION: i32 = 0x0040;
/// `FF_LOSS_EXCESS_DEPTH`: loss due to unneeded extra color depth.
pub const FF_LOSS_EXCESS_DEPTH: i32 = 0x0080;

const FF_COLOR_NA: i32 = -1;
const FF_COLOR_RGB: i32 = 0;
const FF_COLOR_GRAY: i32 = 1;
const FF_COLOR_YUV: i32 = 2;
const FF_COLOR_YUV_JPEG: i32 = 3;
const FF_COLOR_XYZ: i32 = 4;

/// One component's position inside a pixel (`AVComponentDescriptor`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AVComponentDescriptor {
    /// Which of the four planes contains the component.
    pub plane: i32,
    /// Elements between two horizontally consecutive pixels.
    pub step: i32,
    /// Elements before the component of the first pixel.
    pub offset: i32,
    /// Least significant bits that must be shifted away.
    pub shift: i32,
    /// Number of bits in the component.
    pub depth: i32,
}

const EMPTY_COMPONENT: AVComponentDescriptor = AVComponentDescriptor {
    plane: 0,
    step: 0,
    offset: 0,
    shift: 0,
    depth: 0,
};

const fn component(
    plane: i32,
    step: i32,
    offset: i32,
    shift: i32,
    depth: i32,
) -> AVComponentDescriptor {
    AVComponentDescriptor {
        plane,
        step,
        offset,
        shift,
        depth,
    }
}

/// Descriptor of one pixel format (`AVPixFmtDescriptor`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AVPixFmtDescriptor {
    /// The short name of the format.
    pub name: &'static str,
    /// Number of components each pixel has, 1 to 4.
    pub nb_components: u8,
    /// Amount to shift the luma width right to find the chroma width.
    pub log2_chroma_w: u8,
    /// Amount to shift the luma height right to find the chroma height.
    pub log2_chroma_h: u8,
    /// Component positions; unused entries are all zero.
    pub comp: [AVComponentDescriptor; 4],
    /// Combination of `AV_PIX_FMT_FLAG_*` flags.
    pub flags: i32,
    /// Comma-separated alternative names, if any.
    pub alias: Option<&'static str>,
}

/// The `av_pix_fmt_descriptors` table, in enum order.
static AV_PIX_FMT_DESCRIPTORS: [AVPixFmtDescriptor; AV_PIX_FMT_NB as usize] = [
    // AV_PIX_FMT_YUV420P (0)
    AVPixFmtDescriptor {
        name: "yuv420p",
        nb_components: 3,
        log2_chroma_w: 1,
        log2_chroma_h: 1,
        comp: [
            component(0, 1, 0, 0, 8),
            component(1, 1, 0, 0, 8),
            component(2, 1, 0, 0, 8),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_YUYV422 (1)
    AVPixFmtDescriptor {
        name: "yuyv422",
        nb_components: 3,
        log2_chroma_w: 1,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 8),
            component(0, 4, 1, 0, 8),
            component(0, 4, 3, 0, 8),
            EMPTY_COMPONENT,
        ],
        flags: 0,
        alias: None,
    },
    // AV_PIX_FMT_RGB24 (2)
    AVPixFmtDescriptor {
        name: "rgb24",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 3, 0, 0, 8),
            component(0, 3, 1, 0, 8),
            component(0, 3, 2, 0, 8),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_RGB,
        alias: None,
    },
    // AV_PIX_FMT_BGR24 (3)
    AVPixFmtDescriptor {
        name: "bgr24",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 3, 2, 0, 8),
            component(0, 3, 1, 0, 8),
            component(0, 3, 0, 0, 8),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_RGB,
        alias: None,
    },
    // AV_PIX_FMT_YUV422P (4)
    AVPixFmtDescriptor {
        name: "yuv422p",
        nb_components: 3,
        log2_chroma_w: 1,
        log2_chroma_h: 0,
        comp: [
            component(0, 1, 0, 0, 8),
            component(1, 1, 0, 0, 8),
            component(2, 1, 0, 0, 8),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_YUV444P (5)
    AVPixFmtDescriptor {
        name: "yuv444p",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 1, 0, 0, 8),
            component(1, 1, 0, 0, 8),
            component(2, 1, 0, 0, 8),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_YUV410P (6)
    AVPixFmtDescriptor {
        name: "yuv410p",
        nb_components: 3,
        log2_chroma_w: 2,
        log2_chroma_h: 2,
        comp: [
            component(0, 1, 0, 0, 8),
            component(1, 1, 0, 0, 8),
            component(2, 1, 0, 0, 8),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_YUV411P (7)
    AVPixFmtDescriptor {
        name: "yuv411p",
        nb_components: 3,
        log2_chroma_w: 2,
        log2_chroma_h: 0,
        comp: [
            component(0, 1, 0, 0, 8),
            component(1, 1, 0, 0, 8),
            component(2, 1, 0, 0, 8),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_GRAY8 (8)
    AVPixFmtDescriptor {
        name: "gray",
        nb_components: 1,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 1, 0, 0, 8),
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
        ],
        flags: 0,
        alias: Some("gray8,y8"),
    },
    // AV_PIX_FMT_MONOWHITE (9)
    AVPixFmtDescriptor {
        name: "monow",
        nb_components: 1,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 1, 0, 0, 1),
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BITSTREAM,
        alias: None,
    },
    // AV_PIX_FMT_MONOBLACK (10)
    AVPixFmtDescriptor {
        name: "monob",
        nb_components: 1,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 1, 0, 7, 1),
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BITSTREAM,
        alias: None,
    },
    // AV_PIX_FMT_PAL8 (11)
    AVPixFmtDescriptor {
        name: "pal8",
        nb_components: 1,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 1, 0, 0, 8),
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PAL | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_YUVJ420P (12)
    AVPixFmtDescriptor {
        name: "yuvj420p",
        nb_components: 3,
        log2_chroma_w: 1,
        log2_chroma_h: 1,
        comp: [
            component(0, 1, 0, 0, 8),
            component(1, 1, 0, 0, 8),
            component(2, 1, 0, 0, 8),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_YUVJ422P (13)
    AVPixFmtDescriptor {
        name: "yuvj422p",
        nb_components: 3,
        log2_chroma_w: 1,
        log2_chroma_h: 0,
        comp: [
            component(0, 1, 0, 0, 8),
            component(1, 1, 0, 0, 8),
            component(2, 1, 0, 0, 8),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_YUVJ444P (14)
    AVPixFmtDescriptor {
        name: "yuvj444p",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 1, 0, 0, 8),
            component(1, 1, 0, 0, 8),
            component(2, 1, 0, 0, 8),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_UYVY422 (15)
    AVPixFmtDescriptor {
        name: "uyvy422",
        nb_components: 3,
        log2_chroma_w: 1,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 1, 0, 8),
            component(0, 4, 0, 0, 8),
            component(0, 4, 2, 0, 8),
            EMPTY_COMPONENT,
        ],
        flags: 0,
        alias: None,
    },
    // AV_PIX_FMT_UYYVYY411 (16)
    AVPixFmtDescriptor {
        name: "uyyvyy411",
        nb_components: 3,
        log2_chroma_w: 2,
        log2_chroma_h: 0,
        comp: [
            component(0, 4, 1, 0, 8),
            component(0, 6, 0, 0, 8),
            component(0, 6, 3, 0, 8),
            EMPTY_COMPONENT,
        ],
        flags: 0,
        alias: None,
    },
    // AV_PIX_FMT_BGR8 (17)
    AVPixFmtDescriptor {
        name: "bgr8",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 1, 0, 0, 3),
            component(0, 1, 0, 3, 3),
            component(0, 1, 0, 6, 2),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_RGB,
        alias: None,
    },
    // AV_PIX_FMT_BGR4 (18)
    AVPixFmtDescriptor {
        name: "bgr4",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 4, 3, 0, 1),
            component(0, 4, 1, 0, 2),
            component(0, 4, 0, 0, 1),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BITSTREAM | AV_PIX_FMT_FLAG_RGB,
        alias: None,
    },
    // AV_PIX_FMT_BGR4_BYTE (19)
    AVPixFmtDescriptor {
        name: "bgr4_byte",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 1, 0, 0, 1),
            component(0, 1, 0, 1, 2),
            component(0, 1, 0, 3, 1),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_RGB,
        alias: None,
    },
    // AV_PIX_FMT_RGB8 (20)
    AVPixFmtDescriptor {
        name: "rgb8",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 1, 0, 5, 3),
            component(0, 1, 0, 2, 3),
            component(0, 1, 0, 0, 2),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_RGB,
        alias: None,
    },
    // AV_PIX_FMT_RGB4 (21)
    AVPixFmtDescriptor {
        name: "rgb4",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 4, 0, 0, 1),
            component(0, 4, 1, 0, 2),
            component(0, 4, 3, 0, 1),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BITSTREAM | AV_PIX_FMT_FLAG_RGB,
        alias: None,
    },
    // AV_PIX_FMT_RGB4_BYTE (22)
    AVPixFmtDescriptor {
        name: "rgb4_byte",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 1, 0, 3, 1),
            component(0, 1, 0, 1, 2),
            component(0, 1, 0, 0, 1),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_RGB,
        alias: None,
    },
    // AV_PIX_FMT_NV12 (23)
    AVPixFmtDescriptor {
        name: "nv12",
        nb_components: 3,
        log2_chroma_w: 1,
        log2_chroma_h: 1,
        comp: [
            component(0, 1, 0, 0, 8),
            component(1, 2, 0, 0, 8),
            component(1, 2, 1, 0, 8),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_NV21 (24)
    AVPixFmtDescriptor {
        name: "nv21",
        nb_components: 3,
        log2_chroma_w: 1,
        log2_chroma_h: 1,
        comp: [
            component(0, 1, 0, 0, 8),
            component(1, 2, 1, 0, 8),
            component(1, 2, 0, 0, 8),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_ARGB (25)
    AVPixFmtDescriptor {
        name: "argb",
        nb_components: 4,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 4, 1, 0, 8),
            component(0, 4, 2, 0, 8),
            component(0, 4, 3, 0, 8),
            component(0, 4, 0, 0, 8),
        ],
        flags: AV_PIX_FMT_FLAG_RGB | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_RGBA (26)
    AVPixFmtDescriptor {
        name: "rgba",
        nb_components: 4,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 4, 0, 0, 8),
            component(0, 4, 1, 0, 8),
            component(0, 4, 2, 0, 8),
            component(0, 4, 3, 0, 8),
        ],
        flags: AV_PIX_FMT_FLAG_RGB | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_ABGR (27)
    AVPixFmtDescriptor {
        name: "abgr",
        nb_components: 4,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 4, 3, 0, 8),
            component(0, 4, 2, 0, 8),
            component(0, 4, 1, 0, 8),
            component(0, 4, 0, 0, 8),
        ],
        flags: AV_PIX_FMT_FLAG_RGB | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_BGRA (28)
    AVPixFmtDescriptor {
        name: "bgra",
        nb_components: 4,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 4, 2, 0, 8),
            component(0, 4, 1, 0, 8),
            component(0, 4, 0, 0, 8),
            component(0, 4, 3, 0, 8),
        ],
        flags: AV_PIX_FMT_FLAG_RGB | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_GRAY16BE (29)
    AVPixFmtDescriptor {
        name: "gray16be",
        nb_components: 1,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 16),
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE,
        alias: Some("y16be"),
    },
    // AV_PIX_FMT_GRAY16LE (30)
    AVPixFmtDescriptor {
        name: "gray16le",
        nb_components: 1,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 16),
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
        ],
        flags: 0,
        alias: Some("y16le"),
    },
    // AV_PIX_FMT_YUV440P (31)
    AVPixFmtDescriptor {
        name: "yuv440p",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 1,
        comp: [
            component(0, 1, 0, 0, 8),
            component(1, 1, 0, 0, 8),
            component(2, 1, 0, 0, 8),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_YUVJ440P (32)
    AVPixFmtDescriptor {
        name: "yuvj440p",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 1,
        comp: [
            component(0, 1, 0, 0, 8),
            component(1, 1, 0, 0, 8),
            component(2, 1, 0, 0, 8),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_YUVA420P (33)
    AVPixFmtDescriptor {
        name: "yuva420p",
        nb_components: 4,
        log2_chroma_w: 1,
        log2_chroma_h: 1,
        comp: [
            component(0, 1, 0, 0, 8),
            component(1, 1, 0, 0, 8),
            component(2, 1, 0, 0, 8),
            component(3, 1, 0, 0, 8),
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_RGB48BE (34)
    AVPixFmtDescriptor {
        name: "rgb48be",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 6, 0, 0, 16),
            component(0, 6, 2, 0, 16),
            component(0, 6, 4, 0, 16),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_RGB | AV_PIX_FMT_FLAG_BE,
        alias: None,
    },
    // AV_PIX_FMT_RGB48LE (35)
    AVPixFmtDescriptor {
        name: "rgb48le",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 6, 0, 0, 16),
            component(0, 6, 2, 0, 16),
            component(0, 6, 4, 0, 16),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_RGB,
        alias: None,
    },
    // AV_PIX_FMT_RGB565BE (36)
    AVPixFmtDescriptor {
        name: "rgb565be",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, -1, 3, 5),
            component(0, 2, 0, 5, 6),
            component(0, 2, 0, 0, 5),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_RGB,
        alias: None,
    },
    // AV_PIX_FMT_RGB565LE (37)
    AVPixFmtDescriptor {
        name: "rgb565le",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 1, 3, 5),
            component(0, 2, 0, 5, 6),
            component(0, 2, 0, 0, 5),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_RGB,
        alias: None,
    },
    // AV_PIX_FMT_RGB555BE (38)
    AVPixFmtDescriptor {
        name: "rgb555be",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, -1, 2, 5),
            component(0, 2, 0, 5, 5),
            component(0, 2, 0, 0, 5),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_RGB,
        alias: None,
    },
    // AV_PIX_FMT_RGB555LE (39)
    AVPixFmtDescriptor {
        name: "rgb555le",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 1, 2, 5),
            component(0, 2, 0, 5, 5),
            component(0, 2, 0, 0, 5),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_RGB,
        alias: None,
    },
    // AV_PIX_FMT_BGR565BE (40)
    AVPixFmtDescriptor {
        name: "bgr565be",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 5),
            component(0, 2, 0, 5, 6),
            component(0, 2, -1, 3, 5),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_RGB,
        alias: None,
    },
    // AV_PIX_FMT_BGR565LE (41)
    AVPixFmtDescriptor {
        name: "bgr565le",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 5),
            component(0, 2, 0, 5, 6),
            component(0, 2, 1, 3, 5),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_RGB,
        alias: None,
    },
    // AV_PIX_FMT_BGR555BE (42)
    AVPixFmtDescriptor {
        name: "bgr555be",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 5),
            component(0, 2, 0, 5, 5),
            component(0, 2, -1, 2, 5),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_RGB,
        alias: None,
    },
    // AV_PIX_FMT_BGR555LE (43)
    AVPixFmtDescriptor {
        name: "bgr555le",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 5),
            component(0, 2, 0, 5, 5),
            component(0, 2, 1, 2, 5),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_RGB,
        alias: None,
    },
    // AV_PIX_FMT_VAAPI (44)
    AVPixFmtDescriptor {
        name: "vaapi",
        nb_components: 0,
        log2_chroma_w: 1,
        log2_chroma_h: 1,
        comp: [
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_HWACCEL,
        alias: None,
    },
    // AV_PIX_FMT_YUV420P16LE (45)
    AVPixFmtDescriptor {
        name: "yuv420p16le",
        nb_components: 3,
        log2_chroma_w: 1,
        log2_chroma_h: 1,
        comp: [
            component(0, 2, 0, 0, 16),
            component(1, 2, 0, 0, 16),
            component(2, 2, 0, 0, 16),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_YUV420P16BE (46)
    AVPixFmtDescriptor {
        name: "yuv420p16be",
        nb_components: 3,
        log2_chroma_w: 1,
        log2_chroma_h: 1,
        comp: [
            component(0, 2, 0, 0, 16),
            component(1, 2, 0, 0, 16),
            component(2, 2, 0, 0, 16),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_YUV422P16LE (47)
    AVPixFmtDescriptor {
        name: "yuv422p16le",
        nb_components: 3,
        log2_chroma_w: 1,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 16),
            component(1, 2, 0, 0, 16),
            component(2, 2, 0, 0, 16),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_YUV422P16BE (48)
    AVPixFmtDescriptor {
        name: "yuv422p16be",
        nb_components: 3,
        log2_chroma_w: 1,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 16),
            component(1, 2, 0, 0, 16),
            component(2, 2, 0, 0, 16),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_YUV444P16LE (49)
    AVPixFmtDescriptor {
        name: "yuv444p16le",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 16),
            component(1, 2, 0, 0, 16),
            component(2, 2, 0, 0, 16),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_YUV444P16BE (50)
    AVPixFmtDescriptor {
        name: "yuv444p16be",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 16),
            component(1, 2, 0, 0, 16),
            component(2, 2, 0, 0, 16),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_DXVA2_VLD (51)
    AVPixFmtDescriptor {
        name: "dxva2_vld",
        nb_components: 0,
        log2_chroma_w: 1,
        log2_chroma_h: 1,
        comp: [
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_HWACCEL,
        alias: None,
    },
    // AV_PIX_FMT_RGB444LE (52)
    AVPixFmtDescriptor {
        name: "rgb444le",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 1, 0, 4),
            component(0, 2, 0, 4, 4),
            component(0, 2, 0, 0, 4),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_RGB,
        alias: None,
    },
    // AV_PIX_FMT_RGB444BE (53)
    AVPixFmtDescriptor {
        name: "rgb444be",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, -1, 0, 4),
            component(0, 2, 0, 4, 4),
            component(0, 2, 0, 0, 4),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_RGB,
        alias: None,
    },
    // AV_PIX_FMT_BGR444LE (54)
    AVPixFmtDescriptor {
        name: "bgr444le",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 4),
            component(0, 2, 0, 4, 4),
            component(0, 2, 1, 0, 4),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_RGB,
        alias: None,
    },
    // AV_PIX_FMT_BGR444BE (55)
    AVPixFmtDescriptor {
        name: "bgr444be",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 4),
            component(0, 2, 0, 4, 4),
            component(0, 2, -1, 0, 4),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_RGB,
        alias: None,
    },
    // AV_PIX_FMT_YA8 (56)
    AVPixFmtDescriptor {
        name: "ya8",
        nb_components: 2,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 8),
            component(0, 2, 1, 0, 8),
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_ALPHA,
        alias: Some("gray8a"),
    },
    // AV_PIX_FMT_BGR48BE (57)
    AVPixFmtDescriptor {
        name: "bgr48be",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 6, 4, 0, 16),
            component(0, 6, 2, 0, 16),
            component(0, 6, 0, 0, 16),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_RGB,
        alias: None,
    },
    // AV_PIX_FMT_BGR48LE (58)
    AVPixFmtDescriptor {
        name: "bgr48le",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 6, 4, 0, 16),
            component(0, 6, 2, 0, 16),
            component(0, 6, 0, 0, 16),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_RGB,
        alias: None,
    },
    // AV_PIX_FMT_YUV420P9BE (59)
    AVPixFmtDescriptor {
        name: "yuv420p9be",
        nb_components: 3,
        log2_chroma_w: 1,
        log2_chroma_h: 1,
        comp: [
            component(0, 2, 0, 0, 9),
            component(1, 2, 0, 0, 9),
            component(2, 2, 0, 0, 9),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_YUV420P9LE (60)
    AVPixFmtDescriptor {
        name: "yuv420p9le",
        nb_components: 3,
        log2_chroma_w: 1,
        log2_chroma_h: 1,
        comp: [
            component(0, 2, 0, 0, 9),
            component(1, 2, 0, 0, 9),
            component(2, 2, 0, 0, 9),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_YUV420P10BE (61)
    AVPixFmtDescriptor {
        name: "yuv420p10be",
        nb_components: 3,
        log2_chroma_w: 1,
        log2_chroma_h: 1,
        comp: [
            component(0, 2, 0, 0, 10),
            component(1, 2, 0, 0, 10),
            component(2, 2, 0, 0, 10),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_YUV420P10LE (62)
    AVPixFmtDescriptor {
        name: "yuv420p10le",
        nb_components: 3,
        log2_chroma_w: 1,
        log2_chroma_h: 1,
        comp: [
            component(0, 2, 0, 0, 10),
            component(1, 2, 0, 0, 10),
            component(2, 2, 0, 0, 10),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_YUV422P10BE (63)
    AVPixFmtDescriptor {
        name: "yuv422p10be",
        nb_components: 3,
        log2_chroma_w: 1,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 10),
            component(1, 2, 0, 0, 10),
            component(2, 2, 0, 0, 10),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_YUV422P10LE (64)
    AVPixFmtDescriptor {
        name: "yuv422p10le",
        nb_components: 3,
        log2_chroma_w: 1,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 10),
            component(1, 2, 0, 0, 10),
            component(2, 2, 0, 0, 10),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_YUV444P9BE (65)
    AVPixFmtDescriptor {
        name: "yuv444p9be",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 9),
            component(1, 2, 0, 0, 9),
            component(2, 2, 0, 0, 9),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_YUV444P9LE (66)
    AVPixFmtDescriptor {
        name: "yuv444p9le",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 9),
            component(1, 2, 0, 0, 9),
            component(2, 2, 0, 0, 9),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_YUV444P10BE (67)
    AVPixFmtDescriptor {
        name: "yuv444p10be",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 10),
            component(1, 2, 0, 0, 10),
            component(2, 2, 0, 0, 10),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_YUV444P10LE (68)
    AVPixFmtDescriptor {
        name: "yuv444p10le",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 10),
            component(1, 2, 0, 0, 10),
            component(2, 2, 0, 0, 10),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_YUV422P9BE (69)
    AVPixFmtDescriptor {
        name: "yuv422p9be",
        nb_components: 3,
        log2_chroma_w: 1,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 9),
            component(1, 2, 0, 0, 9),
            component(2, 2, 0, 0, 9),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_YUV422P9LE (70)
    AVPixFmtDescriptor {
        name: "yuv422p9le",
        nb_components: 3,
        log2_chroma_w: 1,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 9),
            component(1, 2, 0, 0, 9),
            component(2, 2, 0, 0, 9),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_GBRP (71)
    AVPixFmtDescriptor {
        name: "gbrp",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(2, 1, 0, 0, 8),
            component(0, 1, 0, 0, 8),
            component(1, 1, 0, 0, 8),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_RGB,
        alias: None,
    },
    // AV_PIX_FMT_GBRP9BE (72)
    AVPixFmtDescriptor {
        name: "gbrp9be",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(2, 2, 0, 0, 9),
            component(0, 2, 0, 0, 9),
            component(1, 2, 0, 0, 9),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_RGB,
        alias: None,
    },
    // AV_PIX_FMT_GBRP9LE (73)
    AVPixFmtDescriptor {
        name: "gbrp9le",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(2, 2, 0, 0, 9),
            component(0, 2, 0, 0, 9),
            component(1, 2, 0, 0, 9),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_RGB,
        alias: None,
    },
    // AV_PIX_FMT_GBRP10BE (74)
    AVPixFmtDescriptor {
        name: "gbrp10be",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(2, 2, 0, 0, 10),
            component(0, 2, 0, 0, 10),
            component(1, 2, 0, 0, 10),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_RGB,
        alias: None,
    },
    // AV_PIX_FMT_GBRP10LE (75)
    AVPixFmtDescriptor {
        name: "gbrp10le",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(2, 2, 0, 0, 10),
            component(0, 2, 0, 0, 10),
            component(1, 2, 0, 0, 10),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_RGB,
        alias: None,
    },
    // AV_PIX_FMT_GBRP16BE (76)
    AVPixFmtDescriptor {
        name: "gbrp16be",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(2, 2, 0, 0, 16),
            component(0, 2, 0, 0, 16),
            component(1, 2, 0, 0, 16),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_RGB,
        alias: None,
    },
    // AV_PIX_FMT_GBRP16LE (77)
    AVPixFmtDescriptor {
        name: "gbrp16le",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(2, 2, 0, 0, 16),
            component(0, 2, 0, 0, 16),
            component(1, 2, 0, 0, 16),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_RGB,
        alias: None,
    },
    // AV_PIX_FMT_YUVA422P (78)
    AVPixFmtDescriptor {
        name: "yuva422p",
        nb_components: 4,
        log2_chroma_w: 1,
        log2_chroma_h: 0,
        comp: [
            component(0, 1, 0, 0, 8),
            component(1, 1, 0, 0, 8),
            component(2, 1, 0, 0, 8),
            component(3, 1, 0, 0, 8),
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_YUVA444P (79)
    AVPixFmtDescriptor {
        name: "yuva444p",
        nb_components: 4,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 1, 0, 0, 8),
            component(1, 1, 0, 0, 8),
            component(2, 1, 0, 0, 8),
            component(3, 1, 0, 0, 8),
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_YUVA420P9BE (80)
    AVPixFmtDescriptor {
        name: "yuva420p9be",
        nb_components: 4,
        log2_chroma_w: 1,
        log2_chroma_h: 1,
        comp: [
            component(0, 2, 0, 0, 9),
            component(1, 2, 0, 0, 9),
            component(2, 2, 0, 0, 9),
            component(3, 2, 0, 0, 9),
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_YUVA420P9LE (81)
    AVPixFmtDescriptor {
        name: "yuva420p9le",
        nb_components: 4,
        log2_chroma_w: 1,
        log2_chroma_h: 1,
        comp: [
            component(0, 2, 0, 0, 9),
            component(1, 2, 0, 0, 9),
            component(2, 2, 0, 0, 9),
            component(3, 2, 0, 0, 9),
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_YUVA422P9BE (82)
    AVPixFmtDescriptor {
        name: "yuva422p9be",
        nb_components: 4,
        log2_chroma_w: 1,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 9),
            component(1, 2, 0, 0, 9),
            component(2, 2, 0, 0, 9),
            component(3, 2, 0, 0, 9),
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_YUVA422P9LE (83)
    AVPixFmtDescriptor {
        name: "yuva422p9le",
        nb_components: 4,
        log2_chroma_w: 1,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 9),
            component(1, 2, 0, 0, 9),
            component(2, 2, 0, 0, 9),
            component(3, 2, 0, 0, 9),
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_YUVA444P9BE (84)
    AVPixFmtDescriptor {
        name: "yuva444p9be",
        nb_components: 4,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 9),
            component(1, 2, 0, 0, 9),
            component(2, 2, 0, 0, 9),
            component(3, 2, 0, 0, 9),
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_YUVA444P9LE (85)
    AVPixFmtDescriptor {
        name: "yuva444p9le",
        nb_components: 4,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 9),
            component(1, 2, 0, 0, 9),
            component(2, 2, 0, 0, 9),
            component(3, 2, 0, 0, 9),
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_YUVA420P10BE (86)
    AVPixFmtDescriptor {
        name: "yuva420p10be",
        nb_components: 4,
        log2_chroma_w: 1,
        log2_chroma_h: 1,
        comp: [
            component(0, 2, 0, 0, 10),
            component(1, 2, 0, 0, 10),
            component(2, 2, 0, 0, 10),
            component(3, 2, 0, 0, 10),
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_YUVA420P10LE (87)
    AVPixFmtDescriptor {
        name: "yuva420p10le",
        nb_components: 4,
        log2_chroma_w: 1,
        log2_chroma_h: 1,
        comp: [
            component(0, 2, 0, 0, 10),
            component(1, 2, 0, 0, 10),
            component(2, 2, 0, 0, 10),
            component(3, 2, 0, 0, 10),
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_YUVA422P10BE (88)
    AVPixFmtDescriptor {
        name: "yuva422p10be",
        nb_components: 4,
        log2_chroma_w: 1,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 10),
            component(1, 2, 0, 0, 10),
            component(2, 2, 0, 0, 10),
            component(3, 2, 0, 0, 10),
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_YUVA422P10LE (89)
    AVPixFmtDescriptor {
        name: "yuva422p10le",
        nb_components: 4,
        log2_chroma_w: 1,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 10),
            component(1, 2, 0, 0, 10),
            component(2, 2, 0, 0, 10),
            component(3, 2, 0, 0, 10),
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_YUVA444P10BE (90)
    AVPixFmtDescriptor {
        name: "yuva444p10be",
        nb_components: 4,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 10),
            component(1, 2, 0, 0, 10),
            component(2, 2, 0, 0, 10),
            component(3, 2, 0, 0, 10),
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_YUVA444P10LE (91)
    AVPixFmtDescriptor {
        name: "yuva444p10le",
        nb_components: 4,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 10),
            component(1, 2, 0, 0, 10),
            component(2, 2, 0, 0, 10),
            component(3, 2, 0, 0, 10),
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_YUVA420P16BE (92)
    AVPixFmtDescriptor {
        name: "yuva420p16be",
        nb_components: 4,
        log2_chroma_w: 1,
        log2_chroma_h: 1,
        comp: [
            component(0, 2, 0, 0, 16),
            component(1, 2, 0, 0, 16),
            component(2, 2, 0, 0, 16),
            component(3, 2, 0, 0, 16),
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_YUVA420P16LE (93)
    AVPixFmtDescriptor {
        name: "yuva420p16le",
        nb_components: 4,
        log2_chroma_w: 1,
        log2_chroma_h: 1,
        comp: [
            component(0, 2, 0, 0, 16),
            component(1, 2, 0, 0, 16),
            component(2, 2, 0, 0, 16),
            component(3, 2, 0, 0, 16),
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_YUVA422P16BE (94)
    AVPixFmtDescriptor {
        name: "yuva422p16be",
        nb_components: 4,
        log2_chroma_w: 1,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 16),
            component(1, 2, 0, 0, 16),
            component(2, 2, 0, 0, 16),
            component(3, 2, 0, 0, 16),
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_YUVA422P16LE (95)
    AVPixFmtDescriptor {
        name: "yuva422p16le",
        nb_components: 4,
        log2_chroma_w: 1,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 16),
            component(1, 2, 0, 0, 16),
            component(2, 2, 0, 0, 16),
            component(3, 2, 0, 0, 16),
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_YUVA444P16BE (96)
    AVPixFmtDescriptor {
        name: "yuva444p16be",
        nb_components: 4,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 16),
            component(1, 2, 0, 0, 16),
            component(2, 2, 0, 0, 16),
            component(3, 2, 0, 0, 16),
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_YUVA444P16LE (97)
    AVPixFmtDescriptor {
        name: "yuva444p16le",
        nb_components: 4,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 16),
            component(1, 2, 0, 0, 16),
            component(2, 2, 0, 0, 16),
            component(3, 2, 0, 0, 16),
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_VDPAU (98)
    AVPixFmtDescriptor {
        name: "vdpau",
        nb_components: 0,
        log2_chroma_w: 1,
        log2_chroma_h: 1,
        comp: [
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_HWACCEL,
        alias: None,
    },
    // AV_PIX_FMT_XYZ12LE (99)
    AVPixFmtDescriptor {
        name: "xyz12le",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 6, 0, 4, 12),
            component(0, 6, 2, 4, 12),
            component(0, 6, 4, 4, 12),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_XYZ,
        alias: None,
    },
    // AV_PIX_FMT_XYZ12BE (100)
    AVPixFmtDescriptor {
        name: "xyz12be",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 6, 0, 4, 12),
            component(0, 6, 2, 4, 12),
            component(0, 6, 4, 4, 12),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_XYZ | AV_PIX_FMT_FLAG_BE,
        alias: None,
    },
    // AV_PIX_FMT_NV16 (101)
    AVPixFmtDescriptor {
        name: "nv16",
        nb_components: 3,
        log2_chroma_w: 1,
        log2_chroma_h: 0,
        comp: [
            component(0, 1, 0, 0, 8),
            component(1, 2, 0, 0, 8),
            component(1, 2, 1, 0, 8),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_NV20LE (102)
    AVPixFmtDescriptor {
        name: "nv20le",
        nb_components: 3,
        log2_chroma_w: 1,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 10),
            component(1, 4, 0, 0, 10),
            component(1, 4, 2, 0, 10),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_NV20BE (103)
    AVPixFmtDescriptor {
        name: "nv20be",
        nb_components: 3,
        log2_chroma_w: 1,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 10),
            component(1, 4, 0, 0, 10),
            component(1, 4, 2, 0, 10),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_BE,
        alias: None,
    },
    // AV_PIX_FMT_RGBA64BE (104)
    AVPixFmtDescriptor {
        name: "rgba64be",
        nb_components: 4,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 8, 0, 0, 16),
            component(0, 8, 2, 0, 16),
            component(0, 8, 4, 0, 16),
            component(0, 8, 6, 0, 16),
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_RGB | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_RGBA64LE (105)
    AVPixFmtDescriptor {
        name: "rgba64le",
        nb_components: 4,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 8, 0, 0, 16),
            component(0, 8, 2, 0, 16),
            component(0, 8, 4, 0, 16),
            component(0, 8, 6, 0, 16),
        ],
        flags: AV_PIX_FMT_FLAG_RGB | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_BGRA64BE (106)
    AVPixFmtDescriptor {
        name: "bgra64be",
        nb_components: 4,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 8, 4, 0, 16),
            component(0, 8, 2, 0, 16),
            component(0, 8, 0, 0, 16),
            component(0, 8, 6, 0, 16),
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_RGB | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_BGRA64LE (107)
    AVPixFmtDescriptor {
        name: "bgra64le",
        nb_components: 4,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 8, 4, 0, 16),
            component(0, 8, 2, 0, 16),
            component(0, 8, 0, 0, 16),
            component(0, 8, 6, 0, 16),
        ],
        flags: AV_PIX_FMT_FLAG_RGB | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_YVYU422 (108)
    AVPixFmtDescriptor {
        name: "yvyu422",
        nb_components: 3,
        log2_chroma_w: 1,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 8),
            component(0, 4, 3, 0, 8),
            component(0, 4, 1, 0, 8),
            EMPTY_COMPONENT,
        ],
        flags: 0,
        alias: None,
    },
    // AV_PIX_FMT_YA16BE (109)
    AVPixFmtDescriptor {
        name: "ya16be",
        nb_components: 2,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 4, 0, 0, 16),
            component(0, 4, 2, 0, 16),
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_YA16LE (110)
    AVPixFmtDescriptor {
        name: "ya16le",
        nb_components: 2,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 4, 0, 0, 16),
            component(0, 4, 2, 0, 16),
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_GBRAP (111)
    AVPixFmtDescriptor {
        name: "gbrap",
        nb_components: 4,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(2, 1, 0, 0, 8),
            component(0, 1, 0, 0, 8),
            component(1, 1, 0, 0, 8),
            component(3, 1, 0, 0, 8),
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_RGB | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_GBRAP16BE (112)
    AVPixFmtDescriptor {
        name: "gbrap16be",
        nb_components: 4,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(2, 2, 0, 0, 16),
            component(0, 2, 0, 0, 16),
            component(1, 2, 0, 0, 16),
            component(3, 2, 0, 0, 16),
        ],
        flags: AV_PIX_FMT_FLAG_BE
            | AV_PIX_FMT_FLAG_PLANAR
            | AV_PIX_FMT_FLAG_RGB
            | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_GBRAP16LE (113)
    AVPixFmtDescriptor {
        name: "gbrap16le",
        nb_components: 4,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(2, 2, 0, 0, 16),
            component(0, 2, 0, 0, 16),
            component(1, 2, 0, 0, 16),
            component(3, 2, 0, 0, 16),
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_RGB | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_QSV (114)
    AVPixFmtDescriptor {
        name: "qsv",
        nb_components: 0,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_HWACCEL,
        alias: None,
    },
    // AV_PIX_FMT_MMAL (115)
    AVPixFmtDescriptor {
        name: "mmal",
        nb_components: 0,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_HWACCEL,
        alias: None,
    },
    // AV_PIX_FMT_D3D11VA_VLD (116)
    AVPixFmtDescriptor {
        name: "d3d11va_vld",
        nb_components: 0,
        log2_chroma_w: 1,
        log2_chroma_h: 1,
        comp: [
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_HWACCEL,
        alias: None,
    },
    // AV_PIX_FMT_CUDA (117)
    AVPixFmtDescriptor {
        name: "cuda",
        nb_components: 0,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_HWACCEL,
        alias: None,
    },
    // AV_PIX_FMT_0RGB (118)
    AVPixFmtDescriptor {
        name: "0rgb",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 4, 1, 0, 8),
            component(0, 4, 2, 0, 8),
            component(0, 4, 3, 0, 8),
            component(0, 4, 0, 0, 8),
        ],
        flags: AV_PIX_FMT_FLAG_RGB,
        alias: None,
    },
    // AV_PIX_FMT_RGB0 (119)
    AVPixFmtDescriptor {
        name: "rgb0",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 4, 0, 0, 8),
            component(0, 4, 1, 0, 8),
            component(0, 4, 2, 0, 8),
            component(0, 4, 3, 0, 8),
        ],
        flags: AV_PIX_FMT_FLAG_RGB,
        alias: None,
    },
    // AV_PIX_FMT_0BGR (120)
    AVPixFmtDescriptor {
        name: "0bgr",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 4, 3, 0, 8),
            component(0, 4, 2, 0, 8),
            component(0, 4, 1, 0, 8),
            component(0, 4, 0, 0, 8),
        ],
        flags: AV_PIX_FMT_FLAG_RGB,
        alias: None,
    },
    // AV_PIX_FMT_BGR0 (121)
    AVPixFmtDescriptor {
        name: "bgr0",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 4, 2, 0, 8),
            component(0, 4, 1, 0, 8),
            component(0, 4, 0, 0, 8),
            component(0, 4, 3, 0, 8),
        ],
        flags: AV_PIX_FMT_FLAG_RGB,
        alias: None,
    },
    // AV_PIX_FMT_YUV420P12BE (122)
    AVPixFmtDescriptor {
        name: "yuv420p12be",
        nb_components: 3,
        log2_chroma_w: 1,
        log2_chroma_h: 1,
        comp: [
            component(0, 2, 0, 0, 12),
            component(1, 2, 0, 0, 12),
            component(2, 2, 0, 0, 12),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_YUV420P12LE (123)
    AVPixFmtDescriptor {
        name: "yuv420p12le",
        nb_components: 3,
        log2_chroma_w: 1,
        log2_chroma_h: 1,
        comp: [
            component(0, 2, 0, 0, 12),
            component(1, 2, 0, 0, 12),
            component(2, 2, 0, 0, 12),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_YUV420P14BE (124)
    AVPixFmtDescriptor {
        name: "yuv420p14be",
        nb_components: 3,
        log2_chroma_w: 1,
        log2_chroma_h: 1,
        comp: [
            component(0, 2, 0, 0, 14),
            component(1, 2, 0, 0, 14),
            component(2, 2, 0, 0, 14),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_YUV420P14LE (125)
    AVPixFmtDescriptor {
        name: "yuv420p14le",
        nb_components: 3,
        log2_chroma_w: 1,
        log2_chroma_h: 1,
        comp: [
            component(0, 2, 0, 0, 14),
            component(1, 2, 0, 0, 14),
            component(2, 2, 0, 0, 14),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_YUV422P12BE (126)
    AVPixFmtDescriptor {
        name: "yuv422p12be",
        nb_components: 3,
        log2_chroma_w: 1,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 12),
            component(1, 2, 0, 0, 12),
            component(2, 2, 0, 0, 12),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_YUV422P12LE (127)
    AVPixFmtDescriptor {
        name: "yuv422p12le",
        nb_components: 3,
        log2_chroma_w: 1,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 12),
            component(1, 2, 0, 0, 12),
            component(2, 2, 0, 0, 12),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_YUV422P14BE (128)
    AVPixFmtDescriptor {
        name: "yuv422p14be",
        nb_components: 3,
        log2_chroma_w: 1,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 14),
            component(1, 2, 0, 0, 14),
            component(2, 2, 0, 0, 14),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_YUV422P14LE (129)
    AVPixFmtDescriptor {
        name: "yuv422p14le",
        nb_components: 3,
        log2_chroma_w: 1,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 14),
            component(1, 2, 0, 0, 14),
            component(2, 2, 0, 0, 14),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_YUV444P12BE (130)
    AVPixFmtDescriptor {
        name: "yuv444p12be",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 12),
            component(1, 2, 0, 0, 12),
            component(2, 2, 0, 0, 12),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_YUV444P12LE (131)
    AVPixFmtDescriptor {
        name: "yuv444p12le",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 12),
            component(1, 2, 0, 0, 12),
            component(2, 2, 0, 0, 12),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_YUV444P14BE (132)
    AVPixFmtDescriptor {
        name: "yuv444p14be",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 14),
            component(1, 2, 0, 0, 14),
            component(2, 2, 0, 0, 14),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_YUV444P14LE (133)
    AVPixFmtDescriptor {
        name: "yuv444p14le",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 14),
            component(1, 2, 0, 0, 14),
            component(2, 2, 0, 0, 14),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_GBRP12BE (134)
    AVPixFmtDescriptor {
        name: "gbrp12be",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(2, 2, 0, 0, 12),
            component(0, 2, 0, 0, 12),
            component(1, 2, 0, 0, 12),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_RGB,
        alias: None,
    },
    // AV_PIX_FMT_GBRP12LE (135)
    AVPixFmtDescriptor {
        name: "gbrp12le",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(2, 2, 0, 0, 12),
            component(0, 2, 0, 0, 12),
            component(1, 2, 0, 0, 12),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_RGB,
        alias: None,
    },
    // AV_PIX_FMT_GBRP14BE (136)
    AVPixFmtDescriptor {
        name: "gbrp14be",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(2, 2, 0, 0, 14),
            component(0, 2, 0, 0, 14),
            component(1, 2, 0, 0, 14),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_RGB,
        alias: None,
    },
    // AV_PIX_FMT_GBRP14LE (137)
    AVPixFmtDescriptor {
        name: "gbrp14le",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(2, 2, 0, 0, 14),
            component(0, 2, 0, 0, 14),
            component(1, 2, 0, 0, 14),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_RGB,
        alias: None,
    },
    // AV_PIX_FMT_YUVJ411P (138)
    AVPixFmtDescriptor {
        name: "yuvj411p",
        nb_components: 3,
        log2_chroma_w: 2,
        log2_chroma_h: 0,
        comp: [
            component(0, 1, 0, 0, 8),
            component(1, 1, 0, 0, 8),
            component(2, 1, 0, 0, 8),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_BAYER_BGGR8 (139)
    AVPixFmtDescriptor {
        name: "bayer_bggr8",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 1, 0, 0, 2),
            component(0, 1, 0, 0, 4),
            component(0, 1, 0, 0, 2),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_RGB | AV_PIX_FMT_FLAG_BAYER,
        alias: None,
    },
    // AV_PIX_FMT_BAYER_RGGB8 (140)
    AVPixFmtDescriptor {
        name: "bayer_rggb8",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 1, 0, 0, 2),
            component(0, 1, 0, 0, 4),
            component(0, 1, 0, 0, 2),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_RGB | AV_PIX_FMT_FLAG_BAYER,
        alias: None,
    },
    // AV_PIX_FMT_BAYER_GBRG8 (141)
    AVPixFmtDescriptor {
        name: "bayer_gbrg8",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 1, 0, 0, 2),
            component(0, 1, 0, 0, 4),
            component(0, 1, 0, 0, 2),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_RGB | AV_PIX_FMT_FLAG_BAYER,
        alias: None,
    },
    // AV_PIX_FMT_BAYER_GRBG8 (142)
    AVPixFmtDescriptor {
        name: "bayer_grbg8",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 1, 0, 0, 2),
            component(0, 1, 0, 0, 4),
            component(0, 1, 0, 0, 2),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_RGB | AV_PIX_FMT_FLAG_BAYER,
        alias: None,
    },
    // AV_PIX_FMT_BAYER_BGGR16LE (143)
    AVPixFmtDescriptor {
        name: "bayer_bggr16le",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 4),
            component(0, 2, 0, 0, 8),
            component(0, 2, 0, 0, 4),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_RGB | AV_PIX_FMT_FLAG_BAYER,
        alias: None,
    },
    // AV_PIX_FMT_BAYER_BGGR16BE (144)
    AVPixFmtDescriptor {
        name: "bayer_bggr16be",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 4),
            component(0, 2, 0, 0, 8),
            component(0, 2, 0, 0, 4),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_RGB | AV_PIX_FMT_FLAG_BAYER,
        alias: None,
    },
    // AV_PIX_FMT_BAYER_RGGB16LE (145)
    AVPixFmtDescriptor {
        name: "bayer_rggb16le",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 4),
            component(0, 2, 0, 0, 8),
            component(0, 2, 0, 0, 4),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_RGB | AV_PIX_FMT_FLAG_BAYER,
        alias: None,
    },
    // AV_PIX_FMT_BAYER_RGGB16BE (146)
    AVPixFmtDescriptor {
        name: "bayer_rggb16be",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 4),
            component(0, 2, 0, 0, 8),
            component(0, 2, 0, 0, 4),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_RGB | AV_PIX_FMT_FLAG_BAYER,
        alias: None,
    },
    // AV_PIX_FMT_BAYER_GBRG16LE (147)
    AVPixFmtDescriptor {
        name: "bayer_gbrg16le",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 4),
            component(0, 2, 0, 0, 8),
            component(0, 2, 0, 0, 4),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_RGB | AV_PIX_FMT_FLAG_BAYER,
        alias: None,
    },
    // AV_PIX_FMT_BAYER_GBRG16BE (148)
    AVPixFmtDescriptor {
        name: "bayer_gbrg16be",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 4),
            component(0, 2, 0, 0, 8),
            component(0, 2, 0, 0, 4),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_RGB | AV_PIX_FMT_FLAG_BAYER,
        alias: None,
    },
    // AV_PIX_FMT_BAYER_GRBG16LE (149)
    AVPixFmtDescriptor {
        name: "bayer_grbg16le",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 4),
            component(0, 2, 0, 0, 8),
            component(0, 2, 0, 0, 4),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_RGB | AV_PIX_FMT_FLAG_BAYER,
        alias: None,
    },
    // AV_PIX_FMT_BAYER_GRBG16BE (150)
    AVPixFmtDescriptor {
        name: "bayer_grbg16be",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 4),
            component(0, 2, 0, 0, 8),
            component(0, 2, 0, 0, 4),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_RGB | AV_PIX_FMT_FLAG_BAYER,
        alias: None,
    },
    // AV_PIX_FMT_YUV440P10LE (151)
    AVPixFmtDescriptor {
        name: "yuv440p10le",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 1,
        comp: [
            component(0, 2, 0, 0, 10),
            component(1, 2, 0, 0, 10),
            component(2, 2, 0, 0, 10),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_YUV440P10BE (152)
    AVPixFmtDescriptor {
        name: "yuv440p10be",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 1,
        comp: [
            component(0, 2, 0, 0, 10),
            component(1, 2, 0, 0, 10),
            component(2, 2, 0, 0, 10),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_YUV440P12LE (153)
    AVPixFmtDescriptor {
        name: "yuv440p12le",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 1,
        comp: [
            component(0, 2, 0, 0, 12),
            component(1, 2, 0, 0, 12),
            component(2, 2, 0, 0, 12),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_YUV440P12BE (154)
    AVPixFmtDescriptor {
        name: "yuv440p12be",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 1,
        comp: [
            component(0, 2, 0, 0, 12),
            component(1, 2, 0, 0, 12),
            component(2, 2, 0, 0, 12),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_AYUV64LE (155)
    AVPixFmtDescriptor {
        name: "ayuv64le",
        nb_components: 4,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 8, 2, 0, 16),
            component(0, 8, 4, 0, 16),
            component(0, 8, 6, 0, 16),
            component(0, 8, 0, 0, 16),
        ],
        flags: AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_AYUV64BE (156)
    AVPixFmtDescriptor {
        name: "ayuv64be",
        nb_components: 4,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 8, 2, 0, 16),
            component(0, 8, 4, 0, 16),
            component(0, 8, 6, 0, 16),
            component(0, 8, 0, 0, 16),
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_VIDEOTOOLBOX (157)
    AVPixFmtDescriptor {
        name: "videotoolbox_vld",
        nb_components: 0,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_HWACCEL,
        alias: None,
    },
    // AV_PIX_FMT_P010LE (158)
    AVPixFmtDescriptor {
        name: "p010le",
        nb_components: 3,
        log2_chroma_w: 1,
        log2_chroma_h: 1,
        comp: [
            component(0, 2, 0, 6, 10),
            component(1, 4, 0, 6, 10),
            component(1, 4, 2, 6, 10),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_P010BE (159)
    AVPixFmtDescriptor {
        name: "p010be",
        nb_components: 3,
        log2_chroma_w: 1,
        log2_chroma_h: 1,
        comp: [
            component(0, 2, 0, 6, 10),
            component(1, 4, 0, 6, 10),
            component(1, 4, 2, 6, 10),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_BE,
        alias: None,
    },
    // AV_PIX_FMT_GBRAP12BE (160)
    AVPixFmtDescriptor {
        name: "gbrap12be",
        nb_components: 4,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(2, 2, 0, 0, 12),
            component(0, 2, 0, 0, 12),
            component(1, 2, 0, 0, 12),
            component(3, 2, 0, 0, 12),
        ],
        flags: AV_PIX_FMT_FLAG_BE
            | AV_PIX_FMT_FLAG_PLANAR
            | AV_PIX_FMT_FLAG_RGB
            | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_GBRAP12LE (161)
    AVPixFmtDescriptor {
        name: "gbrap12le",
        nb_components: 4,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(2, 2, 0, 0, 12),
            component(0, 2, 0, 0, 12),
            component(1, 2, 0, 0, 12),
            component(3, 2, 0, 0, 12),
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_RGB | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_GBRAP10BE (162)
    AVPixFmtDescriptor {
        name: "gbrap10be",
        nb_components: 4,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(2, 2, 0, 0, 10),
            component(0, 2, 0, 0, 10),
            component(1, 2, 0, 0, 10),
            component(3, 2, 0, 0, 10),
        ],
        flags: AV_PIX_FMT_FLAG_BE
            | AV_PIX_FMT_FLAG_PLANAR
            | AV_PIX_FMT_FLAG_RGB
            | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_GBRAP10LE (163)
    AVPixFmtDescriptor {
        name: "gbrap10le",
        nb_components: 4,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(2, 2, 0, 0, 10),
            component(0, 2, 0, 0, 10),
            component(1, 2, 0, 0, 10),
            component(3, 2, 0, 0, 10),
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_RGB | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_MEDIACODEC (164)
    AVPixFmtDescriptor {
        name: "mediacodec",
        nb_components: 0,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_HWACCEL,
        alias: None,
    },
    // AV_PIX_FMT_GRAY12BE (165)
    AVPixFmtDescriptor {
        name: "gray12be",
        nb_components: 1,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 12),
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE,
        alias: Some("y12be"),
    },
    // AV_PIX_FMT_GRAY12LE (166)
    AVPixFmtDescriptor {
        name: "gray12le",
        nb_components: 1,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 12),
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
        ],
        flags: 0,
        alias: Some("y12le"),
    },
    // AV_PIX_FMT_GRAY10BE (167)
    AVPixFmtDescriptor {
        name: "gray10be",
        nb_components: 1,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 10),
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE,
        alias: Some("y10be"),
    },
    // AV_PIX_FMT_GRAY10LE (168)
    AVPixFmtDescriptor {
        name: "gray10le",
        nb_components: 1,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 10),
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
        ],
        flags: 0,
        alias: Some("y10le"),
    },
    // AV_PIX_FMT_P016LE (169)
    AVPixFmtDescriptor {
        name: "p016le",
        nb_components: 3,
        log2_chroma_w: 1,
        log2_chroma_h: 1,
        comp: [
            component(0, 2, 0, 0, 16),
            component(1, 4, 0, 0, 16),
            component(1, 4, 2, 0, 16),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_P016BE (170)
    AVPixFmtDescriptor {
        name: "p016be",
        nb_components: 3,
        log2_chroma_w: 1,
        log2_chroma_h: 1,
        comp: [
            component(0, 2, 0, 0, 16),
            component(1, 4, 0, 0, 16),
            component(1, 4, 2, 0, 16),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_BE,
        alias: None,
    },
    // AV_PIX_FMT_D3D11 (171)
    AVPixFmtDescriptor {
        name: "d3d11",
        nb_components: 0,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_HWACCEL,
        alias: None,
    },
    // AV_PIX_FMT_GRAY9BE (172)
    AVPixFmtDescriptor {
        name: "gray9be",
        nb_components: 1,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 9),
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE,
        alias: Some("y9be"),
    },
    // AV_PIX_FMT_GRAY9LE (173)
    AVPixFmtDescriptor {
        name: "gray9le",
        nb_components: 1,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 9),
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
        ],
        flags: 0,
        alias: Some("y9le"),
    },
    // AV_PIX_FMT_GBRPF32BE (174)
    AVPixFmtDescriptor {
        name: "gbrpf32be",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(2, 4, 0, 0, 32),
            component(0, 4, 0, 0, 32),
            component(1, 4, 0, 0, 32),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE
            | AV_PIX_FMT_FLAG_PLANAR
            | AV_PIX_FMT_FLAG_RGB
            | AV_PIX_FMT_FLAG_FLOAT,
        alias: None,
    },
    // AV_PIX_FMT_GBRPF32LE (175)
    AVPixFmtDescriptor {
        name: "gbrpf32le",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(2, 4, 0, 0, 32),
            component(0, 4, 0, 0, 32),
            component(1, 4, 0, 0, 32),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_FLOAT | AV_PIX_FMT_FLAG_RGB,
        alias: None,
    },
    // AV_PIX_FMT_GBRAPF32BE (176)
    AVPixFmtDescriptor {
        name: "gbrapf32be",
        nb_components: 4,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(2, 4, 0, 0, 32),
            component(0, 4, 0, 0, 32),
            component(1, 4, 0, 0, 32),
            component(3, 4, 0, 0, 32),
        ],
        flags: AV_PIX_FMT_FLAG_BE
            | AV_PIX_FMT_FLAG_PLANAR
            | AV_PIX_FMT_FLAG_ALPHA
            | AV_PIX_FMT_FLAG_RGB
            | AV_PIX_FMT_FLAG_FLOAT,
        alias: None,
    },
    // AV_PIX_FMT_GBRAPF32LE (177)
    AVPixFmtDescriptor {
        name: "gbrapf32le",
        nb_components: 4,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(2, 4, 0, 0, 32),
            component(0, 4, 0, 0, 32),
            component(1, 4, 0, 0, 32),
            component(3, 4, 0, 0, 32),
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR
            | AV_PIX_FMT_FLAG_ALPHA
            | AV_PIX_FMT_FLAG_RGB
            | AV_PIX_FMT_FLAG_FLOAT,
        alias: None,
    },
    // AV_PIX_FMT_DRM_PRIME (178)
    AVPixFmtDescriptor {
        name: "drm_prime",
        nb_components: 0,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_HWACCEL,
        alias: None,
    },
    // AV_PIX_FMT_OPENCL (179)
    AVPixFmtDescriptor {
        name: "opencl",
        nb_components: 0,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_HWACCEL,
        alias: None,
    },
    // AV_PIX_FMT_GRAY14BE (180)
    AVPixFmtDescriptor {
        name: "gray14be",
        nb_components: 1,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 14),
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE,
        alias: Some("y14be"),
    },
    // AV_PIX_FMT_GRAY14LE (181)
    AVPixFmtDescriptor {
        name: "gray14le",
        nb_components: 1,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 14),
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
        ],
        flags: 0,
        alias: Some("y14le"),
    },
    // AV_PIX_FMT_GRAYF32BE (182)
    AVPixFmtDescriptor {
        name: "grayf32be",
        nb_components: 1,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 4, 0, 0, 32),
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_FLOAT,
        alias: Some("yf32be"),
    },
    // AV_PIX_FMT_GRAYF32LE (183)
    AVPixFmtDescriptor {
        name: "grayf32le",
        nb_components: 1,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 4, 0, 0, 32),
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_FLOAT,
        alias: Some("yf32le"),
    },
    // AV_PIX_FMT_YUVA422P12BE (184)
    AVPixFmtDescriptor {
        name: "yuva422p12be",
        nb_components: 4,
        log2_chroma_w: 1,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 12),
            component(1, 2, 0, 0, 12),
            component(2, 2, 0, 0, 12),
            component(3, 2, 0, 0, 12),
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_YUVA422P12LE (185)
    AVPixFmtDescriptor {
        name: "yuva422p12le",
        nb_components: 4,
        log2_chroma_w: 1,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 12),
            component(1, 2, 0, 0, 12),
            component(2, 2, 0, 0, 12),
            component(3, 2, 0, 0, 12),
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_YUVA444P12BE (186)
    AVPixFmtDescriptor {
        name: "yuva444p12be",
        nb_components: 4,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 12),
            component(1, 2, 0, 0, 12),
            component(2, 2, 0, 0, 12),
            component(3, 2, 0, 0, 12),
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_YUVA444P12LE (187)
    AVPixFmtDescriptor {
        name: "yuva444p12le",
        nb_components: 4,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 12),
            component(1, 2, 0, 0, 12),
            component(2, 2, 0, 0, 12),
            component(3, 2, 0, 0, 12),
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_NV24 (188)
    AVPixFmtDescriptor {
        name: "nv24",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 1, 0, 0, 8),
            component(1, 2, 0, 0, 8),
            component(1, 2, 1, 0, 8),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_NV42 (189)
    AVPixFmtDescriptor {
        name: "nv42",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 1, 0, 0, 8),
            component(1, 2, 1, 0, 8),
            component(1, 2, 0, 0, 8),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_VULKAN (190)
    AVPixFmtDescriptor {
        name: "vulkan",
        nb_components: 0,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_HWACCEL,
        alias: None,
    },
    // AV_PIX_FMT_Y210BE (191)
    AVPixFmtDescriptor {
        name: "y210be",
        nb_components: 3,
        log2_chroma_w: 1,
        log2_chroma_h: 0,
        comp: [
            component(0, 4, 0, 6, 10),
            component(0, 8, 2, 6, 10),
            component(0, 8, 6, 6, 10),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE,
        alias: None,
    },
    // AV_PIX_FMT_Y210LE (192)
    AVPixFmtDescriptor {
        name: "y210le",
        nb_components: 3,
        log2_chroma_w: 1,
        log2_chroma_h: 0,
        comp: [
            component(0, 4, 0, 6, 10),
            component(0, 8, 2, 6, 10),
            component(0, 8, 6, 6, 10),
            EMPTY_COMPONENT,
        ],
        flags: 0,
        alias: None,
    },
    // AV_PIX_FMT_X2RGB10LE (193)
    AVPixFmtDescriptor {
        name: "x2rgb10le",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 4, 2, 4, 10),
            component(0, 4, 1, 2, 10),
            component(0, 4, 0, 0, 10),
            component(0, 4, 3, 6, 2),
        ],
        flags: AV_PIX_FMT_FLAG_RGB,
        alias: None,
    },
    // AV_PIX_FMT_X2RGB10BE (194)
    AVPixFmtDescriptor {
        name: "x2rgb10be",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 4, 0, 4, 10),
            component(0, 4, 1, 2, 10),
            component(0, 4, 2, 0, 10),
            component(0, 4, 3, 6, 2),
        ],
        flags: AV_PIX_FMT_FLAG_RGB | AV_PIX_FMT_FLAG_BE,
        alias: None,
    },
    // AV_PIX_FMT_X2BGR10LE (195)
    AVPixFmtDescriptor {
        name: "x2bgr10le",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 4, 0, 0, 10),
            component(0, 4, 1, 2, 10),
            component(0, 4, 2, 4, 10),
            component(0, 4, 3, 6, 2),
        ],
        flags: AV_PIX_FMT_FLAG_RGB,
        alias: None,
    },
    // AV_PIX_FMT_X2BGR10BE (196)
    AVPixFmtDescriptor {
        name: "x2bgr10be",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 4, 2, 0, 10),
            component(0, 4, 1, 2, 10),
            component(0, 4, 0, 4, 10),
            component(0, 4, 3, 6, 2),
        ],
        flags: AV_PIX_FMT_FLAG_RGB | AV_PIX_FMT_FLAG_BE,
        alias: None,
    },
    // AV_PIX_FMT_P210BE (197)
    AVPixFmtDescriptor {
        name: "p210be",
        nb_components: 3,
        log2_chroma_w: 1,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 6, 10),
            component(1, 4, 0, 6, 10),
            component(1, 4, 2, 6, 10),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_BE,
        alias: None,
    },
    // AV_PIX_FMT_P210LE (198)
    AVPixFmtDescriptor {
        name: "p210le",
        nb_components: 3,
        log2_chroma_w: 1,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 6, 10),
            component(1, 4, 0, 6, 10),
            component(1, 4, 2, 6, 10),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_P410BE (199)
    AVPixFmtDescriptor {
        name: "p410be",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 6, 10),
            component(1, 4, 0, 6, 10),
            component(1, 4, 2, 6, 10),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_BE,
        alias: None,
    },
    // AV_PIX_FMT_P410LE (200)
    AVPixFmtDescriptor {
        name: "p410le",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 6, 10),
            component(1, 4, 0, 6, 10),
            component(1, 4, 2, 6, 10),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_P216BE (201)
    AVPixFmtDescriptor {
        name: "p216be",
        nb_components: 3,
        log2_chroma_w: 1,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 16),
            component(1, 4, 0, 0, 16),
            component(1, 4, 2, 0, 16),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_BE,
        alias: None,
    },
    // AV_PIX_FMT_P216LE (202)
    AVPixFmtDescriptor {
        name: "p216le",
        nb_components: 3,
        log2_chroma_w: 1,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 16),
            component(1, 4, 0, 0, 16),
            component(1, 4, 2, 0, 16),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_P416BE (203)
    AVPixFmtDescriptor {
        name: "p416be",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 16),
            component(1, 4, 0, 0, 16),
            component(1, 4, 2, 0, 16),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_BE,
        alias: None,
    },
    // AV_PIX_FMT_P416LE (204)
    AVPixFmtDescriptor {
        name: "p416le",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 16),
            component(1, 4, 0, 0, 16),
            component(1, 4, 2, 0, 16),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_VUYA (205)
    AVPixFmtDescriptor {
        name: "vuya",
        nb_components: 4,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 4, 2, 0, 8),
            component(0, 4, 1, 0, 8),
            component(0, 4, 0, 0, 8),
            component(0, 4, 3, 0, 8),
        ],
        flags: AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_RGBAF16BE (206)
    AVPixFmtDescriptor {
        name: "rgbaf16be",
        nb_components: 4,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 8, 0, 0, 16),
            component(0, 8, 2, 0, 16),
            component(0, 8, 4, 0, 16),
            component(0, 8, 6, 0, 16),
        ],
        flags: AV_PIX_FMT_FLAG_BE
            | AV_PIX_FMT_FLAG_RGB
            | AV_PIX_FMT_FLAG_ALPHA
            | AV_PIX_FMT_FLAG_FLOAT,
        alias: None,
    },
    // AV_PIX_FMT_RGBAF16LE (207)
    AVPixFmtDescriptor {
        name: "rgbaf16le",
        nb_components: 4,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 8, 0, 0, 16),
            component(0, 8, 2, 0, 16),
            component(0, 8, 4, 0, 16),
            component(0, 8, 6, 0, 16),
        ],
        flags: AV_PIX_FMT_FLAG_RGB | AV_PIX_FMT_FLAG_ALPHA | AV_PIX_FMT_FLAG_FLOAT,
        alias: None,
    },
    // AV_PIX_FMT_VUYX (208)
    AVPixFmtDescriptor {
        name: "vuyx",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 4, 2, 0, 8),
            component(0, 4, 1, 0, 8),
            component(0, 4, 0, 0, 8),
            component(0, 4, 3, 0, 8),
        ],
        flags: 0,
        alias: None,
    },
    // AV_PIX_FMT_P012LE (209)
    AVPixFmtDescriptor {
        name: "p012le",
        nb_components: 3,
        log2_chroma_w: 1,
        log2_chroma_h: 1,
        comp: [
            component(0, 2, 0, 4, 12),
            component(1, 4, 0, 4, 12),
            component(1, 4, 2, 4, 12),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_P012BE (210)
    AVPixFmtDescriptor {
        name: "p012be",
        nb_components: 3,
        log2_chroma_w: 1,
        log2_chroma_h: 1,
        comp: [
            component(0, 2, 0, 4, 12),
            component(1, 4, 0, 4, 12),
            component(1, 4, 2, 4, 12),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_BE,
        alias: None,
    },
    // AV_PIX_FMT_Y212BE (211)
    AVPixFmtDescriptor {
        name: "y212be",
        nb_components: 3,
        log2_chroma_w: 1,
        log2_chroma_h: 0,
        comp: [
            component(0, 4, 0, 4, 12),
            component(0, 8, 2, 4, 12),
            component(0, 8, 6, 4, 12),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE,
        alias: None,
    },
    // AV_PIX_FMT_Y212LE (212)
    AVPixFmtDescriptor {
        name: "y212le",
        nb_components: 3,
        log2_chroma_w: 1,
        log2_chroma_h: 0,
        comp: [
            component(0, 4, 0, 4, 12),
            component(0, 8, 2, 4, 12),
            component(0, 8, 6, 4, 12),
            EMPTY_COMPONENT,
        ],
        flags: 0,
        alias: None,
    },
    // AV_PIX_FMT_XV30BE (213)
    AVPixFmtDescriptor {
        name: "xv30be",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 32, 10, 0, 10),
            component(0, 32, 0, 0, 10),
            component(0, 32, 20, 0, 10),
            component(0, 32, 30, 0, 2),
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_BITSTREAM,
        alias: None,
    },
    // AV_PIX_FMT_XV30LE (214)
    AVPixFmtDescriptor {
        name: "xv30le",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 4, 1, 2, 10),
            component(0, 4, 0, 0, 10),
            component(0, 4, 2, 4, 10),
            component(0, 4, 3, 6, 2),
        ],
        flags: 0,
        alias: None,
    },
    // AV_PIX_FMT_XV36BE (215)
    AVPixFmtDescriptor {
        name: "xv36be",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 8, 2, 4, 12),
            component(0, 8, 0, 4, 12),
            component(0, 8, 4, 4, 12),
            component(0, 8, 6, 4, 12),
        ],
        flags: AV_PIX_FMT_FLAG_BE,
        alias: None,
    },
    // AV_PIX_FMT_XV36LE (216)
    AVPixFmtDescriptor {
        name: "xv36le",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 8, 2, 4, 12),
            component(0, 8, 0, 4, 12),
            component(0, 8, 4, 4, 12),
            component(0, 8, 6, 4, 12),
        ],
        flags: 0,
        alias: None,
    },
    // AV_PIX_FMT_RGBF32BE (217)
    AVPixFmtDescriptor {
        name: "rgbf32be",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 12, 0, 0, 32),
            component(0, 12, 4, 0, 32),
            component(0, 12, 8, 0, 32),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_RGB | AV_PIX_FMT_FLAG_FLOAT,
        alias: None,
    },
    // AV_PIX_FMT_RGBF32LE (218)
    AVPixFmtDescriptor {
        name: "rgbf32le",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 12, 0, 0, 32),
            component(0, 12, 4, 0, 32),
            component(0, 12, 8, 0, 32),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_RGB | AV_PIX_FMT_FLAG_FLOAT,
        alias: None,
    },
    // AV_PIX_FMT_RGBAF32BE (219)
    AVPixFmtDescriptor {
        name: "rgbaf32be",
        nb_components: 4,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 16, 0, 0, 32),
            component(0, 16, 4, 0, 32),
            component(0, 16, 8, 0, 32),
            component(0, 16, 12, 0, 32),
        ],
        flags: AV_PIX_FMT_FLAG_BE
            | AV_PIX_FMT_FLAG_RGB
            | AV_PIX_FMT_FLAG_FLOAT
            | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_RGBAF32LE (220)
    AVPixFmtDescriptor {
        name: "rgbaf32le",
        nb_components: 4,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 16, 0, 0, 32),
            component(0, 16, 4, 0, 32),
            component(0, 16, 8, 0, 32),
            component(0, 16, 12, 0, 32),
        ],
        flags: AV_PIX_FMT_FLAG_RGB | AV_PIX_FMT_FLAG_FLOAT | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_P212BE (221)
    AVPixFmtDescriptor {
        name: "p212be",
        nb_components: 3,
        log2_chroma_w: 1,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 4, 12),
            component(1, 4, 0, 4, 12),
            component(1, 4, 2, 4, 12),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_BE,
        alias: None,
    },
    // AV_PIX_FMT_P212LE (222)
    AVPixFmtDescriptor {
        name: "p212le",
        nb_components: 3,
        log2_chroma_w: 1,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 4, 12),
            component(1, 4, 0, 4, 12),
            component(1, 4, 2, 4, 12),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_P412BE (223)
    AVPixFmtDescriptor {
        name: "p412be",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 4, 12),
            component(1, 4, 0, 4, 12),
            component(1, 4, 2, 4, 12),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_BE,
        alias: None,
    },
    // AV_PIX_FMT_P412LE (224)
    AVPixFmtDescriptor {
        name: "p412le",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 4, 12),
            component(1, 4, 0, 4, 12),
            component(1, 4, 2, 4, 12),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_GBRAP14BE (225)
    AVPixFmtDescriptor {
        name: "gbrap14be",
        nb_components: 4,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(2, 2, 0, 0, 14),
            component(0, 2, 0, 0, 14),
            component(1, 2, 0, 0, 14),
            component(3, 2, 0, 0, 14),
        ],
        flags: AV_PIX_FMT_FLAG_BE
            | AV_PIX_FMT_FLAG_PLANAR
            | AV_PIX_FMT_FLAG_RGB
            | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_GBRAP14LE (226)
    AVPixFmtDescriptor {
        name: "gbrap14le",
        nb_components: 4,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(2, 2, 0, 0, 14),
            component(0, 2, 0, 0, 14),
            component(1, 2, 0, 0, 14),
            component(3, 2, 0, 0, 14),
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_RGB | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_D3D12 (227)
    AVPixFmtDescriptor {
        name: "d3d12",
        nb_components: 0,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_HWACCEL,
        alias: None,
    },
    // AV_PIX_FMT_AYUV (228)
    AVPixFmtDescriptor {
        name: "ayuv",
        nb_components: 4,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 4, 1, 0, 8),
            component(0, 4, 2, 0, 8),
            component(0, 4, 3, 0, 8),
            component(0, 4, 0, 0, 8),
        ],
        flags: AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_UYVA (229)
    AVPixFmtDescriptor {
        name: "uyva",
        nb_components: 4,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 4, 1, 0, 8),
            component(0, 4, 0, 0, 8),
            component(0, 4, 2, 0, 8),
            component(0, 4, 3, 0, 8),
        ],
        flags: AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_VYU444 (230)
    AVPixFmtDescriptor {
        name: "vyu444",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 3, 1, 0, 8),
            component(0, 3, 2, 0, 8),
            component(0, 3, 0, 0, 8),
            EMPTY_COMPONENT,
        ],
        flags: 0,
        alias: None,
    },
    // AV_PIX_FMT_V30XBE (231)
    AVPixFmtDescriptor {
        name: "v30xbe",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 32, 12, 0, 10),
            component(0, 32, 2, 0, 10),
            component(0, 32, 22, 0, 10),
            component(0, 32, 0, 0, 2),
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_BITSTREAM,
        alias: None,
    },
    // AV_PIX_FMT_V30XLE (232)
    AVPixFmtDescriptor {
        name: "v30xle",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 4, 1, 4, 10),
            component(0, 4, 0, 2, 10),
            component(0, 4, 2, 6, 10),
            component(0, 4, 0, 0, 2),
        ],
        flags: 0,
        alias: None,
    },
    // AV_PIX_FMT_RGBF16BE (233)
    AVPixFmtDescriptor {
        name: "rgbf16be",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 6, 0, 0, 16),
            component(0, 6, 2, 0, 16),
            component(0, 6, 4, 0, 16),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_RGB | AV_PIX_FMT_FLAG_FLOAT,
        alias: None,
    },
    // AV_PIX_FMT_RGBF16LE (234)
    AVPixFmtDescriptor {
        name: "rgbf16le",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 6, 0, 0, 16),
            component(0, 6, 2, 0, 16),
            component(0, 6, 4, 0, 16),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_RGB | AV_PIX_FMT_FLAG_FLOAT,
        alias: None,
    },
    // AV_PIX_FMT_RGBA128BE (235)
    AVPixFmtDescriptor {
        name: "rgba128be",
        nb_components: 4,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 16, 0, 0, 32),
            component(0, 16, 4, 0, 32),
            component(0, 16, 8, 0, 32),
            component(0, 16, 12, 0, 32),
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_RGB | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_RGBA128LE (236)
    AVPixFmtDescriptor {
        name: "rgba128le",
        nb_components: 4,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 16, 0, 0, 32),
            component(0, 16, 4, 0, 32),
            component(0, 16, 8, 0, 32),
            component(0, 16, 12, 0, 32),
        ],
        flags: AV_PIX_FMT_FLAG_RGB | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_RGB96BE (237)
    AVPixFmtDescriptor {
        name: "rgb96be",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 12, 0, 0, 32),
            component(0, 12, 4, 0, 32),
            component(0, 12, 8, 0, 32),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_RGB,
        alias: None,
    },
    // AV_PIX_FMT_RGB96LE (238)
    AVPixFmtDescriptor {
        name: "rgb96le",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 12, 0, 0, 32),
            component(0, 12, 4, 0, 32),
            component(0, 12, 8, 0, 32),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_RGB,
        alias: None,
    },
    // AV_PIX_FMT_Y216BE (239)
    AVPixFmtDescriptor {
        name: "y216be",
        nb_components: 3,
        log2_chroma_w: 1,
        log2_chroma_h: 0,
        comp: [
            component(0, 4, 0, 0, 16),
            component(0, 8, 2, 0, 16),
            component(0, 8, 6, 0, 16),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE,
        alias: None,
    },
    // AV_PIX_FMT_Y216LE (240)
    AVPixFmtDescriptor {
        name: "y216le",
        nb_components: 3,
        log2_chroma_w: 1,
        log2_chroma_h: 0,
        comp: [
            component(0, 4, 0, 0, 16),
            component(0, 8, 2, 0, 16),
            component(0, 8, 6, 0, 16),
            EMPTY_COMPONENT,
        ],
        flags: 0,
        alias: None,
    },
    // AV_PIX_FMT_XV48BE (241)
    AVPixFmtDescriptor {
        name: "xv48be",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 8, 2, 0, 16),
            component(0, 8, 0, 0, 16),
            component(0, 8, 4, 0, 16),
            component(0, 8, 6, 0, 16),
        ],
        flags: AV_PIX_FMT_FLAG_BE,
        alias: None,
    },
    // AV_PIX_FMT_XV48LE (242)
    AVPixFmtDescriptor {
        name: "xv48le",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 8, 2, 0, 16),
            component(0, 8, 0, 0, 16),
            component(0, 8, 4, 0, 16),
            component(0, 8, 6, 0, 16),
        ],
        flags: 0,
        alias: None,
    },
    // AV_PIX_FMT_GBRPF16BE (243)
    AVPixFmtDescriptor {
        name: "gbrpf16be",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(2, 2, 0, 0, 16),
            component(0, 2, 0, 0, 16),
            component(1, 2, 0, 0, 16),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE
            | AV_PIX_FMT_FLAG_PLANAR
            | AV_PIX_FMT_FLAG_RGB
            | AV_PIX_FMT_FLAG_FLOAT,
        alias: None,
    },
    // AV_PIX_FMT_GBRPF16LE (244)
    AVPixFmtDescriptor {
        name: "gbrpf16le",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(2, 2, 0, 0, 16),
            component(0, 2, 0, 0, 16),
            component(1, 2, 0, 0, 16),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_FLOAT | AV_PIX_FMT_FLAG_RGB,
        alias: None,
    },
    // AV_PIX_FMT_GBRAPF16BE (245)
    AVPixFmtDescriptor {
        name: "gbrapf16be",
        nb_components: 4,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(2, 2, 0, 0, 16),
            component(0, 2, 0, 0, 16),
            component(1, 2, 0, 0, 16),
            component(3, 2, 0, 0, 16),
        ],
        flags: AV_PIX_FMT_FLAG_BE
            | AV_PIX_FMT_FLAG_PLANAR
            | AV_PIX_FMT_FLAG_ALPHA
            | AV_PIX_FMT_FLAG_RGB
            | AV_PIX_FMT_FLAG_FLOAT,
        alias: None,
    },
    // AV_PIX_FMT_GBRAPF16LE (246)
    AVPixFmtDescriptor {
        name: "gbrapf16le",
        nb_components: 4,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(2, 2, 0, 0, 16),
            component(0, 2, 0, 0, 16),
            component(1, 2, 0, 0, 16),
            component(3, 2, 0, 0, 16),
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR
            | AV_PIX_FMT_FLAG_ALPHA
            | AV_PIX_FMT_FLAG_RGB
            | AV_PIX_FMT_FLAG_FLOAT,
        alias: None,
    },
    // AV_PIX_FMT_GRAYF16BE (247)
    AVPixFmtDescriptor {
        name: "grayf16be",
        nb_components: 1,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 16),
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_FLOAT,
        alias: None,
    },
    // AV_PIX_FMT_GRAYF16LE (248)
    AVPixFmtDescriptor {
        name: "grayf16le",
        nb_components: 1,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 0, 16),
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_FLOAT,
        alias: None,
    },
    // AV_PIX_FMT_AMF_SURFACE (249)
    AVPixFmtDescriptor {
        name: "amf",
        nb_components: 0,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_HWACCEL,
        alias: None,
    },
    // AV_PIX_FMT_GRAY32BE (250)
    AVPixFmtDescriptor {
        name: "gray32be",
        nb_components: 1,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 4, 0, 0, 32),
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE,
        alias: Some("y32be"),
    },
    // AV_PIX_FMT_GRAY32LE (251)
    AVPixFmtDescriptor {
        name: "gray32le",
        nb_components: 1,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 4, 0, 0, 32),
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
        ],
        flags: 0,
        alias: Some("y32le"),
    },
    // AV_PIX_FMT_YAF32BE (252)
    AVPixFmtDescriptor {
        name: "yaf32be",
        nb_components: 2,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 8, 0, 0, 32),
            component(0, 8, 4, 0, 32),
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_FLOAT | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_YAF32LE (253)
    AVPixFmtDescriptor {
        name: "yaf32le",
        nb_components: 2,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 8, 0, 0, 32),
            component(0, 8, 4, 0, 32),
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_FLOAT | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_YAF16BE (254)
    AVPixFmtDescriptor {
        name: "yaf16be",
        nb_components: 2,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 4, 0, 0, 16),
            component(0, 4, 2, 0, 16),
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_FLOAT | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_YAF16LE (255)
    AVPixFmtDescriptor {
        name: "yaf16le",
        nb_components: 2,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 4, 0, 0, 16),
            component(0, 4, 2, 0, 16),
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_FLOAT | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_GBRAP32BE (256)
    AVPixFmtDescriptor {
        name: "gbrap32be",
        nb_components: 4,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(2, 4, 0, 0, 32),
            component(0, 4, 0, 0, 32),
            component(1, 4, 0, 0, 32),
            component(3, 4, 0, 0, 32),
        ],
        flags: AV_PIX_FMT_FLAG_BE
            | AV_PIX_FMT_FLAG_PLANAR
            | AV_PIX_FMT_FLAG_RGB
            | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_GBRAP32LE (257)
    AVPixFmtDescriptor {
        name: "gbrap32le",
        nb_components: 4,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(2, 4, 0, 0, 32),
            component(0, 4, 0, 0, 32),
            component(1, 4, 0, 0, 32),
            component(3, 4, 0, 0, 32),
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_RGB | AV_PIX_FMT_FLAG_ALPHA,
        alias: None,
    },
    // AV_PIX_FMT_YUV444P10MSBBE (258)
    AVPixFmtDescriptor {
        name: "yuv444p10msbbe",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 6, 10),
            component(1, 2, 0, 6, 10),
            component(2, 2, 0, 6, 10),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_YUV444P10MSBLE (259)
    AVPixFmtDescriptor {
        name: "yuv444p10msble",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 6, 10),
            component(1, 2, 0, 6, 10),
            component(2, 2, 0, 6, 10),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_YUV444P12MSBBE (260)
    AVPixFmtDescriptor {
        name: "yuv444p12msbbe",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 4, 12),
            component(1, 2, 0, 4, 12),
            component(2, 2, 0, 4, 12),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_YUV444P12MSBLE (261)
    AVPixFmtDescriptor {
        name: "yuv444p12msble",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 4, 12),
            component(1, 2, 0, 4, 12),
            component(2, 2, 0, 4, 12),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR,
        alias: None,
    },
    // AV_PIX_FMT_GBRP10MSBBE (262)
    AVPixFmtDescriptor {
        name: "gbrp10msbbe",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(2, 2, 0, 6, 10),
            component(0, 2, 0, 6, 10),
            component(1, 2, 0, 6, 10),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_RGB,
        alias: None,
    },
    // AV_PIX_FMT_GBRP10MSBLE (263)
    AVPixFmtDescriptor {
        name: "gbrp10msble",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(2, 2, 0, 6, 10),
            component(0, 2, 0, 6, 10),
            component(1, 2, 0, 6, 10),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_RGB,
        alias: None,
    },
    // AV_PIX_FMT_GBRP12MSBBE (264)
    AVPixFmtDescriptor {
        name: "gbrp12msbbe",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(2, 2, 0, 4, 12),
            component(0, 2, 0, 4, 12),
            component(1, 2, 0, 4, 12),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_RGB,
        alias: None,
    },
    // AV_PIX_FMT_GBRP12MSBLE (265)
    AVPixFmtDescriptor {
        name: "gbrp12msble",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(2, 2, 0, 4, 12),
            component(0, 2, 0, 4, 12),
            component(1, 2, 0, 4, 12),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_RGB,
        alias: None,
    },
    // AV_PIX_FMT_OHCODEC (266)
    AVPixFmtDescriptor {
        name: "ohcodec",
        nb_components: 0,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_HWACCEL,
        alias: None,
    },
    // AV_PIX_FMT_CUARRAY (267)
    AVPixFmtDescriptor {
        name: "cuarray",
        nb_components: 0,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_HWACCEL,
        alias: None,
    },
    // AV_PIX_FMT_XYZP12LE (268)
    AVPixFmtDescriptor {
        name: "xyzp12le",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 4, 12),
            component(1, 2, 0, 4, 12),
            component(2, 2, 0, 4, 12),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_XYZ,
        alias: None,
    },
    // AV_PIX_FMT_XYZP12BE (269)
    AVPixFmtDescriptor {
        name: "xyzp12be",
        nb_components: 3,
        log2_chroma_w: 0,
        log2_chroma_h: 0,
        comp: [
            component(0, 2, 0, 4, 12),
            component(1, 2, 0, 4, 12),
            component(2, 2, 0, 4, 12),
            EMPTY_COMPONENT,
        ],
        flags: AV_PIX_FMT_FLAG_PLANAR | AV_PIX_FMT_FLAG_XYZ | AV_PIX_FMT_FLAG_BE,
        alias: None,
    },
];

/// The first format with `name`, or `AV_PIX_FMT_NONE`.
fn get_pix_fmt_internal(name: &[u8]) -> i32 {
    for (index, descriptor) in AV_PIX_FMT_DESCRIPTORS.iter().enumerate() {
        if descriptor.name.as_bytes() == name
            || descriptor
                .alias
                .is_some_and(|alias| av_match_name(name, alias.as_bytes()))
        {
            return index as i32;
        }
    }
    AV_PIX_FMT_NONE
}

/// `av_get_pix_fmt_name()`: the descriptor name, or `None` when the format
/// has no descriptor.
#[must_use]
pub fn av_get_pix_fmt_name(pix_fmt: i32) -> Option<&'static str> {
    av_pix_fmt_desc_get(pix_fmt).map(|descriptor| descriptor.name)
}

/// `av_get_pix_fmt()`: look a format up by name, alias or endian suffix.
///
/// `rgb32` and `bgr32` are remapped to their endian-specific names first, and
/// a failed lookup is retried with `le` appended, as in the original.
#[must_use]
pub fn av_get_pix_fmt(name: &[u8]) -> i32 {
    let name = cstr(name);
    let name = match name {
        b"rgb32" => b"bgra".as_slice(),
        b"bgr32" => b"rgba".as_slice(),
        _ => name,
    };
    let pix_fmt = get_pix_fmt_internal(name);
    if pix_fmt != AV_PIX_FMT_NONE {
        return pix_fmt;
    }

    let mut suffixed = name.to_vec();
    suffixed.extend_from_slice(b"le");
    suffixed.truncate(31);
    get_pix_fmt_internal(&suffixed)
}

/// `av_pix_fmt_desc_get()`: the descriptor of a format, if it is in range.
#[must_use]
pub fn av_pix_fmt_desc_get(pix_fmt: i32) -> Option<&'static AVPixFmtDescriptor> {
    if !(0..AV_PIX_FMT_NB).contains(&pix_fmt) {
        return None;
    }
    AV_PIX_FMT_DESCRIPTORS.get(pix_fmt as usize)
}

/// The index of a descriptor taken from [`AV_PIX_FMT_DESCRIPTORS`].
fn descriptor_index(descriptor: &AVPixFmtDescriptor) -> Option<usize> {
    AV_PIX_FMT_DESCRIPTORS
        .iter()
        .position(|candidate| core::ptr::eq(candidate, descriptor))
}

/// `av_pix_fmt_desc_next()`: the descriptor after `prev`, starting at the
/// first one when `prev` is `None`.
#[must_use]
pub fn av_pix_fmt_desc_next(
    prev: Option<&AVPixFmtDescriptor>,
) -> Option<&'static AVPixFmtDescriptor> {
    match prev {
        None => AV_PIX_FMT_DESCRIPTORS.first(),
        Some(prev) => {
            let index = descriptor_index(prev)?;
            AV_PIX_FMT_DESCRIPTORS.get(index + 1)
        }
    }
}

/// `av_pix_fmt_desc_get_id()`: the format id of a descriptor.
#[must_use]
pub fn av_pix_fmt_desc_get_id(descriptor: &AVPixFmtDescriptor) -> i32 {
    descriptor_index(descriptor).map_or(AV_PIX_FMT_NONE, |index| index as i32)
}

/// `av_get_bits_per_pixel()`: the average bits per pixel.
#[must_use]
pub fn av_get_bits_per_pixel(pixdesc: &AVPixFmtDescriptor) -> i32 {
    let log2_pixels = i32::from(pixdesc.log2_chroma_w) + i32::from(pixdesc.log2_chroma_h);
    let mut bits = 0;
    for (component, comp) in pixdesc
        .comp
        .iter()
        .take(usize::from(pixdesc.nb_components))
        .enumerate()
    {
        let shift = if component == 1 || component == 2 {
            0
        } else {
            log2_pixels
        };
        bits += comp.depth << shift;
    }
    bits >> log2_pixels
}

/// `av_get_padded_bits_per_pixel()`: bits per pixel including padding.
#[must_use]
pub fn av_get_padded_bits_per_pixel(pixdesc: &AVPixFmtDescriptor) -> i32 {
    let log2_pixels = i32::from(pixdesc.log2_chroma_w) + i32::from(pixdesc.log2_chroma_h);
    let mut steps = [0i32; 4];
    for (component, comp) in pixdesc
        .comp
        .iter()
        .take(usize::from(pixdesc.nb_components))
        .enumerate()
    {
        let shift = if component == 1 || component == 2 {
            0
        } else {
            log2_pixels
        };
        if let Some(step) = steps.get_mut(comp.plane as usize) {
            *step = comp.step << shift;
        }
    }
    let mut bits: i32 = steps.iter().sum();
    if pixdesc.flags & AV_PIX_FMT_FLAG_BITSTREAM == 0 {
        bits *= 8;
    }
    bits >> log2_pixels
}

/// Copy `text` with `snprintf(buf, buf.len(), ...)` truncation: at most
/// `buf.len() - 1` bytes followed by a NUL, leaving the rest untouched.
fn write_truncated(buf: &mut [u8], text: &str) {
    if buf.is_empty() {
        return;
    }
    let bytes = text.as_bytes();
    let length = bytes.len().min(buf.len() - 1);
    buf[..length].copy_from_slice(&bytes[..length]);
    buf[length] = 0;
}

/// `av_get_pix_fmt_string()`: write the header for a negative format or one
/// `name nb_components nb_bits` row for a valid format.
///
/// The returned slice is the NUL-terminated contents of `buf`. Formats at or
/// beyond `AV_PIX_FMT_NB` leave the buffer untouched instead of indexing past
/// the descriptor table as the original does.
pub fn av_get_pix_fmt_string(buf: &mut [u8], pix_fmt: i32) -> &[u8] {
    if pix_fmt < 0 {
        write_truncated(buf, "name nb_components nb_bits");
    } else if pix_fmt < AV_PIX_FMT_NB {
        let descriptor = &AV_PIX_FMT_DESCRIPTORS[pix_fmt as usize];
        write_truncated(
            buf,
            &format!(
                "{:<11} {:>7} {:>10}",
                descriptor.name,
                descriptor.nb_components,
                av_get_bits_per_pixel(descriptor)
            ),
        );
    }
    cstr(buf)
}

/// `av_pix_fmt_get_chroma_sub_sample()`: the horizontal and vertical chroma
/// subsampling shifts.
pub fn av_pix_fmt_get_chroma_sub_sample(pix_fmt: i32) -> Result<(i32, i32), i32> {
    let descriptor = av_pix_fmt_desc_get(pix_fmt).ok_or(AVERROR_ENOSYS)?;
    Ok((
        i32::from(descriptor.log2_chroma_w),
        i32::from(descriptor.log2_chroma_h),
    ))
}

/// `av_pix_fmt_count_planes()`: the number of planes the format uses.
pub fn av_pix_fmt_count_planes(pix_fmt: i32) -> Result<i32, i32> {
    let descriptor = av_pix_fmt_desc_get(pix_fmt).ok_or(AVERROR_EINVAL)?;
    let mut planes = [false; 4];
    for comp in descriptor
        .comp
        .iter()
        .take(usize::from(descriptor.nb_components))
    {
        if let Some(plane) = planes.get_mut(comp.plane as usize) {
            *plane = true;
        }
    }
    Ok(planes.iter().filter(|&&used| used).count() as i32)
}

/// `av_pix_fmt_swap_endianness()`: the same format with the opposite byte
/// order, or `AV_PIX_FMT_NONE` when the name has no `be`/`le` suffix.
#[must_use]
pub fn av_pix_fmt_swap_endianness(pix_fmt: i32) -> i32 {
    let Some(descriptor) = av_pix_fmt_desc_get(pix_fmt) else {
        return AV_PIX_FMT_NONE;
    };
    let name = descriptor.name.as_bytes();
    let length = name.len().min(15);
    if length < 2 {
        return AV_PIX_FMT_NONE;
    }
    let mut copied = [0u8; 16];
    copied[..length].copy_from_slice(&name[..length]);
    if &copied[length - 2..length] != b"be" && &copied[length - 2..length] != b"le" {
        return AV_PIX_FMT_NONE;
    }
    copied[length - 2] ^= b'b' ^ b'l';
    get_pix_fmt_internal(&copied[..length])
}

fn pixdesc_has_alpha(desc: &AVPixFmtDescriptor) -> bool {
    desc.flags & AV_PIX_FMT_FLAG_ALPHA != 0
}

fn get_color_type(desc: &AVPixFmtDescriptor) -> i32 {
    if desc.flags & AV_PIX_FMT_FLAG_PAL != 0 {
        return FF_COLOR_RGB;
    }
    if desc.nb_components == 1 || desc.nb_components == 2 {
        return FF_COLOR_GRAY;
    }
    if desc.name.starts_with("yuvj") {
        return FF_COLOR_YUV_JPEG;
    }
    if desc.flags & AV_PIX_FMT_FLAG_RGB != 0 {
        return FF_COLOR_RGB;
    }
    if desc.flags & AV_PIX_FMT_FLAG_XYZ != 0 {
        return FF_COLOR_XYZ;
    }
    if desc.nb_components == 0 {
        return FF_COLOR_NA;
    }
    FF_COLOR_YUV
}

/// The score and loss calculation behind [`av_get_pix_fmt_loss`] and
/// [`av_find_best_pix_fmt_of_2`].
///
/// Negative returns are the original's literal error codes: `-1` for the same
/// hardware format, `-2` for a hardware conversion, `-3` for a descriptor with
/// no components and `-4` for an unknown format.
fn get_pix_fmt_score(dst_pix_fmt: i32, src_pix_fmt: i32, loss: &mut i32, consider: i32) -> i32 {
    let Some(src_desc) = av_pix_fmt_desc_get(src_pix_fmt) else {
        return -4;
    };
    let Some(dst_desc) = av_pix_fmt_desc_get(dst_pix_fmt) else {
        return -4;
    };

    if src_desc.flags & AV_PIX_FMT_FLAG_HWACCEL != 0
        || dst_desc.flags & AV_PIX_FMT_FLAG_HWACCEL != 0
    {
        return if dst_pix_fmt == src_pix_fmt { -1 } else { -2 };
    }

    *loss = 0;
    if dst_pix_fmt == src_pix_fmt {
        return i32::MAX;
    }
    if src_desc.nb_components == 0 || dst_desc.nb_components == 0 {
        return -3;
    }

    let src_color = get_color_type(src_desc);
    let dst_color = get_color_type(dst_desc);
    let nb_components = if dst_pix_fmt == AV_PIX_FMT_PAL8 {
        i32::from(src_desc.nb_components.min(4))
    } else {
        i32::from(src_desc.nb_components.min(dst_desc.nb_components))
    };
    let mut score = i32::MAX - 1;

    for component in 0..nb_components as usize {
        let depth_minus1 = if dst_pix_fmt == AV_PIX_FMT_PAL8 {
            7 / nb_components
        } else {
            dst_desc.comp[component].depth - 1
        };
        let depth_delta = src_desc.comp[component].depth - 1 - depth_minus1;
        if depth_delta > 0 && consider & FF_LOSS_DEPTH != 0 {
            *loss |= FF_LOSS_DEPTH;
            score -= 65536 >> depth_minus1;
        } else if depth_delta < 0 && consider & FF_LOSS_EXCESS_DEPTH != 0 {
            *loss |= FF_LOSS_EXCESS_DEPTH;
            score += depth_delta;
        }
    }

    if consider & FF_LOSS_RESOLUTION != 0 {
        if dst_desc.log2_chroma_w > src_desc.log2_chroma_w {
            *loss |= FF_LOSS_RESOLUTION;
            score -= 256 << dst_desc.log2_chroma_w;
        }
        if dst_desc.log2_chroma_h > src_desc.log2_chroma_h {
            *loss |= FF_LOSS_RESOLUTION;
            score -= 256 << dst_desc.log2_chroma_h;
        }
        // Don't favor 422 over 420 if downsampling is needed, because 420 has
        // much better support on the decoder side.
        if dst_desc.log2_chroma_w == 1
            && src_desc.log2_chroma_w == 0
            && dst_desc.log2_chroma_h == 1
            && src_desc.log2_chroma_h == 0
        {
            score += 512;
        }
    }

    if consider & FF_LOSS_EXCESS_RESOLUTION != 0 {
        if dst_desc.log2_chroma_w < src_desc.log2_chroma_w {
            *loss |= FF_LOSS_EXCESS_RESOLUTION;
            score -= 1 << (src_desc.log2_chroma_w - dst_desc.log2_chroma_w);
        }
        if dst_desc.log2_chroma_h < src_desc.log2_chroma_h {
            *loss |= FF_LOSS_EXCESS_RESOLUTION;
            score -= 1 << (src_desc.log2_chroma_h - dst_desc.log2_chroma_h);
        }
        // Don't favour 411 over 420, because 420 has much better support on
        // the decoder side.
        if dst_desc.log2_chroma_w == 1
            && src_desc.log2_chroma_w == 2
            && dst_desc.log2_chroma_h == 1
            && src_desc.log2_chroma_h == 2
        {
            score += 4;
        }
    }

    if consider & FF_LOSS_COLORSPACE != 0 {
        match dst_color {
            FF_COLOR_RGB => {
                if src_color != FF_COLOR_RGB && src_color != FF_COLOR_GRAY {
                    *loss |= FF_LOSS_COLORSPACE;
                }
            }
            FF_COLOR_GRAY => {
                if src_color != FF_COLOR_GRAY {
                    *loss |= FF_LOSS_COLORSPACE;
                }
            }
            FF_COLOR_YUV => {
                if src_color != FF_COLOR_YUV {
                    *loss |= FF_LOSS_COLORSPACE;
                }
            }
            FF_COLOR_YUV_JPEG => {
                if src_color != FF_COLOR_YUV_JPEG
                    && src_color != FF_COLOR_YUV
                    && src_color != FF_COLOR_GRAY
                {
                    *loss |= FF_LOSS_COLORSPACE;
                }
            }
            _ => {
                if src_color != dst_color {
                    *loss |= FF_LOSS_COLORSPACE;
                }
            }
        }
    }
    if *loss & FF_LOSS_COLORSPACE != 0 {
        let depth = (dst_desc.comp[0].depth - 1).min(src_desc.comp[0].depth - 1);
        score -= (nb_components * 65536) >> depth;
    }

    if dst_color == FF_COLOR_GRAY && src_color != FF_COLOR_GRAY && consider & FF_LOSS_CHROMA != 0 {
        *loss |= FF_LOSS_CHROMA;
        score -= 2 * 65536;
    }
    if !pixdesc_has_alpha(dst_desc) && pixdesc_has_alpha(src_desc) && consider & FF_LOSS_ALPHA != 0
    {
        *loss |= FF_LOSS_ALPHA;
        score -= 65536;
    }
    if dst_pix_fmt == AV_PIX_FMT_PAL8
        && consider & FF_LOSS_COLORQUANT != 0
        && (src_pix_fmt != AV_PIX_FMT_PAL8
            && (src_color != FF_COLOR_GRAY
                || (pixdesc_has_alpha(src_desc) && consider & FF_LOSS_ALPHA != 0)))
    {
        *loss |= FF_LOSS_COLORQUANT;
        score -= 65536;
    }

    score
}

/// `av_get_pix_fmt_loss()`: the losses that occur when converting from
/// `src_pix_fmt` to `dst_pix_fmt`.
#[must_use]
pub fn av_get_pix_fmt_loss(dst_pix_fmt: i32, src_pix_fmt: i32, has_alpha: i32) -> i32 {
    let mut loss = 0;
    let consider = if has_alpha != 0 { !0 } else { !FF_LOSS_ALPHA };
    let score = get_pix_fmt_score(dst_pix_fmt, src_pix_fmt, &mut loss, consider);
    if score < 0 { score } else { loss }
}

/// `av_find_best_pix_fmt_of_2()`: choose the better of two destination
/// formats for `src_pix_fmt`.
///
/// When `loss` is provided, its incoming value is the loss mask the original
/// uses during scoring and its outgoing value is the loss of the chosen
/// format.
#[must_use]
pub fn av_find_best_pix_fmt_of_2(
    dst_pix_fmt1: i32,
    dst_pix_fmt2: i32,
    src_pix_fmt: i32,
    has_alpha: i32,
    mut loss: Option<&mut i32>,
) -> i32 {
    let dst_pix_fmt = match (
        av_pix_fmt_desc_get(dst_pix_fmt1),
        av_pix_fmt_desc_get(dst_pix_fmt2),
    ) {
        (None, _) => dst_pix_fmt2,
        (_, None) => dst_pix_fmt1,
        (Some(desc1), Some(desc2)) => {
            let mut loss_mask = loss.as_deref().map_or(!0, |value| !*value);
            if has_alpha == 0 {
                loss_mask &= !FF_LOSS_ALPHA;
            }
            let mut loss1 = 0;
            let mut loss2 = 0;
            let score1 = get_pix_fmt_score(dst_pix_fmt1, src_pix_fmt, &mut loss1, loss_mask);
            let score2 = get_pix_fmt_score(dst_pix_fmt2, src_pix_fmt, &mut loss2, loss_mask);

            if score1 == score2 {
                let padded1 = av_get_padded_bits_per_pixel(desc1);
                let padded2 = av_get_padded_bits_per_pixel(desc2);
                if padded2 != padded1 {
                    if padded2 < padded1 {
                        dst_pix_fmt2
                    } else {
                        dst_pix_fmt1
                    }
                } else if desc2.nb_components < desc1.nb_components {
                    dst_pix_fmt2
                } else {
                    dst_pix_fmt1
                }
            } else if score1 < score2 {
                dst_pix_fmt2
            } else {
                dst_pix_fmt1
            }
        }
    };

    if let Some(loss) = loss.as_mut() {
        **loss = av_get_pix_fmt_loss(dst_pix_fmt, src_pix_fmt, has_alpha);
    }
    dst_pix_fmt
}

/// An element type accepted by [`av_read_image_line2`] and
/// [`av_write_image_line2`].
///
/// The original selects the element size with an integer argument; the Rust
/// API selects it with the type of the slice instead.
pub trait ImageLineElement: Copy {
    /// Store one component value in this element type.
    fn from_component(value: u32) -> Self;
    /// Read the component value back out of this element.
    fn into_component(self) -> u32;
}

impl ImageLineElement for u16 {
    fn from_component(value: u32) -> Self {
        value as Self
    }

    fn into_component(self) -> u32 {
        u32::from(self)
    }
}

impl ImageLineElement for u32 {
    fn from_component(value: u32) -> Self {
        value
    }

    fn into_component(self) -> u32 {
        self
    }
}

/// The component selected by `c`.
///
/// The original indexes the four-element `comp` array without consulting
/// `nb_components`, so the fourth slot is reachable for formats such as
/// `xv30be` whose table entry has four components but reports three. Only
/// indices into that array are accepted here.
fn image_line_component(desc: &AVPixFmtDescriptor, c: i32) -> Result<AVComponentDescriptor, i32> {
    if !(0..desc.comp.len() as i32).contains(&c) {
        return Err(AVERROR_EINVAL);
    }
    Ok(desc.comp[c as usize])
}

/// The byte offset of row `y` within a plane.
fn image_line_row_start(y: i32, linesize: i32) -> Result<usize, i32> {
    if y < 0 || linesize < 0 {
        return Err(AVERROR_EINVAL);
    }
    usize::try_from(i64::from(y) * i64::from(linesize)).map_err(|_| AVERROR_EINVAL)
}

/// `data[1][4 * value + component]`, the palette lookup of the original.
fn image_line_palette(data: &[&[u8]], value: u32, component: i32) -> Result<u32, i32> {
    let palette = data.get(1).ok_or(AVERROR_EINVAL)?;
    let index = (value as usize)
        .checked_mul(4)
        .and_then(|base| base.checked_add(component as usize))
        .ok_or(AVERROR_EINVAL)?;
    palette
        .get(index)
        .map(|&byte| u32::from(byte))
        .ok_or(AVERROR_EINVAL)
}

/// Read one of the original's 8-, 16- or 32-bit elements from a row.
fn read_image_line_element(
    row: &[u8],
    index: usize,
    width: usize,
    big_endian: bool,
) -> Result<u32, i32> {
    let end = index.checked_add(width).ok_or(AVERROR_EINVAL)?;
    let bytes = row.get(index..end).ok_or(AVERROR_EINVAL)?;
    match width {
        1 => Ok(u32::from(bytes[0])),
        2 => {
            let value = [bytes[0], bytes[1]];
            Ok(u32::from(if big_endian {
                u16::from_be_bytes(value)
            } else {
                u16::from_le_bytes(value)
            }))
        }
        4 => {
            let value = [bytes[0], bytes[1], bytes[2], bytes[3]];
            Ok(if big_endian {
                u32::from_be_bytes(value)
            } else {
                u32::from_le_bytes(value)
            })
        }
        _ => Err(AVERROR_EINVAL),
    }
}

/// `av_read_image_line2()`: read `w` components of channel `c` starting at
/// `x`,`y` from image planes.
///
/// `dst` must hold at least `w` elements and `linesize` and `data` must have
/// entries for the component's plane. `read_pal_component` indexes the palette
/// in `data[1]` by the component value, as the original does. Out-of-bounds
/// reads return `AVERROR(EINVAL)` instead of accessing memory outside the
/// slices.
#[allow(clippy::too_many_arguments)]
pub fn av_read_image_line2<T: ImageLineElement>(
    dst: &mut [T],
    data: &[&[u8]],
    linesize: &[i32],
    desc: &AVPixFmtDescriptor,
    x: i32,
    y: i32,
    c: i32,
    w: i32,
    read_pal_component: bool,
) -> Result<(), i32> {
    if w < 0 || x < 0 || y < 0 {
        return Err(AVERROR_EINVAL);
    }
    let count = w as usize;
    if dst.len() < count {
        return Err(AVERROR_EINVAL);
    }
    let comp = image_line_component(desc, c)?;
    if comp.depth == 0 {
        return Ok(());
    }
    if !(1..=32).contains(&comp.depth) || comp.step <= 0 || comp.offset < 0 || comp.shift < 0 {
        return Err(AVERROR_EINVAL);
    }
    let plane = usize::try_from(comp.plane).map_err(|_| AVERROR_EINVAL)?;
    let plane_data = *data.get(plane).ok_or(AVERROR_EINVAL)?;
    let line_size = *linesize.get(plane).ok_or(AVERROR_EINVAL)?;
    let row_start = image_line_row_start(y, line_size)?;
    let row = plane_data.get(row_start..).ok_or(AVERROR_EINVAL)?;
    let mask = if comp.depth == 32 {
        u32::MAX
    } else {
        (1u32 << comp.depth) - 1
    };

    if desc.flags & AV_PIX_FMT_FLAG_BITSTREAM != 0 {
        if comp.step > 8 {
            if comp.offset >= 32 {
                return Err(AVERROR_EINVAL);
            }
            let bytes = count.checked_mul(4).ok_or(AVERROR_EINVAL)?;
            let row = row.get(..bytes).ok_or(AVERROR_EINVAL)?;
            for (index, out) in dst.iter_mut().take(count).enumerate() {
                let start = index * 4;
                let value = u32::from_be_bytes([
                    row[start],
                    row[start + 1],
                    row[start + 2],
                    row[start + 3],
                ]);
                let mut value = (value >> comp.offset) & mask;
                if read_pal_component {
                    value = image_line_palette(data, value, c)?;
                }
                *out = T::from_component(value);
            }
        } else {
            if comp.depth > 8 {
                return Err(AVERROR_EINVAL);
            }
            let skip = i64::from(x) * i64::from(comp.step) + i64::from(comp.offset);
            let mut byte_index = skip >> 3;
            let mut shift = 8 - comp.depth - ((skip & 7) as i32);
            for out in dst.iter_mut().take(count) {
                if !(0..=7).contains(&shift) {
                    return Err(AVERROR_EINVAL);
                }
                let index = usize::try_from(byte_index).map_err(|_| AVERROR_EINVAL)?;
                let byte = *row.get(index).ok_or(AVERROR_EINVAL)?;
                let mut value = (u32::from(byte) >> shift) & mask;
                if read_pal_component {
                    value = image_line_palette(data, value, c)?;
                }
                *out = T::from_component(value);
                shift -= comp.step;
                byte_index -= i64::from(shift >> 3);
                shift &= 7;
            }
        }
    } else {
        let shift = comp.shift;
        if shift >= 32 {
            return Err(AVERROR_EINVAL);
        }
        let is_8bit = shift + comp.depth <= 8;
        let is_16bit = shift + comp.depth <= 16;
        let width = if is_8bit {
            1
        } else if is_16bit {
            2
        } else {
            4
        };
        let big_endian = desc.flags & AV_PIX_FMT_FLAG_BE != 0;
        let mut byte_index = i64::from(x) * i64::from(comp.step) + i64::from(comp.offset);
        if is_8bit && big_endian {
            byte_index += 1;
        }
        for out in dst.iter_mut().take(count) {
            let index = usize::try_from(byte_index).map_err(|_| AVERROR_EINVAL)?;
            let raw = read_image_line_element(row, index, width, big_endian)?;
            let mut value = (raw >> shift) & mask;
            if read_pal_component {
                value = image_line_palette(data, value, c)?;
            }
            *out = T::from_component(value);
            byte_index += i64::from(comp.step);
        }
    }
    Ok(())
}

/// `av_read_image_line()`: the 16-bit-element form of
/// [`av_read_image_line2`].
#[allow(clippy::too_many_arguments)]
pub fn av_read_image_line(
    dst: &mut [u16],
    data: &[&[u8]],
    linesize: &[i32],
    desc: &AVPixFmtDescriptor,
    x: i32,
    y: i32,
    c: i32,
    w: i32,
    read_pal_component: bool,
) -> Result<(), i32> {
    av_read_image_line2(dst, data, linesize, desc, x, y, c, w, read_pal_component)
}

/// `av_write_image_line2()`: write `w` components of channel `c` starting at
/// `x`,`y` into image planes.
///
/// The original ORs the source bits into the destination; that behavior is
/// preserved. `src` must hold at least `w` elements and `linesize` and `data`
/// must have entries for the component's plane. Out-of-bounds writes return
/// `AVERROR(EINVAL)` instead of accessing memory outside the slices.
#[allow(clippy::too_many_arguments)]
pub fn av_write_image_line2<T: ImageLineElement>(
    src: &[T],
    data: &mut [&mut [u8]],
    linesize: &[i32],
    desc: &AVPixFmtDescriptor,
    x: i32,
    y: i32,
    c: i32,
    w: i32,
) -> Result<(), i32> {
    if w < 0 || x < 0 || y < 0 {
        return Err(AVERROR_EINVAL);
    }
    let count = w as usize;
    if src.len() < count {
        return Err(AVERROR_EINVAL);
    }
    let comp = image_line_component(desc, c)?;
    if comp.depth == 0 {
        return Ok(());
    }
    if !(1..=32).contains(&comp.depth) || comp.step <= 0 || comp.offset < 0 || comp.shift < 0 {
        return Err(AVERROR_EINVAL);
    }
    let plane = usize::try_from(comp.plane).map_err(|_| AVERROR_EINVAL)?;
    let line_size = *linesize.get(plane).ok_or(AVERROR_EINVAL)?;
    let row_start = image_line_row_start(y, line_size)?;
    let row = data.get_mut(plane).ok_or(AVERROR_EINVAL)?;
    if row_start > row.len() {
        return Err(AVERROR_EINVAL);
    }
    let row = &mut row[row_start..];

    if desc.flags & AV_PIX_FMT_FLAG_BITSTREAM != 0 {
        if comp.step > 8 {
            if comp.offset >= 32 {
                return Err(AVERROR_EINVAL);
            }
            let mask = (((1u64 << comp.depth) - 1) << comp.offset) as u32;
            let bytes = count.checked_mul(4).ok_or(AVERROR_EINVAL)?;
            if row.len() < bytes {
                return Err(AVERROR_EINVAL);
            }
            for (index, value) in src.iter().take(count).enumerate() {
                let start = index * 4;
                let bytes = row.get_mut(start..start + 4).ok_or(AVERROR_EINVAL)?;
                let existing = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
                let updated = (existing & !mask) | (value.into_component() << comp.offset);
                bytes.copy_from_slice(&updated.to_be_bytes());
            }
        } else {
            if comp.depth > 8 {
                return Err(AVERROR_EINVAL);
            }
            let skip = i64::from(x) * i64::from(comp.step) + i64::from(comp.offset);
            let mut byte_index = skip >> 3;
            let mut shift = 8 - comp.depth - ((skip & 7) as i32);
            for value in src.iter().take(count) {
                if !(0..=7).contains(&shift) {
                    return Err(AVERROR_EINVAL);
                }
                let index = usize::try_from(byte_index).map_err(|_| AVERROR_EINVAL)?;
                let byte = row.get_mut(index).ok_or(AVERROR_EINVAL)?;
                *byte |= (value.into_component() << shift) as u8;
                shift -= comp.step;
                byte_index -= i64::from(shift >> 3);
                shift &= 7;
            }
        }
    } else {
        let shift = comp.shift;
        if shift >= 32 {
            return Err(AVERROR_EINVAL);
        }
        let is_8bit = shift + comp.depth <= 8;
        let is_16bit = shift + comp.depth <= 16;
        let width = if is_8bit {
            1
        } else if is_16bit {
            2
        } else {
            4
        };
        let big_endian = desc.flags & AV_PIX_FMT_FLAG_BE != 0;
        let mut byte_index = i64::from(x) * i64::from(comp.step) + i64::from(comp.offset);
        if is_8bit && big_endian {
            byte_index += 1;
        }
        for value in src.iter().take(count) {
            let index = usize::try_from(byte_index).map_err(|_| AVERROR_EINVAL)?;
            let raw = value.into_component() << shift;
            if width == 1 {
                let byte = row.get_mut(index).ok_or(AVERROR_EINVAL)?;
                *byte |= raw as u8;
            } else {
                let end = index.checked_add(width).ok_or(AVERROR_EINVAL)?;
                let bytes = row.get_mut(index..end).ok_or(AVERROR_EINVAL)?;
                if width == 2 {
                    let existing = if big_endian {
                        u16::from_be_bytes([bytes[0], bytes[1]])
                    } else {
                        u16::from_le_bytes([bytes[0], bytes[1]])
                    };
                    let updated = existing | raw as u16;
                    if big_endian {
                        bytes.copy_from_slice(&updated.to_be_bytes());
                    } else {
                        bytes.copy_from_slice(&updated.to_le_bytes());
                    }
                } else {
                    let existing = if big_endian {
                        u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
                    } else {
                        u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
                    };
                    let updated = existing | raw;
                    if big_endian {
                        bytes.copy_from_slice(&updated.to_be_bytes());
                    } else {
                        bytes.copy_from_slice(&updated.to_le_bytes());
                    }
                }
            }
            byte_index += i64::from(comp.step);
        }
    }
    Ok(())
}

/// `av_write_image_line()`: the 16-bit-element form of
/// [`av_write_image_line2`].
#[allow(clippy::too_many_arguments)]
pub fn av_write_image_line(
    src: &[u16],
    data: &mut [&mut [u8]],
    linesize: &[i32],
    desc: &AVPixFmtDescriptor,
    x: i32,
    y: i32,
    c: i32,
    w: i32,
) -> Result<(), i32> {
    av_write_image_line2(src, data, linesize, desc, x, y, c, w)
}

static COLOR_RANGE_NAMES: [&str; AVCOL_RANGE_NB as usize] = ["unknown", "tv", "pc"];

static COLOR_PRIMARIES_NAMES: [Option<&str>; AVCOL_PRI_NB as usize] = [
    Some("reserved"),
    Some("bt709"),
    Some("unknown"),
    Some("reserved"),
    Some("bt470m"),
    Some("bt470bg"),
    Some("smpte170m"),
    Some("smpte240m"),
    Some("film"),
    Some("bt2020"),
    Some("smpte428"),
    Some("smpte431"),
    Some("smpte432"),
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    Some("ebu3213"),
];

static COLOR_PRIMARIES_NAMES_EXT: [&str; (AVCOL_PRI_EXT_NB - AVCOL_PRI_EXT_BASE) as usize] =
    ["vgamut"];

static COLOR_TRANSFER_NAMES: [&str; AVCOL_TRC_NB as usize] = [
    "reserved",
    "bt709",
    "unknown",
    "reserved",
    "bt470m",
    "bt470bg",
    "smpte170m",
    "smpte240m",
    "linear",
    "log100",
    "log316",
    "iec61966-2-4",
    "bt1361e",
    "iec61966-2-1",
    "bt2020-10",
    "bt2020-12",
    "smpte2084",
    "smpte428",
    "arib-std-b67",
];

static COLOR_TRANSFER_NAMES_EXT: [&str; (AVCOL_TRC_EXT_NB - AVCOL_TRC_EXT_BASE) as usize] =
    ["vlog"];

static COLOR_SPACE_NAMES: [&str; AVCOL_SPC_NB as usize] = [
    "gbr",
    "bt709",
    "unknown",
    "reserved",
    "fcc",
    "bt470bg",
    "smpte170m",
    "smpte240m",
    "ycgco",
    "bt2020nc",
    "bt2020c",
    "smpte2085",
    "chroma-derived-nc",
    "chroma-derived-c",
    "ictcp",
    "ipt-c2",
    "ycgco-re",
    "ycgco-ro",
];

static CHROMA_LOCATION_NAMES: [&str; AVCHROMA_LOC_NB as usize] = [
    "unspecified",
    "left",
    "center",
    "topleft",
    "top",
    "bottomleft",
    "bottom",
];

static ALPHA_MODE_NAMES: [&str; AVALPHA_MODE_NB as usize] =
    ["unspecified", "premultiplied", "straight"];

/// `av_color_range_name()`: the name of a color range.
#[must_use]
pub fn av_color_range_name(range: i32) -> Option<&'static str> {
    if (0..AVCOL_RANGE_NB).contains(&range) {
        Some(COLOR_RANGE_NAMES[range as usize])
    } else {
        None
    }
}

/// `av_color_range_from_name()`: the color range with `name`.
pub fn av_color_range_from_name(name: &[u8]) -> Result<i32, i32> {
    let name = cstr(name);
    COLOR_RANGE_NAMES
        .iter()
        .position(|candidate| candidate.as_bytes() == name)
        .map_or(Err(AVERROR_EINVAL), |index| Ok(index as i32))
}

/// `av_color_primaries_name()`: the name of a color-primaries value.
#[must_use]
pub fn av_color_primaries_name(primaries: i32) -> Option<&'static str> {
    if (0..AVCOL_PRI_NB).contains(&primaries) {
        COLOR_PRIMARIES_NAMES[primaries as usize]
    } else if (AVCOL_PRI_EXT_BASE..AVCOL_PRI_EXT_NB).contains(&primaries) {
        Some(COLOR_PRIMARIES_NAMES_EXT[(primaries - AVCOL_PRI_EXT_BASE) as usize])
    } else {
        None
    }
}

/// `av_color_primaries_from_name()`: the primaries value with `name`.
pub fn av_color_primaries_from_name(name: &[u8]) -> Result<i32, i32> {
    let name = cstr(name);
    for (index, candidate) in COLOR_PRIMARIES_NAMES.iter().enumerate() {
        if candidate.is_some_and(|candidate| candidate.as_bytes() == name) {
            return Ok(index as i32);
        }
    }
    for (index, candidate) in COLOR_PRIMARIES_NAMES_EXT.iter().enumerate() {
        if candidate.as_bytes() == name {
            return Ok(AVCOL_PRI_EXT_BASE + index as i32);
        }
    }
    Err(AVERROR_EINVAL)
}

/// `av_color_transfer_name()`: the name of a transfer characteristic.
#[must_use]
pub fn av_color_transfer_name(transfer: i32) -> Option<&'static str> {
    if (0..AVCOL_TRC_NB).contains(&transfer) {
        Some(COLOR_TRANSFER_NAMES[transfer as usize])
    } else if (AVCOL_TRC_EXT_BASE..AVCOL_TRC_EXT_NB).contains(&transfer) {
        Some(COLOR_TRANSFER_NAMES_EXT[(transfer - AVCOL_TRC_EXT_BASE) as usize])
    } else {
        None
    }
}

/// `av_color_transfer_from_name()`: the transfer characteristic with `name`.
pub fn av_color_transfer_from_name(name: &[u8]) -> Result<i32, i32> {
    let name = cstr(name);
    for (index, candidate) in COLOR_TRANSFER_NAMES.iter().enumerate() {
        if candidate.as_bytes() == name {
            return Ok(index as i32);
        }
    }
    for (index, candidate) in COLOR_TRANSFER_NAMES_EXT.iter().enumerate() {
        if candidate.as_bytes() == name {
            return Ok(AVCOL_TRC_EXT_BASE + index as i32);
        }
    }
    Err(AVERROR_EINVAL)
}

/// `av_color_space_name()`: the name of a colorspace.
#[must_use]
pub fn av_color_space_name(space: i32) -> Option<&'static str> {
    if (0..AVCOL_SPC_NB).contains(&space) {
        Some(COLOR_SPACE_NAMES[space as usize])
    } else {
        None
    }
}

/// `av_color_space_from_name()`: the colorspace with `name`.
pub fn av_color_space_from_name(name: &[u8]) -> Result<i32, i32> {
    let name = cstr(name);
    COLOR_SPACE_NAMES
        .iter()
        .position(|candidate| candidate.as_bytes() == name)
        .map_or(Err(AVERROR_EINVAL), |index| Ok(index as i32))
}

/// `av_chroma_location_name()`: the name of a chroma location.
#[must_use]
pub fn av_chroma_location_name(location: i32) -> Option<&'static str> {
    if (0..AVCHROMA_LOC_NB).contains(&location) {
        Some(CHROMA_LOCATION_NAMES[location as usize])
    } else {
        None
    }
}

/// `av_chroma_location_from_name()`: the chroma location with `name`.
pub fn av_chroma_location_from_name(name: &[u8]) -> Result<i32, i32> {
    let name = cstr(name);
    CHROMA_LOCATION_NAMES
        .iter()
        .position(|candidate| candidate.as_bytes() == name)
        .map_or(Err(AVERROR_EINVAL), |index| Ok(index as i32))
}

/// `av_chroma_location_enum_to_pos()`: the sample position for a chroma
/// location.
pub fn av_chroma_location_enum_to_pos(location: i32) -> Result<(i32, i32), i32> {
    if !(AVCHROMA_LOC_LEFT..AVCHROMA_LOC_NB).contains(&location) {
        return Err(AVERROR_EINVAL);
    }
    let location = location - 1;
    let y = if location < 4 { 1 } else { 0 };
    Ok(((location & 1) * 128, ((location >> 1) ^ y) * 128))
}

/// `av_chroma_location_pos_to_enum()`: the chroma location for a sample
/// position, or `AVCHROMA_LOC_UNSPECIFIED`.
#[must_use]
pub fn av_chroma_location_pos_to_enum(xpos: i32, ypos: i32) -> i32 {
    for location in (AVCHROMA_LOC_UNSPECIFIED + 1)..AVCHROMA_LOC_NB {
        if av_chroma_location_enum_to_pos(location) == Ok((xpos, ypos)) {
            return location;
        }
    }
    AVCHROMA_LOC_UNSPECIFIED
}

/// `av_alpha_mode_name()`: the name of an alpha mode.
#[must_use]
pub fn av_alpha_mode_name(mode: i32) -> Option<&'static str> {
    if (0..AVALPHA_MODE_NB).contains(&mode) {
        Some(ALPHA_MODE_NAMES[mode as usize])
    } else {
        None
    }
}

/// `av_alpha_mode_from_name()`: the alpha mode with `name`.
pub fn av_alpha_mode_from_name(name: &[u8]) -> Result<i32, i32> {
    let name = cstr(name);
    ALPHA_MODE_NAMES
        .iter()
        .position(|candidate| candidate.as_bytes() == name)
        .map_or(Err(AVERROR_EINVAL), |index| Ok(index as i32))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_descriptor_name_resolves_to_its_id() {
        assert_eq!(AV_PIX_FMT_DESCRIPTORS.len(), AV_PIX_FMT_NB as usize);
        for (index, descriptor) in AV_PIX_FMT_DESCRIPTORS.iter().enumerate() {
            assert_eq!(av_get_pix_fmt(descriptor.name.as_bytes()), index as i32);
            assert_eq!(av_get_pix_fmt_name(index as i32), Some(descriptor.name));
            assert_eq!(av_pix_fmt_desc_get(index as i32), Some(descriptor));
            assert_eq!(av_pix_fmt_desc_get_id(descriptor), index as i32);
        }
    }

    #[test]
    fn representative_descriptors_match_the_original_table() {
        let yuv420p = av_pix_fmt_desc_get(AV_PIX_FMT_YUV420P).unwrap();
        assert_eq!(yuv420p.name, "yuv420p");
        assert_eq!(yuv420p.nb_components, 3);
        assert_eq!((yuv420p.log2_chroma_w, yuv420p.log2_chroma_h), (1, 1));
        assert_eq!(
            yuv420p.comp[0],
            AVComponentDescriptor {
                plane: 0,
                step: 1,
                offset: 0,
                shift: 0,
                depth: 8
            }
        );
        assert_eq!(yuv420p.comp[1].plane, 1);
        assert_eq!(yuv420p.flags, AV_PIX_FMT_FLAG_PLANAR);

        let rgb24 = av_pix_fmt_desc_get(AV_PIX_FMT_RGB24).unwrap();
        assert_eq!(
            rgb24.comp[2],
            AVComponentDescriptor {
                plane: 0,
                step: 3,
                offset: 2,
                shift: 0,
                depth: 8
            }
        );
        assert_eq!(rgb24.flags, AV_PIX_FMT_FLAG_RGB);

        let mono = av_pix_fmt_desc_get(AV_PIX_FMT_MONOBLACK).unwrap();
        assert_eq!(mono.comp[0].depth, 1);
        assert_eq!(mono.comp[0].shift, 7);
        assert_eq!(mono.flags, AV_PIX_FMT_FLAG_BITSTREAM);

        let yuv444p16be = av_pix_fmt_desc_get(AV_PIX_FMT_YUV444P16BE).unwrap();
        assert_eq!(yuv444p16be.comp[0].depth, 16);
        assert_eq!(
            yuv444p16be.flags,
            AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_PLANAR
        );

        let vaapi = av_pix_fmt_desc_get(AV_PIX_FMT_VAAPI).unwrap();
        assert_eq!(vaapi.nb_components, 0);
        assert_eq!(vaapi.flags, AV_PIX_FMT_FLAG_HWACCEL);

        let bayer = av_pix_fmt_desc_get(AV_PIX_FMT_BAYER_BGGR16BE).unwrap();
        assert_eq!(bayer.nb_components, 3);
        assert_eq!(
            bayer.comp[1],
            AVComponentDescriptor {
                plane: 0,
                step: 2,
                offset: 0,
                shift: 0,
                depth: 8
            }
        );
        assert_eq!(
            bayer.flags,
            AV_PIX_FMT_FLAG_BE | AV_PIX_FMT_FLAG_RGB | AV_PIX_FMT_FLAG_BAYER
        );
    }

    #[test]
    fn aliases_and_endian_suffixes_resolve_like_the_original() {
        assert_eq!(av_get_pix_fmt(b"gray8"), AV_PIX_FMT_GRAY8);
        assert_eq!(av_get_pix_fmt(b"y8"), AV_PIX_FMT_GRAY8);
        assert_eq!(av_get_pix_fmt(b"rgb32"), AV_PIX_FMT_BGRA);
        assert_eq!(av_get_pix_fmt(b"bgr32"), AV_PIX_FMT_RGBA);
        assert_eq!(av_get_pix_fmt(b"yuv420p10"), AV_PIX_FMT_YUV420P10LE);
        assert_eq!(av_get_pix_fmt(b"yuv420p10le"), AV_PIX_FMT_YUV420P10LE);
        assert_eq!(av_get_pix_fmt(b"none"), AV_PIX_FMT_NONE);
        assert_eq!(av_get_pix_fmt(b""), AV_PIX_FMT_NONE);
    }

    #[test]
    fn bits_per_pixel_and_plane_helpers_match_the_table() {
        let yuv420p = av_pix_fmt_desc_get(AV_PIX_FMT_YUV420P).unwrap();
        assert_eq!(av_get_bits_per_pixel(yuv420p), 12);
        assert_eq!(av_get_padded_bits_per_pixel(yuv420p), 12);
        assert_eq!(av_pix_fmt_count_planes(AV_PIX_FMT_YUV420P), Ok(3));
        assert_eq!(
            av_pix_fmt_get_chroma_sub_sample(AV_PIX_FMT_YUV420P),
            Ok((1, 1))
        );

        let rgb24 = av_pix_fmt_desc_get(AV_PIX_FMT_RGB24).unwrap();
        assert_eq!(av_get_bits_per_pixel(rgb24), 24);
        assert_eq!(av_get_padded_bits_per_pixel(rgb24), 24);
        assert_eq!(av_pix_fmt_count_planes(AV_PIX_FMT_RGB24), Ok(1));
        assert_eq!(
            av_pix_fmt_get_chroma_sub_sample(AV_PIX_FMT_RGB24),
            Ok((0, 0))
        );

        let mono = av_pix_fmt_desc_get(AV_PIX_FMT_MONOWHITE).unwrap();
        assert_eq!(av_get_bits_per_pixel(mono), 1);
        assert_eq!(av_get_padded_bits_per_pixel(mono), 1);

        assert_eq!(av_pix_fmt_count_planes(AV_PIX_FMT_VAAPI), Ok(0));
        assert_eq!(av_pix_fmt_get_chroma_sub_sample(-1), Err(AVERROR_ENOSYS));
        assert_eq!(av_pix_fmt_count_planes(-1), Err(AVERROR_EINVAL));
    }

    #[test]
    fn pixel_format_strings_use_the_original_columns() {
        let mut buf = [0xAAu8; 64];
        assert_eq!(
            av_get_pix_fmt_string(&mut buf, -1),
            b"name nb_components nb_bits"
        );
        assert_eq!(buf[26], 0);
        assert!(buf[27..].iter().all(|&byte| byte == 0xAA));

        let mut buf = [0xAAu8; 64];
        assert_eq!(
            av_get_pix_fmt_string(&mut buf, AV_PIX_FMT_YUV420P),
            b"yuv420p           3         12"
        );
        assert_eq!(buf[30], 0);
        assert!(buf[31..].iter().all(|&byte| byte == 0xAA));

        let mut buf = [0xAAu8; 16];
        {
            let text = av_get_pix_fmt_string(&mut buf, AV_PIX_FMT_YUV420P);
            assert_eq!(text, b"yuv420p        ");
        }
        assert_eq!(buf[15], 0);

        let mut buf = [0xAAu8; 16];
        {
            let text = av_get_pix_fmt_string(&mut buf, AV_PIX_FMT_NB);
            assert_eq!(text, [0xAA; 16]);
        }
        assert_eq!(buf, [0xAA; 16]);
    }

    #[test]
    fn endianness_swapping_only_touches_be_and_le_names() {
        assert_eq!(
            av_pix_fmt_swap_endianness(AV_PIX_FMT_YUV444P16LE),
            AV_PIX_FMT_YUV444P16BE
        );
        assert_eq!(
            av_pix_fmt_swap_endianness(AV_PIX_FMT_YUV444P16BE),
            AV_PIX_FMT_YUV444P16LE
        );
        assert_eq!(
            av_pix_fmt_swap_endianness(AV_PIX_FMT_RGBA64LE),
            AV_PIX_FMT_RGBA64BE
        );
        assert_eq!(
            av_pix_fmt_swap_endianness(AV_PIX_FMT_GRAY8),
            AV_PIX_FMT_NONE
        );
        assert_eq!(
            av_pix_fmt_swap_endianness(AV_PIX_FMT_VAAPI),
            AV_PIX_FMT_NONE
        );
        assert_eq!(av_pix_fmt_swap_endianness(-1), AV_PIX_FMT_NONE);
    }

    #[test]
    fn every_descriptor_has_consistent_derived_values() {
        for (index, descriptor) in AV_PIX_FMT_DESCRIPTORS.iter().enumerate() {
            assert!(descriptor.nb_components <= 4);
            for comp in descriptor
                .comp
                .iter()
                .take(usize::from(descriptor.nb_components))
            {
                assert!((0..4).contains(&comp.plane), "{} plane", descriptor.name);
                assert!(comp.step > 0, "{} step", descriptor.name);
                assert!(comp.depth > 0, "{} depth", descriptor.name);
            }
            let bits = av_get_bits_per_pixel(descriptor);
            let padded = av_get_padded_bits_per_pixel(descriptor);
            assert!(bits >= 0, "{} bits", descriptor.name);
            assert!(padded >= bits, "{} padded bits", descriptor.name);
            assert_eq!(av_pix_fmt_desc_get_id(descriptor), index as i32);
            let planes = av_pix_fmt_count_planes(index as i32).unwrap();
            assert!((0..=4).contains(&planes), "{} planes", descriptor.name);
            if let Some(name) = descriptor.name.strip_suffix("le") {
                assert!(
                    AV_PIX_FMT_DESCRIPTORS
                        .iter()
                        .any(|candidate| candidate.name == format!("{name}be")),
                    "{} has no big-endian counterpart",
                    descriptor.name
                );
            }
        }
    }

    #[test]
    fn descriptor_iteration_walks_every_format_once() {
        let mut count = 0;
        let mut descriptor = av_pix_fmt_desc_next(None);
        while let Some(current) = descriptor {
            assert_eq!(av_pix_fmt_desc_get_id(current), count);
            count += 1;
            descriptor = av_pix_fmt_desc_next(Some(current));
        }
        assert_eq!(count, AV_PIX_FMT_NB);
    }

    #[test]
    fn color_names_and_reverse_lookups_match_the_tables() {
        assert_eq!(av_color_range_name(AVCOL_RANGE_MPEG), Some("tv"));
        assert_eq!(av_color_range_from_name(b"pc"), Ok(AVCOL_RANGE_JPEG));
        assert_eq!(av_color_range_name(-1), None);
        assert_eq!(av_color_range_from_name(b"bogus"), Err(AVERROR_EINVAL));

        assert_eq!(av_color_primaries_name(AVCOL_PRI_BT709), Some("bt709"));
        assert_eq!(av_color_primaries_name(13), None);
        assert_eq!(av_color_primaries_name(AVCOL_PRI_V_GAMUT), Some("vgamut"));
        assert_eq!(av_color_primaries_name(AVCOL_PRI_EXT_NB), None);
        assert_eq!(
            av_color_primaries_from_name(b"bt2020"),
            Ok(AVCOL_PRI_BT2020)
        );
        assert_eq!(
            av_color_primaries_from_name(b"vgamut"),
            Ok(AVCOL_PRI_V_GAMUT)
        );
        assert_eq!(
            av_color_primaries_from_name(b"reserved"),
            Ok(AVCOL_PRI_RESERVED0)
        );
        assert_eq!(av_color_primaries_from_name(b"bogus"), Err(AVERROR_EINVAL));

        assert_eq!(av_color_transfer_name(AVCOL_TRC_LINEAR), Some("linear"));
        assert_eq!(av_color_transfer_name(AVCOL_TRC_V_LOG), Some("vlog"));
        assert_eq!(av_color_transfer_name(AVCOL_TRC_EXT_NB), None);
        assert_eq!(
            av_color_transfer_from_name(b"arib-std-b67"),
            Ok(AVCOL_TRC_ARIB_STD_B67)
        );
        assert_eq!(av_color_transfer_from_name(b"vlog"), Ok(AVCOL_TRC_V_LOG));
        assert_eq!(av_color_transfer_from_name(b""), Err(AVERROR_EINVAL));

        assert_eq!(av_color_space_name(AVCOL_SPC_RGB), Some("gbr"));
        assert_eq!(
            av_color_space_from_name(b"chroma-derived-c"),
            Ok(AVCOL_SPC_CHROMA_DERIVED_CL)
        );
        assert_eq!(av_color_space_name(AVCOL_SPC_NB), None);

        assert_eq!(
            av_chroma_location_name(AVCHROMA_LOC_TOPLEFT),
            Some("topleft")
        );
        assert_eq!(
            av_chroma_location_from_name(b"bottom"),
            Ok(AVCHROMA_LOC_BOTTOM)
        );
        assert_eq!(av_chroma_location_name(-1), None);

        assert_eq!(
            av_chroma_location_enum_to_pos(AVCHROMA_LOC_LEFT),
            Ok((0, 128))
        );
        assert_eq!(
            av_chroma_location_enum_to_pos(AVCHROMA_LOC_CENTER),
            Ok((128, 128))
        );
        assert_eq!(
            av_chroma_location_enum_to_pos(AVCHROMA_LOC_TOP),
            Ok((128, 0))
        );
        assert_eq!(
            av_chroma_location_enum_to_pos(AVCHROMA_LOC_BOTTOM),
            Ok((128, 256))
        );
        assert_eq!(
            av_chroma_location_enum_to_pos(AVCHROMA_LOC_UNSPECIFIED),
            Err(AVERROR_EINVAL)
        );
        assert_eq!(
            av_chroma_location_pos_to_enum(128, 256),
            AVCHROMA_LOC_BOTTOM
        );
        assert_eq!(
            av_chroma_location_pos_to_enum(1, 2),
            AVCHROMA_LOC_UNSPECIFIED
        );

        assert_eq!(av_alpha_mode_name(AVALPHA_MODE_STRAIGHT), Some("straight"));
        assert_eq!(
            av_alpha_mode_from_name(b"premultiplied"),
            Ok(AVALPHA_MODE_PREMULTIPLIED)
        );
        assert_eq!(av_alpha_mode_name(AVALPHA_MODE_NB), None);
        assert_eq!(av_alpha_mode_from_name(b""), Err(AVERROR_EINVAL));
    }

    #[test]
    fn loss_flags_cover_depth_resolution_colorspace_and_alpha() {
        assert_eq!(
            av_get_pix_fmt_loss(AV_PIX_FMT_YUV420P, AV_PIX_FMT_YUV420P, 0),
            0
        );
        assert_eq!(
            av_get_pix_fmt_loss(AV_PIX_FMT_GRAY8, AV_PIX_FMT_GRAY16LE, 0),
            FF_LOSS_DEPTH
        );
        assert_eq!(
            av_get_pix_fmt_loss(AV_PIX_FMT_GRAY16LE, AV_PIX_FMT_GRAY8, 0),
            FF_LOSS_EXCESS_DEPTH
        );
        assert_eq!(
            av_get_pix_fmt_loss(AV_PIX_FMT_YUV420P, AV_PIX_FMT_YUV422P, 0),
            FF_LOSS_RESOLUTION
        );
        assert_eq!(
            av_get_pix_fmt_loss(AV_PIX_FMT_YUV444P, AV_PIX_FMT_YUV420P, 0),
            FF_LOSS_EXCESS_RESOLUTION
        );
        assert_eq!(
            av_get_pix_fmt_loss(AV_PIX_FMT_GRAY8, AV_PIX_FMT_RGB24, 1),
            FF_LOSS_COLORSPACE | FF_LOSS_CHROMA
        );
        assert_eq!(
            av_get_pix_fmt_loss(AV_PIX_FMT_RGB24, AV_PIX_FMT_RGBA, 1),
            FF_LOSS_ALPHA
        );
        assert_eq!(av_get_pix_fmt_loss(AV_PIX_FMT_RGB24, AV_PIX_FMT_RGBA, 0), 0);
        assert_eq!(
            av_get_pix_fmt_loss(AV_PIX_FMT_PAL8, AV_PIX_FMT_RGB24, 0),
            FF_LOSS_DEPTH | FF_LOSS_COLORQUANT
        );
        assert_eq!(
            av_get_pix_fmt_loss(AV_PIX_FMT_VAAPI, AV_PIX_FMT_YUV420P, 0),
            -2
        );
        assert_eq!(
            av_get_pix_fmt_loss(AV_PIX_FMT_VAAPI, AV_PIX_FMT_VAAPI, 0),
            -1
        );
        assert_eq!(
            av_get_pix_fmt_loss(AV_PIX_FMT_NONE, AV_PIX_FMT_YUV420P, 0),
            -4
        );
    }

    #[test]
    fn best_pix_fmt_selection_uses_scores_and_accepts_a_loss_mask() {
        assert_eq!(
            av_find_best_pix_fmt_of_2(
                AV_PIX_FMT_RGB24,
                AV_PIX_FMT_GRAY8,
                AV_PIX_FMT_RGB24,
                1,
                None,
            ),
            AV_PIX_FMT_RGB24
        );
        let mut loss = 0;
        assert_eq!(
            av_find_best_pix_fmt_of_2(
                AV_PIX_FMT_GRAY8,
                AV_PIX_FMT_RGB24,
                AV_PIX_FMT_RGB24,
                0,
                Some(&mut loss),
            ),
            AV_PIX_FMT_RGB24
        );
        assert_eq!(loss, 0);
        assert_eq!(
            av_find_best_pix_fmt_of_2(AV_PIX_FMT_NONE, AV_PIX_FMT_RGB24, AV_PIX_FMT_RGB24, 0, None,),
            AV_PIX_FMT_RGB24
        );
        assert_eq!(
            av_find_best_pix_fmt_of_2(AV_PIX_FMT_RGB24, AV_PIX_FMT_NONE, AV_PIX_FMT_RGB24, 0, None,),
            AV_PIX_FMT_RGB24
        );
    }

    fn image_line_storage() -> Vec<Vec<u8>> {
        vec![vec![0u8; 1024]; 4]
    }

    fn read_planes(storage: &[Vec<u8>]) -> Vec<&[u8]> {
        storage.iter().map(Vec::as_slice).collect()
    }

    fn write_planes(storage: &mut [Vec<u8>]) -> Vec<&mut [u8]> {
        storage.iter_mut().map(Vec::as_mut_slice).collect()
    }

    fn assert_component_round_trip(fmt: i32, c: i32, x: i32, y: i32, values: &[u32]) {
        let desc = av_pix_fmt_desc_get(fmt).unwrap();
        let mut storage = image_line_storage();
        {
            let mut planes = write_planes(&mut storage);
            av_write_image_line2(
                values,
                &mut planes,
                &[64; 4],
                desc,
                x,
                y,
                c,
                values.len() as i32,
            )
            .unwrap_or_else(|error| panic!("write {} c{c}: {error}", desc.name));
        }
        let mut actual = vec![0u32; values.len()];
        {
            let planes = read_planes(&storage);
            av_read_image_line2(
                &mut actual,
                &planes,
                &[64; 4],
                desc,
                x,
                y,
                c,
                values.len() as i32,
                false,
            )
            .unwrap_or_else(|error| panic!("read {} c{c}: {error}", desc.name));
        }
        assert_eq!(actual, values, "{} component {c}", desc.name);
    }

    #[test]
    fn image_lines_round_trip_across_storage_layouts() {
        assert_component_round_trip(AV_PIX_FMT_YUV420P, 0, 2, 1, &[1, 2, 255]);
        assert_component_round_trip(AV_PIX_FMT_RGB24, 1, 1, 0, &[0x12, 0x34, 0x56]);
        assert_component_round_trip(AV_PIX_FMT_YUV420P10LE, 0, 1, 1, &[0x001, 0x3ff, 0x200]);
        assert_component_round_trip(AV_PIX_FMT_YUV420P10BE, 2, 0, 0, &[0x001, 0x3ff, 0x200]);
        assert_component_round_trip(AV_PIX_FMT_RGB48BE, 2, 0, 0, &[0x1234, 0xabcd]);
        assert_component_round_trip(AV_PIX_FMT_MONOWHITE, 0, 3, 0, &[1, 0, 1, 1, 0, 1, 0, 0]);
        assert_component_round_trip(AV_PIX_FMT_MONOBLACK, 0, 5, 1, &[1, 0, 1, 1, 0, 1]);
        assert_component_round_trip(AV_PIX_FMT_XV30BE, 1, 0, 0, &[1, 2, 3]);
        assert_component_round_trip(AV_PIX_FMT_XV30BE, 3, 0, 0, &[1, 2, 3]);
        assert_component_round_trip(AV_PIX_FMT_XV30LE, 0, 1, 0, &[0x101, 0x202, 0x303]);
        assert_component_round_trip(AV_PIX_FMT_RGBAF32LE, 0, 1, 0, &[0x3f80_0000, 0x4000_0000]);
    }

    #[test]
    fn image_line_palette_lookup_uses_the_second_plane() {
        let desc = av_pix_fmt_desc_get(AV_PIX_FMT_PAL8).unwrap();
        let mut storage = image_line_storage();
        storage[0][..4].copy_from_slice(&[0, 1, 2, 3]);
        for (index, byte) in storage[1][..16].iter_mut().enumerate() {
            *byte = (index as u8) * 10;
        }
        let planes = read_planes(&storage);
        let mut values = [0u16; 4];
        av_read_image_line(&mut values, &planes, &[64; 4], desc, 0, 0, 0, 4, true).unwrap();
        assert_eq!(values, [0, 40, 80, 120]);
    }

    #[test]
    fn image_line_helpers_reject_out_of_bounds_access() {
        let desc = av_pix_fmt_desc_get(AV_PIX_FMT_YUV420P).unwrap();
        let storage = image_line_storage();
        let planes = read_planes(&storage);
        let mut dst = [0u16; 4];
        assert_eq!(
            av_read_image_line(&mut dst, &planes, &[64; 4], desc, 0, 0, 4, 1, false),
            Err(AVERROR_EINVAL)
        );
        assert_eq!(
            av_read_image_line(&mut dst, &planes, &[64; 4], desc, 0, 0, 0, -1, false),
            Err(AVERROR_EINVAL)
        );
        assert_eq!(
            av_read_image_line(&mut dst[..1], &planes, &[64; 4], desc, 0, 0, 0, 2, false),
            Err(AVERROR_EINVAL)
        );
        assert_eq!(
            av_read_image_line(&mut dst, &planes[..1], &[64; 4], desc, 0, 0, 1, 1, false),
            Err(AVERROR_EINVAL)
        );
        assert_eq!(
            av_read_image_line(&mut dst, &planes, &[64; 4], desc, 0, 20, 0, 1, false),
            Err(AVERROR_EINVAL)
        );

        let mut storage = image_line_storage();
        let mut planes = write_planes(&mut storage);
        assert_eq!(
            av_write_image_line(&[1], &mut planes, &[64; 4], desc, 0, 0, 0, -1),
            Err(AVERROR_EINVAL)
        );
        assert_eq!(
            av_write_image_line(&[1; 4], &mut planes, &[64; 4], desc, 0, 0, 0, 5),
            Err(AVERROR_EINVAL)
        );
        assert_eq!(
            av_write_image_line(&[1], &mut planes[..1], &[64; 4], desc, 0, 0, 1, 1),
            Err(AVERROR_EINVAL)
        );
    }
}
