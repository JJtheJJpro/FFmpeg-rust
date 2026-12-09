//! Per-frame and per-block video encoding parameters.
//!
//! Rust counterpart of `libavutil/video_enc_params.c` and
//! `libavutil/video_enc_params.h`.
//!
//! The original files are licensed under the GNU Lesser General Public License;
//! see `libavutil/video_enc_params.c` in the original tree for the full notice.
//!
//! The original stores the block array after the header in one allocation and
//! reaches it through `blocks_offset` and `block_size`. Here the array is an
//! owned [`Vec`]; [`AVVideoEncParams::to_bytes`] and
//! [`AVVideoEncParams::from_bytes`] use the C allocation layout.
//! `av_video_enc_params_alloc()` returns a `Result` instead of `NULL`, and
//! `av_video_enc_params_block()` is the public `blocks` slice.

use crate::error::AVERROR_ENOMEM;
use crate::frame::{self, Frame};
use crate::side_data::{AV_FRAME_DATA_VIDEO_ENC_PARAMS, FrameSideData};

/// `AV_VIDEO_ENC_PARAMS_NONE`: no codec-specific meaning.
pub const AV_VIDEO_ENC_PARAMS_NONE: i32 = -1;
/// `AV_VIDEO_ENC_PARAMS_VP9`: VP9 quantization parameters.
pub const AV_VIDEO_ENC_PARAMS_VP9: i32 = 0;
/// `AV_VIDEO_ENC_PARAMS_H264`: H.264 quantization parameters.
pub const AV_VIDEO_ENC_PARAMS_H264: i32 = 1;
/// `AV_VIDEO_ENC_PARAMS_MPEG2`: MPEG-2-compatible quantizer.
pub const AV_VIDEO_ENC_PARAMS_MPEG2: i32 = 2;

/// `AVVideoBlockParams`: per-block encoding information.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AVVideoBlockParams {
    /// Left edge in luma pixels, relative to the visible frame.
    pub src_x: i32,
    /// Top edge in luma pixels, relative to the visible frame.
    pub src_y: i32,
    /// Block width in luma pixels.
    pub w: i32,
    /// Block height in luma pixels.
    pub h: i32,
    /// Difference from the per-frame quantizer.
    pub delta_qp: i32,
}

/// `sizeof(AVVideoBlockParams)`.
pub const AV_VIDEO_BLOCK_PARAMS_SIZE: usize = std::mem::size_of::<AVVideoBlockParams>();

impl AVVideoBlockParams {
    /// Serialize the C layout.
    #[must_use]
    pub fn to_bytes(self) -> [u8; AV_VIDEO_BLOCK_PARAMS_SIZE] {
        let mut bytes = [0u8; AV_VIDEO_BLOCK_PARAMS_SIZE];
        bytes[0..4].copy_from_slice(&self.src_x.to_ne_bytes());
        bytes[4..8].copy_from_slice(&self.src_y.to_ne_bytes());
        bytes[8..12].copy_from_slice(&self.w.to_ne_bytes());
        bytes[12..16].copy_from_slice(&self.h.to_ne_bytes());
        bytes[16..20].copy_from_slice(&self.delta_qp.to_ne_bytes());
        bytes
    }

    /// Read the C layout; `None` when the length does not match.
    #[must_use]
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        if bytes.len() != AV_VIDEO_BLOCK_PARAMS_SIZE {
            return None;
        }
        Some(Self {
            src_x: i32::from_ne_bytes(bytes[0..4].try_into().unwrap()),
            src_y: i32::from_ne_bytes(bytes[4..8].try_into().unwrap()),
            w: i32::from_ne_bytes(bytes[8..12].try_into().unwrap()),
            h: i32::from_ne_bytes(bytes[12..16].try_into().unwrap()),
            delta_qp: i32::from_ne_bytes(bytes[16..20].try_into().unwrap()),
        })
    }
}

#[repr(C)]
struct AVVideoEncParamsHeader {
    nb_blocks: u32,
    blocks_offset: usize,
    block_size: usize,
    type_: i32,
    qp: i32,
    delta_qp: [[i32; 2]; 4],
}

