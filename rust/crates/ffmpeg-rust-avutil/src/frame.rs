//! Audio/video frames.
//!
//! Rust counterpart of `libavutil/frame.c`, `libavutil/frame.h` and
//! `libavutil/frame_internal.h`, together with the frame side-data array from
//! `libavutil/side_data.c`.
//!
//! The original `AVFrame` mixes public metadata with raw `data`, `linesize` and
//! `buf` pointers. Here the metadata stays public, while each populated plane
//! is a [`Plane`] descriptor: either a range in a reference-counted buffer from
//! [`Frame::buf`] or owned bytes for a non-refcounted frame. Slices are handed
//! out by [`Frame::data()`] and [`Frame::data_mut()`], so no pointer can outlive
//! its buffer.
//!
//! Hardware frames need `libavutil/hwcontext.c`, which is not ported yet. The
//! paths that need it (`hw_frames_ctx` copies and transfers) return
//! `AVERROR(ENOSYS)`; the side-data and software-frame paths are complete.
//! `AVFrame.private_ref` is an `Arc<dyn Any + Send + Sync>` because the
//! `RefStruct` helpers are not ported.

use std::array::from_fn;

use crate::buffer::{
    BufferOpaque, BufferRef, av_buffer_alloc, av_buffer_is_writable, av_buffer_ref,
    av_buffer_replace,
};
use crate::channel_layout::{AVChannelLayout, AVChannelOrder};
use crate::dict::{AVDictionary, av_dict_copy};
use crate::error::{AVERROR_BUG, AVERROR_EINVAL, AVERROR_ENOMEM, AVERROR_ENOSYS, AVERROR_ERANGE};
use crate::imgutils::{
    av_image_check_size, av_image_fill_linesizes, av_image_fill_plane_sizes, av_image_get_linesize,
};
use crate::mathematics::AV_NOPTS_VALUE;
use crate::pixdesc::{
    AV_PIX_FMT_FLAG_BITSTREAM, AV_PIX_FMT_FLAG_HWACCEL, AV_PIX_FMT_FLAG_PAL, AVPixFmtDescriptor,
    av_pix_fmt_count_planes, av_pix_fmt_desc_get,
};
use crate::pixfmt::{
    AVALPHA_MODE_UNSPECIFIED, AVCHROMA_LOC_UNSPECIFIED, AVCOL_PRI_UNSPECIFIED,
    AVCOL_RANGE_UNSPECIFIED, AVCOL_SPC_UNSPECIFIED, AVCOL_TRC_UNSPECIFIED,
};
use crate::rational::Rational;
use crate::samplefmt::{
    av_get_bytes_per_sample, av_sample_fmt_is_planar, av_samples_get_buffer_size,
};

pub use crate::side_data::*;

/// `AV_NUM_DATA_POINTERS`: the number of `data` planes stored inline.
pub const AV_NUM_DATA_POINTERS: usize = 8;
/// `AV_FRAME_FLAG_CORRUPT`.
pub const AV_FRAME_FLAG_CORRUPT: i32 = 1 << 0;
/// `AV_FRAME_FLAG_DISCARD`.
pub const AV_FRAME_FLAG_DISCARD: i32 = 1 << 2;
/// `AV_FRAME_FLAG_INTERLACED`.
pub const AV_FRAME_FLAG_INTERLACED: i32 = 1 << 3;
/// `AV_FRAME_FLAG_TOP_FIELD_FIRST`.
pub const AV_FRAME_FLAG_TOP_FIELD_FIRST: i32 = 1 << 4;
/// `AV_FRAME_FLAG_LOSSLESS`.
pub const AV_FRAME_FLAG_LOSSLESS: i32 = 1 << 5;
/// `AV_FRAME_FLAG_KEY`.
pub const AV_FRAME_FLAG_KEY: i32 = 1 << 1;

/// `FF_DECODE_ERROR_INVALID_BITSTREAM`.
pub const FF_DECODE_ERROR_INVALID_BITSTREAM: i32 = 1;
/// `FF_DECODE_ERROR_MISSING_REFERENCE`.
pub const FF_DECODE_ERROR_MISSING_REFERENCE: i32 = 2;
/// `FF_DECODE_ERROR_CONCEALMENT_ACTIVE`.
pub const FF_DECODE_ERROR_CONCEALMENT_ACTIVE: i32 = 4;
/// `FF_DECODE_ERROR_DECODE_SLICES`.
pub const FF_DECODE_ERROR_DECODE_SLICES: i32 = 8;

/// `AV_FRAME_CROP_UNALIGNED`: do not keep the crop aligned.
pub const AV_FRAME_CROP_UNALIGNED: i32 = 1 << 0;

/// `ALIGN` from `frame.c`: the default video line and plane alignment.
const FRAME_ALIGN: usize = 64;

/// One populated plane of a frame.
#[derive(Clone, Debug)]
enum Plane {
    /// A range in `Frame::buf` or `Frame::extended_buf`.
    Buffer {
        buffer: usize,
        offset: usize,
        len: usize,
    },
    /// Bytes owned by a non-refcounted frame.
    Owned { data: Vec<u8>, offset: usize },
}

/// `AVFrame`: a decoded audio or video frame.
///
/// The field names match the original. `data`, `buf` and `extended_buf` are
/// private because the descriptors must stay consistent; use [`Self::data()`],
/// [`Self::data_mut()`] and [`Self::set_owned_data()`].
pub struct Frame {
    pub width: i32,
    pub height: i32,
    pub nb_samples: i32,
    pub format: i32,
    pub pict_type: i32,
    pub sample_aspect_ratio: Rational,
    pub pts: i64,
    pub pkt_dts: i64,
    pub time_base: Rational,
    pub quality: i32,
    pub opaque: Option<BufferOpaque>,
    pub repeat_pict: i32,
    pub sample_rate: i32,
    pub flags: i32,
    pub color_range: i32,
    pub color_primaries: i32,
    pub color_trc: i32,
    pub colorspace: i32,
    pub chroma_location: i32,
    pub best_effort_timestamp: i64,
    pub metadata: AVDictionary,
    pub decode_error_flags: i32,
    pub hw_frames_ctx: Option<BufferRef>,
    pub opaque_ref: Option<BufferRef>,
    pub crop_top: usize,
    pub crop_bottom: usize,
    pub crop_left: usize,
    pub crop_right: usize,
    pub ch_layout: AVChannelLayout,
    pub duration: i64,
    pub alpha_mode: i32,
    pub linesize: [i32; AV_NUM_DATA_POINTERS],
    data: [Option<Plane>; AV_NUM_DATA_POINTERS],
    extra_data: Vec<Plane>,
    buf: [Option<BufferRef>; AV_NUM_DATA_POINTERS],
    extended_buf: Vec<Option<BufferRef>>,
    side_data: Vec<FrameSideData>,
    private_ref: Option<BufferOpaque>,
}

/// `AVFrame` in the original's spelling.
pub type AVFrame = Frame;

impl Default for Frame {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            nb_samples: 0,
            format: -1,
            pict_type: 0,
            sample_aspect_ratio: Rational { num: 0, den: 1 },
            pts: AV_NOPTS_VALUE,
            pkt_dts: AV_NOPTS_VALUE,
            time_base: Rational { num: 0, den: 1 },
            quality: 0,
            opaque: None,
            repeat_pict: 0,
            sample_rate: 0,
            flags: 0,
            color_range: AVCOL_RANGE_UNSPECIFIED,
            color_primaries: AVCOL_PRI_UNSPECIFIED,
            color_trc: AVCOL_TRC_UNSPECIFIED,
            colorspace: AVCOL_SPC_UNSPECIFIED,
            chroma_location: AVCHROMA_LOC_UNSPECIFIED,
            best_effort_timestamp: AV_NOPTS_VALUE,
            metadata: AVDictionary::default(),
            decode_error_flags: 0,
            hw_frames_ctx: None,
            opaque_ref: None,
            crop_top: 0,
            crop_bottom: 0,
            crop_left: 0,
            crop_right: 0,
            ch_layout: AVChannelLayout::default(),
            duration: 0,
            alpha_mode: AVALPHA_MODE_UNSPECIFIED,
            linesize: [0; AV_NUM_DATA_POINTERS],
            data: from_fn(|_| None),
            extra_data: Vec::new(),
            buf: from_fn(|_| None),
            extended_buf: Vec::new(),
            side_data: Vec::new(),
            private_ref: None,
        }
    }
}

/// `av_frame_alloc()`: an empty frame with the original's defaults.
#[must_use]
pub fn av_frame_alloc() -> Frame {
    Frame::default()
}

/// `av_frame_free()`: drop the frame and clear the caller's option.
pub fn av_frame_free(frame: &mut Option<Frame>) {
    *frame = None;
}

impl Frame {
    /// A frame configured for a video buffer, the common `format`/`width`/
    /// `height` setup before [`Self::get_buffer()`].
    #[must_use]
    pub fn video(format: i32, width: i32, height: i32) -> Self {
        Self {
            format,
            width,
            height,
            ..Self::default()
        }
    }

    /// A frame configured for an audio buffer.
    #[must_use]
    pub fn audio(format: i32, nb_samples: i32, ch_layout: AVChannelLayout) -> Self {
        Self {
            format,
            nb_samples,
            ch_layout,
            ..Self::default()
        }
    }

    /// The planes this frame exposes, following `av_frame_get_plane_buffer`.
    fn plane(&self, index: usize) -> Option<&Plane> {
        if index < AV_NUM_DATA_POINTERS {
            self.data[index].as_ref()
        } else {
            self.extra_data.get(index - AV_NUM_DATA_POINTERS)
        }
    }

    fn plane_mut(&mut self, index: usize) -> Option<&mut Plane> {
        if index < AV_NUM_DATA_POINTERS {
            self.data[index].as_mut()
        } else {
            self.extra_data.get_mut(index - AV_NUM_DATA_POINTERS)
        }
    }

    /// The buffer that owns plane `index`.
    #[must_use]
    pub fn buffer(&self, index: usize) -> Option<&BufferRef> {
        if index < AV_NUM_DATA_POINTERS {
            self.buf[index].as_ref()
        } else {
            self.extended_buf
                .get(index - AV_NUM_DATA_POINTERS)?
                .as_ref()
        }
    }

    /// The number of populated entries in `buf`, the original's inline array.
    #[must_use]
    pub fn buffer_count(&self) -> usize {
        self.buf.iter().flatten().count()
    }

    /// The number of `extended_buf` entries.
    #[must_use]
    pub fn extended_buffer_count(&self) -> usize {
        self.extended_buf.len()
    }

    /// Whether `extended_data` needs its own array, as for more than eight
    /// audio planes.
    #[must_use]
    pub fn uses_extended_data_array(&self) -> bool {
        !self.extra_data.is_empty()
    }

    fn buffer_mut(&mut self, index: usize) -> Option<&mut BufferRef> {
        if index < AV_NUM_DATA_POINTERS {
            self.buf[index].as_mut()
        } else {
            self.extended_buf
                .get_mut(index - AV_NUM_DATA_POINTERS)?
                .as_mut()
        }
    }

    /// The bytes of one populated plane.
    #[must_use]
    pub fn data(&self, plane: usize) -> Option<&[u8]> {
        match self.plane(plane)? {
            Plane::Buffer {
                buffer,
                offset,
                len,
            } => self.buffer(*buffer)?.data().get(*offset..*offset + *len),
            Plane::Owned { data, offset } => data.get(*offset..),
        }
    }

    /// The bytes of one populated plane, mutably.
    ///
    /// Returns `AVERROR(EINVAL)` if the plane is absent or if its buffer is
    /// shared; use [`Self::make_writable()`] first.
    pub fn data_mut(&mut self, plane: usize) -> Result<&mut [u8], i32> {
        if let Some(Plane::Owned { offset, .. }) = self.plane(plane) {
            let offset = *offset;
            return match self.plane_mut(plane) {
                Some(Plane::Owned { data, .. }) => data.get_mut(offset..).ok_or(AVERROR_EINVAL),
                _ => Err(AVERROR_EINVAL),
            };
        }
        let (buffer, offset, len) = match self.plane(plane).ok_or(AVERROR_EINVAL)? {
            Plane::Buffer {
                buffer,
                offset,
                len,
            } => (*buffer, *offset, *len),
            Plane::Owned { .. } => return Err(AVERROR_EINVAL),
        };
        let data = self.buffer_mut(buffer).ok_or(AVERROR_EINVAL)?.data_mut()?;
        data.get_mut(offset..offset + len).ok_or(AVERROR_EINVAL)
    }

    /// The number of planes the original's `extended_data` exposes.
    #[must_use]
    pub fn plane_count(&self) -> usize {
        if self.nb_samples > 0 {
            if self.ch_layout.nb_channels <= 0 {
                return 0;
            }
            if av_sample_fmt_is_planar(self.format) != 0 {
                self.ch_layout.nb_channels as usize
            } else {
                1
            }
        } else {
            self.data.iter().filter(|plane| plane.is_some()).count()
        }
    }

    /// The line size of one plane.
    #[must_use]
    pub fn line_size(&self, plane: usize) -> i32 {
        self.linesize.get(plane).copied().unwrap_or(0)
    }

    /// The side-data array.
    #[must_use]
    pub fn side_data(&self) -> &[FrameSideData] {
        &self.side_data
    }