#[repr(C)]
struct AVVideoEncParamsWithBlock {
    header: AVVideoEncParamsHeader,
    block: AVVideoBlockParams,
}

/// `sizeof(AVVideoEncParams)`.
pub const AV_VIDEO_ENC_PARAMS_SIZE: usize = std::mem::size_of::<AVVideoEncParamsHeader>();
/// The original's `blocks_offset`: where the per-block array starts.
pub const AV_VIDEO_ENC_PARAMS_BLOCKS_OFFSET: usize =
    std::mem::offset_of!(AVVideoEncParamsWithBlock, block);

const HEADER_NB_BLOCKS: usize = std::mem::offset_of!(AVVideoEncParamsHeader, nb_blocks);
const HEADER_BLOCKS_OFFSET: usize = std::mem::offset_of!(AVVideoEncParamsHeader, blocks_offset);
const HEADER_BLOCK_SIZE: usize = std::mem::offset_of!(AVVideoEncParamsHeader, block_size);
const HEADER_TYPE: usize = std::mem::offset_of!(AVVideoEncParamsHeader, type_);
const HEADER_QP: usize = std::mem::offset_of!(AVVideoEncParamsHeader, qp);
const HEADER_DELTA_QP: usize = std::mem::offset_of!(AVVideoEncParamsHeader, delta_qp);

/// `AVVideoEncParams`: frame-level encoding parameters and their blocks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AVVideoEncParams {
    /// One of the `AV_VIDEO_ENC_PARAMS_*` values.
    pub type_: i32,
    /// Base quantization parameter for the frame.
    pub qp: i32,
    /// Offsets for each plane and each of the AC and DC coefficients.
    pub delta_qp: [[i32; 2]; 4],
    /// Per-block information; the original's `nb_blocks` array.
    pub blocks: Vec<AVVideoBlockParams>,
}

/// `av_video_enc_params_alloc()`: allocate the header and `nb_blocks` zeroed
/// blocks.
pub fn av_video_enc_params_alloc(type_: i32, nb_blocks: u32) -> Result<AVVideoEncParams, i32> {
    let count = nb_blocks as usize;
    let mut blocks = Vec::new();
    blocks
        .try_reserve_exact(count)
        .map_err(|_| AVERROR_ENOMEM)?;
    blocks.resize(count, AVVideoBlockParams::default());
    Ok(AVVideoEncParams {
        type_,
        qp: 0,
        delta_qp: [[0; 2]; 4],
        blocks,
    })
}

impl AVVideoEncParams {
    /// The original allocation size in bytes, its `out_size`.
    #[must_use]
    pub fn size(&self) -> usize {
        AV_VIDEO_ENC_PARAMS_SIZE + AV_VIDEO_BLOCK_PARAMS_SIZE * self.blocks.len()
    }