    /// The side-data array mutably.
    #[must_use]
    pub fn side_data_mut(&mut self) -> &mut Vec<FrameSideData> {
        &mut self.side_data
    }

    /// Install owned, non-refcounted planes.
    ///
    /// This is the safe equivalent of filling `data` and `linesize` by hand for
    /// a frame with no `buf`.
    pub fn set_owned_data(
        &mut self,
        planes: [Option<Vec<u8>>; AV_NUM_DATA_POINTERS],
        linesize: [i32; AV_NUM_DATA_POINTERS],
    ) {
        self.buf = from_fn(|_| None);
        self.extended_buf.clear();
        self.extra_data.clear();
        self.data = planes.map(|plane| plane.map(|data| Plane::Owned { data, offset: 0 }));
        self.linesize = linesize;
    }

    /// `av_frame_unref()`: release every reference and restore the defaults.
    pub fn unref(&mut self) {
        *self = Self::default();
    }

    /// `av_frame_get_buffer()`: allocate reference-counted planes.
    ///
    /// `align` of zero selects the original's alignment; a negative value is
    /// treated as zero as in the original.
    pub fn get_buffer(&mut self, align: i32) -> Result<(), i32> {
        if self.format < 0 {
            return Err(AVERROR_EINVAL);
        }
        if self.width > 0 && self.height > 0 {
            self.get_video_buffer(align)
        } else if self.nb_samples > 0 && self.ch_layout.check() {
            self.get_audio_buffer_inner(align)
        } else {
            Err(AVERROR_EINVAL)
        }
    }

    fn get_video_buffer(&mut self, align: i32) -> Result<(), i32> {
        self.get_video_buffer_with(align, None)
    }

    fn get_video_buffer_with(
        &mut self,
        align: i32,
        alloc: Option<&mut dyn FnMut(usize) -> Result<BufferRef, i32>>,
    ) -> Result<(), i32> {
        let result = self.get_video_buffer_inner(align, alloc);
        if result.is_err() {
            self.unref();
        }
        result
    }

    fn get_video_buffer_inner(
        &mut self,
        align: i32,
        alloc: Option<&mut dyn FnMut(usize) -> Result<BufferRef, i32>>,
    ) -> Result<(), i32> {
        av_pix_fmt_desc_get(self.format).ok_or(AVERROR_EINVAL)?;
        av_image_check_size(self.width as u32, self.height as u32)?;
        let align = if align <= 0 {
            FRAME_ALIGN as i32
        } else {
            align
        };
        let align = align as usize;
        let plane_padding = FRAME_ALIGN.max(align);

        if self.linesize[0] == 0 {
            let mut step = 1i32;
            while step <= align as i32 {
                let line_width = ffalign(self.width, step).ok_or(AVERROR_EINVAL)?;
                let lines = av_image_fill_linesizes(self.format, line_width)?;
                self.linesize[..4].copy_from_slice(&lines);
                if self.linesize[0] & (align as i32 - 1) == 0 {
                    break;
                }
                if step >= align as i32 {
                    break;
                }
                step = step.saturating_mul(2);
            }
            for linesize in &mut self.linesize[..4] {
                if *linesize == 0 {
                    break;
                }
                *linesize = ffalign(*linesize, align as i32).ok_or(AVERROR_EINVAL)?;
            }
        }

        let linesizes: [i64; 4] = from_fn(|i| i64::from(self.linesize[i]));
        let padded_height = ffalign(self.height, 32).ok_or(AVERROR_EINVAL)?;
        let sizes = av_image_fill_plane_sizes(self.format, padded_height, &linesizes)?;

        let mut total = 4usize
            .checked_mul(plane_padding)
            .and_then(|value| value.checked_add(4usize.checked_mul(align)?))
            .ok_or(AVERROR_EINVAL)?;
        for size in sizes {
            total = total.checked_add(size).ok_or(AVERROR_EINVAL)?;
        }

        let buffer = match alloc {
            Some(alloc) => alloc(total)?,
            None => av_buffer_alloc(total)?,
        };
        let base = buffer.data().as_ptr() as usize;
        let aligned = align_up(base, align).ok_or(AVERROR_EINVAL)?;
        let base_offset = aligned - base;
        let mut cumulative = 0usize;
        let mut planes: [Option<Plane>; 4] = from_fn(|_| None);

        for (i, size) in sizes.iter().enumerate() {
            if *size == 0 {
                continue;
            }
            let raw = base_offset
                .checked_add(cumulative)
                .and_then(|value| value.checked_add(i.checked_mul(plane_padding)?))
                .ok_or(AVERROR_EINVAL)?;
            let pointer = base.checked_add(raw).ok_or(AVERROR_EINVAL)?;
            let offset = align_up(pointer, align).ok_or(AVERROR_EINVAL)? - base;
            if offset.checked_add(*size).ok_or(AVERROR_EINVAL)? > total {
                return Err(AVERROR_EINVAL);
            }
            planes[i] = Some(Plane::Buffer {
                buffer: 0,
                offset,
                len: *size,
            });
            cumulative += *size;
        }

        self.buf = from_fn(|_| None);
        self.buf[0] = Some(buffer);
        self.data = from_fn(|i| if i < 4 { planes[i].take() } else { None });
        self.extra_data.clear();
        self.extended_buf.clear();
        Ok(())
    }

    fn get_audio_buffer_inner(&mut self, align: i32) -> Result<(), i32> {
        let planar = av_sample_fmt_is_planar(self.format);
        let channels = self.ch_layout.nb_channels;
        let planes = if planar != 0 { channels } else { 1 };
        if planes <= 0 {
            return Err(AVERROR_EINVAL);
        }

        if self.linesize[0] == 0 {
            let mut linesize = 0i32;
            let ret = av_samples_get_buffer_size(
                Some(&mut linesize),
                channels,
                self.nb_samples,
                self.format,
                align,
            );
            if ret < 0 {
                return Err(ret);
            }
            self.linesize[0] = linesize;
        }
        let align = if align <= 0 {
            FRAME_ALIGN as i32
        } else {
            align
        };
        let align = align as usize;
        if self.linesize[0] < 0 {
            return Err(AVERROR_EINVAL);
        }
        let plane_size = (self.linesize[0] as usize)
            .checked_add(align)
            .ok_or(AVERROR_EINVAL)?;

        self.buf = from_fn(|_| None);
        self.extended_buf.clear();
        self.data = from_fn(|_| None);
        self.extra_data.clear();
        let extra_count = (planes as usize).saturating_sub(AV_NUM_DATA_POINTERS);
        if extra_count > 0 {
            self.extended_buf
                .try_reserve_exact(extra_count)
                .map_err(|_| AVERROR_ENOMEM)?;
        }
        let mut extra = Vec::new();
        if extra_count > 0 {
            extra
                .try_reserve_exact(extra_count)
                .map_err(|_| AVERROR_ENOMEM)?;
        }

        for i in 0..planes as usize {
            let buffer = match av_buffer_alloc(plane_size) {
                Ok(buffer) => buffer,
                Err(error) => {
                    self.unref();
                    return Err(error);
                }
            };
            let base = buffer.data().as_ptr() as usize;
            let offset = align_up(base, align).ok_or(AVERROR_EINVAL)? - base;
            let plane = Plane::Buffer {
                buffer: i,
                offset,
                len: self.linesize[0] as usize,
            };
            if i < AV_NUM_DATA_POINTERS {
                self.buf[i] = Some(buffer);
                self.data[i] = Some(plane);
            } else {
                self.extended_buf.push(Some(buffer));
                extra.push(plane);
            }
        }
        self.extra_data = extra;
        Ok(())
    }

    /// `av_frame_is_writable()`: every buffer is unique and not read-only.
    #[must_use]
    pub fn is_writable(&self) -> bool {
        if self.buf[0].is_none() {
            return false;
        }
        let mut writable = true;
        for buffer in self.buf.iter().flatten() {
            writable &= av_buffer_is_writable(buffer);
        }
        for buffer in self.extended_buf.iter().flatten() {
            writable &= av_buffer_is_writable(buffer);
        }
        writable
    }

    /// `av_frame_make_writable()`: copy the frame if any buffer is shared.
    pub fn make_writable(&mut self) -> Result<(), i32> {
        if self.is_writable() {
            return Ok(());
        }
        if self.hw_frames_ctx.is_some() {
            return Err(AVERROR_ENOSYS);
        }

        let mut tmp = Frame {
            format: self.format,
            width: self.width,
            height: self.height,
            nb_samples: self.nb_samples,
            ch_layout: self.ch_layout.copy_layout(),
            ..Frame::default()
        };
        tmp.get_buffer(0)?;
        av_frame_copy(&mut tmp, self)?;
        av_frame_copy_props(&mut tmp, self)?;
        self.unref();
        *self = tmp;
        Ok(())
    }
}

fn ffalign(value: i32, align: i32) -> Option<i32> {
    if !(1..=i32::MAX).contains(&align) {
        return None;
    }
    let result = value.wrapping_add(align).wrapping_sub(1) & !(align - 1);
    (result >= 0).then_some(result)
}

fn align_up(value: usize, align: usize) -> Option<usize> {
    if align == 0 {
        return None;
    }
    Some(value.checked_add(align - 1)? & !(align - 1))
}

fn ceil_rshift(value: usize, shift: u32) -> usize {
    if shift == 0 {
        value
    } else {
        (value + (1usize << shift) - 1) >> shift
    }
}

/// `ff_frame_get_video_buffer()`: allocate video planes with `alloc`.
pub fn ff_frame_get_video_buffer(
    frame: &mut Frame,
    align: i32,
    alloc: Option<&mut dyn FnMut(usize) -> Result<BufferRef, i32>>,
) -> Result<(), i32> {
    frame.get_video_buffer_with(align, alloc)
}

/// `av_frame_get_buffer()`.
pub fn av_frame_get_buffer(frame: &mut Frame, align: i32) -> Result<(), i32> {
    frame.get_buffer(align)
}

/// `av_frame_unref()`.
pub fn av_frame_unref(frame: &mut Frame) {
    frame.unref();
}

/// `av_frame_move_ref()`: move every reference from `src` to `dst`.
pub fn av_frame_move_ref(dst: &mut Frame, src: &mut Frame) {
    let moved = std::mem::take(src);
    *dst = moved;
}

/// `av_frame_is_writable()`.
#[must_use]
pub fn av_frame_is_writable(frame: &Frame) -> bool {
    frame.is_writable()
}

/// `av_frame_make_writable()`.
pub fn av_frame_make_writable(frame: &mut Frame) -> Result<(), i32> {
    frame.make_writable()
}

fn frame_copy_props(dst: &mut Frame, src: &Frame, force_copy: bool) -> Result<(), i32> {
    let result = frame_copy_props_inner(dst, src, force_copy);
    if result.is_err() {
        dst.side_data.clear();
    }
    result
}

fn frame_copy_props_inner(dst: &mut Frame, src: &Frame, force_copy: bool) -> Result<(), i32> {
    dst.pict_type = src.pict_type;
    dst.sample_aspect_ratio = src.sample_aspect_ratio;
    dst.crop_top = src.crop_top;
    dst.crop_bottom = src.crop_bottom;
    dst.crop_left = src.crop_left;
    dst.crop_right = src.crop_right;
    dst.pts = src.pts;
    dst.duration = src.duration;
    dst.repeat_pict = src.repeat_pict;
    dst.sample_rate = src.sample_rate;
    dst.opaque = src.opaque.clone();
    dst.pkt_dts = src.pkt_dts;
    dst.time_base = src.time_base;
    dst.quality = src.quality;
    dst.best_effort_timestamp = src.best_effort_timestamp;
    dst.flags = src.flags;
    dst.decode_error_flags = src.decode_error_flags;
    dst.color_primaries = src.color_primaries;
    dst.color_trc = src.color_trc;
    dst.colorspace = src.colorspace;
    dst.color_range = src.color_range;
    dst.chroma_location = src.chroma_location;
    dst.alpha_mode = src.alpha_mode;

    av_dict_copy(&mut dst.metadata, &src.metadata, 0);

    for source in &src.side_data {
        if source.type_ == AV_FRAME_DATA_PANSCAN
            && (src.width != dst.width || src.height != dst.height)
        {
            continue;
        }
        let mut entry = if force_copy {
            let mut buf = av_buffer_alloc(source.size())?;
            buf.data_mut()?.copy_from_slice(source.data());
            FrameSideData::new(source.type_, buf, 0, source.size())
        } else {
            let buffer = av_buffer_ref(source.buffer());
            let size = buffer.size();
            FrameSideData::new(source.type_, buffer, 0, size)
        };
        av_dict_copy(&mut entry.metadata, &source.metadata, 0);
        if dst.side_data.try_reserve(1).is_err() {
            dst.side_data.clear();
            return Err(AVERROR_ENOMEM);
        }
        dst.side_data.push(entry);
    }

    dst.private_ref = src.private_ref.clone();
    av_buffer_replace(&mut dst.opaque_ref, src.opaque_ref.as_ref());
    Ok(())
}

/// `av_frame_copy_props()`: copy metadata and side data, forcing copies.
pub fn av_frame_copy_props(dst: &mut Frame, src: &Frame) -> Result<(), i32> {
    frame_copy_props(dst, src, true)
}