    /// Serialize the header and blocks in the C allocation layout.
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = vec![0u8; self.size()];
        let nb_blocks = self.blocks.len() as u32;
        bytes[HEADER_NB_BLOCKS..HEADER_NB_BLOCKS + 4].copy_from_slice(&nb_blocks.to_ne_bytes());
        bytes[HEADER_BLOCKS_OFFSET..HEADER_BLOCKS_OFFSET + std::mem::size_of::<usize>()]
            .copy_from_slice(&AV_VIDEO_ENC_PARAMS_BLOCKS_OFFSET.to_ne_bytes());
        bytes[HEADER_BLOCK_SIZE..HEADER_BLOCK_SIZE + std::mem::size_of::<usize>()]
            .copy_from_slice(&AV_VIDEO_BLOCK_PARAMS_SIZE.to_ne_bytes());
        bytes[HEADER_TYPE..HEADER_TYPE + 4].copy_from_slice(&self.type_.to_ne_bytes());
        bytes[HEADER_QP..HEADER_QP + 4].copy_from_slice(&self.qp.to_ne_bytes());
        for (plane, deltas) in self.delta_qp.iter().enumerate() {
            for (coefficient, delta) in deltas.iter().enumerate() {
                let at = HEADER_DELTA_QP + (plane * 2 + coefficient) * 4;
                bytes[at..at + 4].copy_from_slice(&delta.to_ne_bytes());
            }
        }
        for (index, block) in self.blocks.iter().enumerate() {
            let at = AV_VIDEO_ENC_PARAMS_BLOCKS_OFFSET + index * AV_VIDEO_BLOCK_PARAMS_SIZE;
            bytes[at..at + AV_VIDEO_BLOCK_PARAMS_SIZE].copy_from_slice(&block.to_bytes());
        }
        bytes
    }

    /// Read the C allocation layout; `None` when the header or length does not
    /// match the layout this module writes.
    #[must_use]
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        if bytes.len() < AV_VIDEO_ENC_PARAMS_SIZE {
            return None;
        }
        let nb_blocks = u32::from_ne_bytes(
            bytes[HEADER_NB_BLOCKS..HEADER_NB_BLOCKS + 4]
                .try_into()
                .unwrap(),
        );
        let blocks_offset = usize::from_ne_bytes(
            bytes[HEADER_BLOCKS_OFFSET..HEADER_BLOCKS_OFFSET + std::mem::size_of::<usize>()]
                .try_into()
                .unwrap(),
        );
        let block_size = usize::from_ne_bytes(
            bytes[HEADER_BLOCK_SIZE..HEADER_BLOCK_SIZE + std::mem::size_of::<usize>()]
                .try_into()
                .unwrap(),
        );
        if blocks_offset != AV_VIDEO_ENC_PARAMS_BLOCKS_OFFSET
            || block_size != AV_VIDEO_BLOCK_PARAMS_SIZE
        {
            return None;
        }
        let count = nb_blocks as usize;
        let expected = blocks_offset.checked_add(block_size.checked_mul(count)?)?;
        if bytes.len() != expected {
            return None;
        }
        let mut blocks = Vec::new();
        blocks.try_reserve_exact(count).ok()?;
        for index in 0..count {
            let at = blocks_offset + index * block_size;
            blocks.push(AVVideoBlockParams::from_bytes(&bytes[at..at + block_size])?);
        }
        let mut delta_qp = [[0; 2]; 4];
        for (plane, deltas) in delta_qp.iter_mut().enumerate() {
            for (coefficient, delta) in deltas.iter_mut().enumerate() {
                let at = HEADER_DELTA_QP + (plane * 2 + coefficient) * 4;
                *delta = i32::from_ne_bytes(bytes[at..at + 4].try_into().unwrap());
            }
        }
        Some(Self {
            type_: i32::from_ne_bytes(bytes[HEADER_TYPE..HEADER_TYPE + 4].try_into().unwrap()),
            qp: i32::from_ne_bytes(bytes[HEADER_QP..HEADER_QP + 4].try_into().unwrap()),
            delta_qp,
            blocks,
        })
    }
}

/// `av_video_enc_params_create_side_data()`: attach a parameter block to
/// `frame` and return the new side-data entry.
pub fn av_video_enc_params_create_side_data(
    frame: &mut Frame,
    type_: i32,
    nb_blocks: u32,
) -> Result<&mut FrameSideData, i32> {
    let params = av_video_enc_params_alloc(type_, nb_blocks)?;
    let side_data =
        frame::av_frame_new_side_data(frame, AV_FRAME_DATA_VIDEO_ENC_PARAMS, params.size())?;
    side_data.data_mut()?.copy_from_slice(&params.to_bytes());
    Ok(side_data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bytes_round_trip_with_blocks() {
        let mut params = av_video_enc_params_alloc(AV_VIDEO_ENC_PARAMS_H264, 2).unwrap();
        params.qp = 26;
        params.delta_qp = [[1, -1], [2, -2], [3, -3], [4, -4]];
        params.blocks[0] = AVVideoBlockParams {
            src_x: -8,
            src_y: 16,
            w: 64,
            h: 32,
            delta_qp: 7,
        };
        params.blocks[1].h = 16;

        let bytes = params.to_bytes();
        assert_eq!(
            bytes.len(),
            AV_VIDEO_ENC_PARAMS_SIZE + 2 * AV_VIDEO_BLOCK_PARAMS_SIZE
        );
        assert_eq!(AVVideoEncParams::from_bytes(&bytes), Some(params));
        assert_eq!(
            AVVideoEncParams::from_bytes(&bytes[..bytes.len() - 1]),
            None
        );
    }
}