/// `av_frame_ref()`: reference `src`'s buffers into the clean frame `dst`.
pub fn av_frame_ref(dst: &mut Frame, src: &Frame) -> Result<(), i32> {
    if dst.width != 0
        || dst.height != 0
        || dst.ch_layout.nb_channels != 0
        || dst.ch_layout.order != AVChannelOrder::Unspec
    {
        return Err(AVERROR_EINVAL);
    }

    dst.format = src.format;
    dst.width = src.width;
    dst.height = src.height;
    dst.nb_samples = src.nb_samples;
    dst.ch_layout = src.ch_layout.copy_layout();

    let result = frame_ref_inner(dst, src);
    if result.is_err() {
        dst.unref();
    }
    result
}

fn frame_ref_inner(dst: &mut Frame, src: &Frame) -> Result<(), i32> {
    frame_copy_props(dst, src, false)?;

    if src.buf[0].is_none() {
        dst.get_buffer(0)?;
        return av_frame_copy(dst, src);
    }

    for i in 0..AV_NUM_DATA_POINTERS {
        if let Some(buffer) = &src.buf[i] {
            dst.buf[i] = Some(av_buffer_ref(buffer));
        }
    }
    if !src.extended_buf.is_empty() {
        dst.extended_buf
            .try_reserve_exact(src.extended_buf.len())
            .map_err(|_| AVERROR_ENOMEM)?;
        for buffer in &src.extended_buf {
            dst.extended_buf.push(buffer.as_ref().map(av_buffer_ref));
        }
    }
    dst.hw_frames_ctx = src.hw_frames_ctx.as_ref().map(av_buffer_ref);
    dst.data = src.data.clone();
    dst.extra_data = src.extra_data.clone();
    dst.linesize = src.linesize;
    Ok(())
}

/// `av_frame_replace()`: make `dst` a reference to `src`, replacing its content.
pub fn av_frame_replace(dst: &mut Frame, src: &Frame) -> Result<(), i32> {
    if std::ptr::eq(dst as *const Frame, src as *const Frame) {
        return Err(AVERROR_EINVAL);
    }

    let result = frame_replace_inner(dst, src);
    if result.is_err() {
        dst.unref();
    }
    result
}

fn frame_replace_inner(dst: &mut Frame, src: &Frame) -> Result<(), i32> {
    if src.buf[0].is_none() && src.data.iter().any(Option::is_some) && src.extra_data.is_empty() {
        dst.unref();
        return av_frame_ref(dst, src);
    }

    let has_owned_data = src.data.iter().any(Option::is_some) || !src.extra_data.is_empty();
    dst.format = src.format;
    dst.width = src.width;
    dst.height = src.height;
    dst.nb_samples = src.nb_samples;
    dst.ch_layout = src.ch_layout.copy_layout();
    dst.side_data.clear();
    dst.metadata = AVDictionary::default();
    frame_copy_props(dst, src, false)?;

    for i in 0..AV_NUM_DATA_POINTERS {
        av_buffer_replace(&mut dst.buf[i], src.buf[i].as_ref());
    }
    if src.extended_buf.is_empty() {
        dst.extended_buf.clear();
    } else {
        let mut extended = Vec::new();
        extended
            .try_reserve_exact(src.extended_buf.len())
            .map_err(|_| AVERROR_ENOMEM)?;
        for buffer in &src.extended_buf {
            extended.push(buffer.as_ref().map(av_buffer_ref));
        }
        dst.extended_buf = extended;
    }
    av_buffer_replace(&mut dst.hw_frames_ctx, src.hw_frames_ctx.as_ref());

    if has_owned_data && src.buf[0].is_none() {
        dst.data = from_fn(|_| None);
        dst.extra_data.clear();
        dst.linesize = src.linesize;
        dst.get_buffer(0)?;
        return av_frame_copy(dst, src);
    }

    dst.data = src.data.clone();
    dst.extra_data = src.extra_data.clone();
    dst.linesize = src.linesize;
    Ok(())
}

/// `av_frame_clone()`: a new frame that references `src`'s data.
pub fn av_frame_clone(src: &Frame) -> Result<Frame, i32> {
    let mut frame = Frame::default();
    av_frame_ref(&mut frame, src)?;
    Ok(frame)
}

fn frame_copy_video(dst: &mut Frame, src: &Frame) -> Result<(), i32> {
    if dst.width < src.width || dst.height < src.height {
        return Err(AVERROR_EINVAL);
    }
    if src.hw_frames_ctx.is_some() || dst.hw_frames_ctx.is_some() {
        return Err(AVERROR_ENOSYS);
    }

    let desc = av_pix_fmt_desc_get(dst.format).ok_or(AVERROR_EINVAL)?;
    let planes = av_pix_fmt_count_planes(dst.format)? as usize;
    for plane in 0..planes {
        if src.data(plane).is_none() || dst.data(plane).is_none() {
            return Err(AVERROR_EINVAL);
        }
    }

    if desc.flags & AV_PIX_FMT_FLAG_PAL != 0 {
        let width = usize::try_from(src.width).map_err(|_| AVERROR_EINVAL)?;
        let height = usize::try_from(src.height).map_err(|_| AVERROR_EINVAL)?;
        let src_linesize = usize::try_from(src.linesize[0]).map_err(|_| AVERROR_EINVAL)?;
        let dst_linesize = usize::try_from(dst.linesize[0]).map_err(|_| AVERROR_EINVAL)?;
        let src_plane = src.data(0).ok_or(AVERROR_EINVAL)?;
        let dst_plane = dst.data_mut(0)?;
        for row in 0..height {
            let source = row * src_linesize;
            let destination = row * dst_linesize;
            let source = source..source + width;
            let destination = destination..destination + width;
            let source = src_plane.get(source.clone()).ok_or(AVERROR_EINVAL)?;
            let destination = dst_plane
                .get_mut(destination.clone())
                .ok_or(AVERROR_EINVAL)?;
            destination.copy_from_slice(source);
        }
        if let (Some(src_palette), Ok(dst_palette)) = (src.data(1), dst.data_mut(1)) {
            let size = src_palette.len().min(dst_palette.len()).min(1024);
            dst_palette[..size].copy_from_slice(&src_palette[..size]);
        }
        return Ok(());
    }

    for plane in 0..planes {
        let byte_width = av_image_get_linesize(dst.format, src.width, plane as i32)?;
        let byte_width = usize::try_from(byte_width).map_err(|_| AVERROR_EINVAL)?;
        let rows = if plane == 1 || plane == 2 {
            ceil_rshift(
                usize::try_from(src.height).map_err(|_| AVERROR_EINVAL)?,
                u32::from(desc.log2_chroma_h),
            )
        } else {
            usize::try_from(src.height).map_err(|_| AVERROR_EINVAL)?
        };
        let src_linesize = usize::try_from(src.linesize[plane]).map_err(|_| AVERROR_EINVAL)?;
        let dst_linesize = usize::try_from(dst.linesize[plane]).map_err(|_| AVERROR_EINVAL)?;
        let source = src.data(plane).ok_or(AVERROR_EINVAL)?;
        let destination = dst.data_mut(plane)?;
        for row in 0..rows {
            let source_start = row * src_linesize;
            let destination_start = row * dst_linesize;
            let source_range = source_start..source_start + byte_width;
            let destination_range = destination_start..destination_start + byte_width;
            let source_slice = source.get(source_range).ok_or(AVERROR_EINVAL)?;
            let destination_slice = destination
                .get_mut(destination_range)
                .ok_or(AVERROR_EINVAL)?;
            destination_slice.copy_from_slice(source_slice);
        }
    }
    Ok(())
}

fn frame_copy_audio(dst: &mut Frame, src: &Frame) -> Result<(), i32> {
    if dst.nb_samples != src.nb_samples || dst.ch_layout != src.ch_layout {
        return Err(AVERROR_EINVAL);
    }
    let channels = dst.ch_layout.nb_channels;
    if channels <= 0 {
        return Err(AVERROR_EINVAL);
    }
    let planar = av_sample_fmt_is_planar(dst.format) != 0;
    let planes = if planar { channels as usize } else { 1 };
    let bytes = av_get_bytes_per_sample(dst.format);
    if bytes <= 0 {
        return Err(AVERROR_EINVAL);
    }
    let samples = dst.nb_samples as usize;
    let plane_size = samples
        .checked_mul(bytes as usize)
        .and_then(|size| {
            if planar {
                Some(size)
            } else {
                size.checked_mul(channels as usize)
            }
        })
        .ok_or(AVERROR_EINVAL)?;

    for plane in 0..planes {
        let source = src.data(plane).ok_or(AVERROR_EINVAL)?;
        let destination = dst.data_mut(plane)?;
        if source.len() < plane_size || destination.len() < plane_size {
            return Err(AVERROR_EINVAL);
        }
        destination[..plane_size].copy_from_slice(&source[..plane_size]);
    }
    Ok(())
}

/// `av_frame_copy()`: copy the plane bytes into a writable frame of the same
/// format.
pub fn av_frame_copy(dst: &mut Frame, src: &Frame) -> Result<(), i32> {
    if dst.format != src.format || dst.format < 0 {
        return Err(AVERROR_EINVAL);
    }
    if dst.width > 0 && dst.height > 0 {
        frame_copy_video(dst, src)
    } else if dst.nb_samples > 0 && dst.ch_layout.check() {
        frame_copy_audio(dst, src)
    } else {
        Err(AVERROR_EINVAL)
    }
}

/// `av_frame_get_plane_buffer()`: the buffer that contains `plane`.
#[must_use]
pub fn av_frame_get_plane_buffer(frame: &Frame, plane: i32) -> Option<&BufferRef> {
    let plane = usize::try_from(plane).ok()?;
    let max_planes = if frame.nb_samples > 0 {
        frame.plane_count()
    } else {
        4
    };
    if plane >= max_planes {
        return None;
    }
    match frame.plane(plane)? {
        Plane::Buffer { buffer, .. } => frame.buffer(*buffer),
        Plane::Owned { .. } => None,
    }
}

fn calc_cropping_offsets(frame: &Frame, desc: &AVPixFmtDescriptor) -> Result<[i64; 4], i32> {
    let mut offsets = [0i64; 4];
    for i in 0..4 {
        if frame.data[i].is_none() {
            break;
        }
        if desc.flags & AV_PIX_FMT_FLAG_PAL != 0 && i == 1 {
            offsets[i] = 0;
            break;
        }
        let shift_x = if i == 1 || i == 2 {
            u32::from(desc.log2_chroma_w)
        } else {
            0
        };
        let shift_y = if i == 1 || i == 2 {
            u32::from(desc.log2_chroma_h)
        } else {
            0
        };
        let component = desc
            .comp
            .iter()
            .take(usize::from(desc.nb_components))
            .find(|component| component.plane as usize == i)
            .ok_or(AVERROR_BUG)?;
        let rows = (frame.crop_top >> shift_y) as i64;
        let columns = (frame.crop_left >> shift_x) as i64;
        offsets[i] = rows
            .checked_mul(i64::from(frame.linesize[i]))
            .and_then(|value| value.checked_add(columns.checked_mul(i64::from(component.step))?))
            .ok_or(AVERROR_EINVAL)?;
    }
    Ok(offsets)
}

fn plane_length_after_crop(
    plane: usize,
    height: usize,
    frame: &Frame,
    desc: &AVPixFmtDescriptor,
) -> Result<usize, i32> {
    if desc.flags & AV_PIX_FMT_FLAG_PAL != 0 {
        if plane == 0 {
            return (frame.linesize[0] as usize)
                .checked_mul(height)
                .ok_or(AVERROR_EINVAL);
        }
        return if plane == 1 { Ok(1024) } else { Ok(0) };
    }
    let rows = if plane == 1 || plane == 2 {
        ceil_rshift(height, u32::from(desc.log2_chroma_h))
    } else {
        height
    };
    (frame.linesize[plane] as usize)
        .checked_mul(rows)
        .ok_or(AVERROR_EINVAL)
}

/// `av_frame_apply_cropping()`: crop the frame in place.
///
/// Returns `AVERROR(ERANGE)` for crops that do not fit, and
/// `AVERROR(ENOSYS)`-free software behavior; bitstream and hardware frames
/// only drop the right and bottom crop, as the original does.
pub fn av_frame_apply_cropping(frame: &mut Frame, flags: i32) -> Result<(), i32> {
    if !(frame.width > 0 && frame.height > 0) {
        return Err(AVERROR_EINVAL);
    }
    let width = frame.width as usize;
    let height = frame.height as usize;
    if frame.crop_right >= width
        || frame.crop_left >= width - frame.crop_right
        || frame.crop_bottom >= height
        || frame.crop_top >= height - frame.crop_bottom
    {
        return Err(AVERROR_ERANGE);
    }

    let desc = av_pix_fmt_desc_get(frame.format).ok_or(AVERROR_BUG)?;
    if desc.flags & (AV_PIX_FMT_FLAG_BITSTREAM | AV_PIX_FMT_FLAG_HWACCEL) != 0 {
        frame.width -= frame.crop_right as i32;
        frame.height -= frame.crop_bottom as i32;
        frame.crop_right = 0;
        frame.crop_bottom = 0;
        return Ok(());
    }

    let mut offsets = calc_cropping_offsets(frame, desc)?;

    if flags & AV_FRAME_CROP_UNALIGNED == 0 {
        let log2_crop_align = if frame.crop_left != 0 {
            frame.crop_left.trailing_zeros()
        } else {
            u32::MAX
        };
        let mut min_log2_align = u32::MAX;
        for offset in &offsets {
            if *offset != 0 {
                min_log2_align = min_log2_align.min((*offset as u64).trailing_zeros());
            }
        }
        if min_log2_align < 5 && log2_crop_align != u32::MAX {
            let shift = 5 + log2_crop_align - min_log2_align;
            if let Some(bit) = 1usize.checked_shl(shift) {
                frame.crop_left &= !(bit - 1);
                offsets = calc_cropping_offsets(frame, desc)?;
            }
        }
    }

    let new_width = width - (frame.crop_left + frame.crop_right);
    let new_height = height - (frame.crop_top + frame.crop_bottom);
    let mut lengths = [0usize; 4];
    let mut count = 0usize;
    for (i, length) in lengths.iter_mut().enumerate() {
        if frame.data[i].is_none() {
            break;
        }
        *length = plane_length_after_crop(i, new_height, frame, desc)?;
        count = i + 1;
    }

    let mut buffer_updates = Vec::new();
    let mut owned_updates = Vec::new();
    for (i, offset) in offsets.iter().take(count).enumerate() {
        let offset = usize::try_from(*offset).map_err(|_| AVERROR_EINVAL)?;
        match &frame.data[i] {
            Some(Plane::Buffer {
                buffer,
                offset: plane_offset,
                ..
            }) => {
                let new_offset = plane_offset.checked_add(offset).ok_or(AVERROR_EINVAL)?;
                let buffer_size = frame.buffer(*buffer).ok_or(AVERROR_EINVAL)?.size();
                if new_offset.checked_add(lengths[i]).ok_or(AVERROR_EINVAL)? > buffer_size {
                    return Err(AVERROR_EINVAL);
                }
                buffer_updates.push((i, new_offset, lengths[i]));
            }
            Some(Plane::Owned {
                data,
                offset: plane_offset,
            }) => {
                let new_offset = plane_offset.checked_add(offset).ok_or(AVERROR_EINVAL)?;
                if new_offset > data.len() {
                    return Err(AVERROR_EINVAL);
                }
                owned_updates.push((i, new_offset));
            }
            None => return Err(AVERROR_EINVAL),
        }
    }
    for (i, offset, length) in buffer_updates {
        if let Some(Plane::Buffer {
            offset: plane_offset,
            len,
            ..
        }) = frame.plane_mut(i)
        {
            *plane_offset = offset;
            *len = length;
        }
    }
    for (i, offset) in owned_updates {
        if let Some(Plane::Owned {
            offset: plane_offset,
            ..
        }) = frame.plane_mut(i)
        {
            *plane_offset = offset;
        }
    }

    frame.width = new_width as i32;
    frame.height = new_height as i32;
    frame.crop_left = 0;
    frame.crop_right = 0;
    frame.crop_top = 0;
    frame.crop_bottom = 0;
    Ok(())
}

/// `av_frame_new_side_data_from_buf()`.
pub fn av_frame_new_side_data_from_buf(
    frame: &mut Frame,
    type_: i32,
    buf: BufferRef,
) -> Result<&mut FrameSideData, i32> {
    ff_frame_side_data_add_from_buf(&mut frame.side_data, type_, buf)
}

/// `av_frame_new_side_data()`.
pub fn av_frame_new_side_data(
    frame: &mut Frame,
    type_: i32,
    size: usize,
) -> Result<&mut FrameSideData, i32> {
    let buf = av_buffer_alloc(size)?;
    ff_frame_side_data_add_from_buf(&mut frame.side_data, type_, buf)
}

/// `av_frame_get_side_data()`.
#[must_use]
pub fn av_frame_get_side_data(frame: &Frame, type_: i32) -> Option<&FrameSideData> {
    av_frame_side_data_get(&frame.side_data, type_)
}

/// `av_frame_remove_side_data()`.
pub fn av_frame_remove_side_data(frame: &mut Frame, type_: i32) {
    av_frame_side_data_remove(&mut frame.side_data, type_);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pixfmt::{AV_PIX_FMT_RGB24, AV_PIX_FMT_YUV420P, AV_PIX_FMT_YUVA420P};
    use crate::samplefmt::{AV_SAMPLE_FMT_FLTP, AV_SAMPLE_FMT_S16};

    #[test]
    fn defaults_match_get_frame_defaults() {
        let frame = Frame::default();
        assert_eq!(frame.format, -1);
        assert_eq!(frame.pts, AV_NOPTS_VALUE);
        assert_eq!(frame.pkt_dts, AV_NOPTS_VALUE);
        assert_eq!(frame.best_effort_timestamp, AV_NOPTS_VALUE);
        assert_eq!(frame.time_base, Rational { num: 0, den: 1 });
        assert_eq!(frame.sample_aspect_ratio, Rational { num: 0, den: 1 });
        assert_eq!(frame.ch_layout.order, AVChannelOrder::Unspec);
        assert_eq!(frame.ch_layout.nb_channels, 0);
        assert_eq!(frame.color_range, AVCOL_RANGE_UNSPECIFIED);
        assert_eq!(frame.alpha_mode, AVALPHA_MODE_UNSPECIFIED);
        assert!(!frame.is_writable());
        assert!(frame.data(0).is_none());
    }

    #[test]
    fn video_buffer_has_aligned_planes_and_is_writable() {
        let mut frame = Frame {
            format: AV_PIX_FMT_YUV420P,
            width: 64,
            height: 48,
            ..Frame::default()
        };
        frame.get_buffer(0).unwrap();
        assert_eq!(frame.width, 64);
        assert_eq!(frame.height, 48);
        assert!(frame.is_writable());
        assert_eq!(frame.plane_count(), 3);
        assert_eq!(
            frame.data(0).unwrap().len(),
            frame.linesize[0] as usize * 64
        );
        assert_eq!(frame.data(0).unwrap().as_ptr() as usize % FRAME_ALIGN, 0);
        assert_eq!(
            frame.buffer(0).unwrap().data().len(),
            frame.buffer(0).unwrap().size()
        );

        let mut copy = av_frame_clone(&frame).unwrap();
        assert_eq!(copy.data(0), frame.data(0));
        assert!(!copy.is_writable());
        assert!(copy.make_writable().is_ok());
        assert!(copy.is_writable());
        copy.data_mut(0).unwrap()[0] = 7;
        assert_ne!(frame.data(0).unwrap()[0], 7);
    }

    #[test]
    fn rgb_buffer_copies_and_crops() {
        let mut frame = Frame {
            format: AV_PIX_FMT_RGB24,
            width: 5,
            height: 4,
            ..Frame::default()
        };
        frame.get_buffer(0).unwrap();
        for y in 0..4 {
            for x in 0..5 {
                let index = y * frame.linesize[0] as usize + x * 3;
                frame.data_mut(0).unwrap()[index..index + 3]
                    .copy_from_slice(&[x as u8, y as u8, 9]);
            }
        }
        let mut copy = Frame {
            format: AV_PIX_FMT_RGB24,
            width: 8,
            height: 6,
            ..Frame::default()
        };
        copy.get_buffer(0).unwrap();
        av_frame_copy(&mut copy, &frame).unwrap();
        assert_eq!(&copy.data(0).unwrap()[..6], &[0, 0, 9, 1, 0, 9]);

        let mut cropped = av_frame_clone(&frame).unwrap();
        cropped.crop_left = 1;
        cropped.crop_top = 1;
        cropped.crop_right = 1;
        cropped.crop_bottom = 1;
        av_frame_apply_cropping(&mut cropped, AV_FRAME_CROP_UNALIGNED).unwrap();
        assert_eq!((cropped.width, cropped.height), (3, 2));
        assert_eq!(&cropped.data(0).unwrap()[..3], &[1, 1, 9]);
    }

    #[test]
    fn audio_buffer_has_one_buffer_per_plane() {
        let mut frame = Frame {
            format: AV_SAMPLE_FMT_FLTP,
            nb_samples: 32,
            sample_rate: 48000,
            ch_layout: AVChannelLayout {
                order: AVChannelOrder::Native,
                nb_channels: 2,
                mask: 0x3,
                map: Vec::new(),
            },
            ..Frame::default()
        };
        frame.get_buffer(0).unwrap();
        assert_eq!(frame.plane_count(), 2);
        assert_eq!(frame.linesize[0], 32 * 4);
        assert_eq!(frame.data(0).unwrap().len(), 32 * 4);
        assert_eq!(frame.data(1).unwrap().len(), 32 * 4);
        assert!(frame.is_writable());

        let mut copy = av_frame_clone(&frame).unwrap();
        copy.make_writable().unwrap();
        copy.data_mut(1).unwrap()[0] = 1;
        assert_eq!(frame.data(1).unwrap()[0], 0);

        let mut packed = Frame {
            format: AV_SAMPLE_FMT_S16,
            nb_samples: 16,
            ch_layout: AVChannelLayout {
                order: AVChannelOrder::Native,
                nb_channels: 2,
                mask: 0x3,
                map: Vec::new(),
            },
            ..Frame::default()
        };
        packed.get_buffer(0).unwrap();
        assert_eq!(packed.plane_count(), 1);
        assert_eq!(packed.data(0).unwrap().len(), 32 * 2 * 2);
    }

    #[test]
    fn ref_replace_and_move_keep_buffers_safe() {
        let mut source = Frame {
            format: AV_PIX_FMT_YUVA420P,
            width: 4,
            height: 4,
            ..Frame::default()
        };
        source.get_buffer(0).unwrap();
        source.data_mut(0).unwrap().fill(3);

        let mut reference = Frame::default();
        av_frame_ref(&mut reference, &source).unwrap();
        assert_eq!(reference.data(0), source.data(0));
        assert_eq!(reference.data(3), source.data(3));

        let mut target = Frame {
            format: AV_PIX_FMT_YUVA420P,
            width: 2,
            height: 2,
            ..Frame::default()
        };
        target.get_buffer(0).unwrap();
        av_frame_replace(&mut target, &source).unwrap();
        assert_eq!(target.data(0), source.data(0));
        assert_eq!(target.width, 4);

        let mut moved = Frame::default();
        av_frame_move_ref(&mut moved, &mut source);
        assert_eq!(moved.data(0), reference.data(0));
        assert_eq!(source.format, -1);
        assert!(source.data(0).is_none());
    }

    #[test]
    fn non_refcounted_frames_are_copied_on_ref() {
        let mut frame = Frame {
            format: AV_PIX_FMT_RGB24,
            width: 2,
            height: 2,
            linesize: [6, 0, 0, 0, 0, 0, 0, 0],
            ..Frame::default()
        };
        frame.set_owned_data(
            [
                Some(vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]),
                None,
                None,
                None,
                None,
                None,
                None,
                None,
            ],
            [6, 0, 0, 0, 0, 0, 0, 0],
        );
        assert!(!frame.is_writable());
        let copy = av_frame_clone(&frame).unwrap();
        assert_eq!(&copy.data(0).unwrap()[..6], &[1, 2, 3, 4, 5, 6]);
        let second_row = copy.linesize[0] as usize;
        assert_eq!(
            &copy.data(0).unwrap()[second_row..second_row + 6],
            &[7, 8, 9, 10, 11, 12]
        );
        assert!(copy.is_writable());
        assert_ne!(
            copy.buffer(0).unwrap().data().as_ptr(),
            frame.data(0).unwrap().as_ptr()
        );
    }

    #[test]
    fn side_data_paths_match_the_frame_wrappers() {
        let mut frame = Frame::default();
        av_frame_new_side_data(&mut frame, 1, 4)
            .unwrap()
            .data_mut()
            .unwrap()[0] = 1;
        assert_eq!(
            av_frame_get_side_data(&frame, 1).unwrap().data(),
            &[1, 0, 0, 0]
        );
        let mut buffer = Some(av_buffer_alloc(8).unwrap());
        buffer.as_mut().unwrap().data_mut().unwrap()[0] = 2;
        av_frame_side_data_add(&mut frame.side_data, 2, &mut buffer, 0).unwrap();
        assert!(buffer.is_none());
        assert_eq!(frame.side_data().len(), 2);

        let mut copy = Frame::default();
        av_frame_copy_props(&mut copy, &frame).unwrap();
        assert_eq!(copy.side_data().len(), 2);
        assert_eq!(copy.side_data()[0].data(), &[1, 0, 0, 0]);
        assert_ne!(
            copy.side_data()[0].buffer().data().as_ptr(),
            frame.side_data()[0].buffer().data().as_ptr()
        );
        av_frame_remove_side_data(&mut copy, 1);
        assert_eq!(copy.side_data().len(), 1);
    }

    #[test]
    fn cropping_rejects_out_of_range_and_keeps_alignment() {
        let mut frame = Frame {
            format: AV_PIX_FMT_YUV420P,
            width: 16,
            height: 16,
            ..Frame::default()
        };
        frame.get_buffer(0).unwrap();
        frame.crop_left = 2;
        frame.crop_top = 2;
        frame.crop_right = 4;
        frame.crop_bottom = 4;
        av_frame_apply_cropping(&mut frame, 0).unwrap();
        assert_eq!((frame.width, frame.height), (12, 10));
        assert_eq!(frame.crop_left, 0);

        let mut invalid = Frame {
            width: 4,
            height: 4,
            format: AV_PIX_FMT_RGB24,
            ..Frame::default()
        };
        invalid.crop_right = 4;
        assert_eq!(
            av_frame_apply_cropping(&mut invalid, 0),
            Err(AVERROR_ERANGE)
        );
    }
}
