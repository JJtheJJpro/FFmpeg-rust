//! Miscellaneous image utilities.
//!
//! Rust counterpart of `libavutil/imgutils.c` and `libavutil/imgutils.h`.
//!
//! The original fills caller-owned pointer and line-size arrays. Here the plane
//! arrays become slices, [`av_image_alloc()`] returns an owned [`ImageBuffer`]
//! and the null-buffer size queries become `None` or empty input. Negative line
//! sizes (bottom-up images) are rejected instead of moving a pointer before the
//! start of the slice.

use crate::error::{AVERROR_EINVAL, AVERROR_ENOMEM};
use crate::mathematics::{AV_ROUND_ZERO, rescale_rnd};
use crate::pixdesc::{
    AV_PIX_FMT_FLAG_ALPHA, AV_PIX_FMT_FLAG_BITSTREAM, AV_PIX_FMT_FLAG_FLOAT,
    AV_PIX_FMT_FLAG_HWACCEL, AV_PIX_FMT_FLAG_PAL, AV_PIX_FMT_FLAG_RGB, AV_PIX_FMT_FLAG_XYZ,
    AVPixFmtDescriptor, av_pix_fmt_count_planes, av_pix_fmt_desc_get, av_write_image_line2,
};
use crate::pixfmt::{AV_PIX_FMT_MONOWHITE, AV_PIX_FMT_NONE, AVCOL_RANGE_JPEG};
use crate::rational::Rational;

/// The per-plane maximum pixel steps and the component that produced each one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MaxPixSteps {
    /// `max_pixsteps[plane]`: the largest component step in that plane.
    pub max_pixsteps: [i32; 4],
    /// `max_pixstep_comps[plane]`: the component with that step.
    pub max_pixstep_comps: [i32; 4],
}

/// `av_image_fill_max_pixsteps()`: find the largest pixel step in each plane.
///
/// The original optionally returns the component index for each maximum; this
/// version always computes both arrays.
#[must_use]
pub fn av_image_fill_max_pixsteps(desc: &AVPixFmtDescriptor) -> MaxPixSteps {
    let mut max_pixsteps = [0; 4];
    let mut max_pixstep_comps = [0; 4];
    for (index, comp) in desc.comp.iter().enumerate() {
        let plane = comp.plane as usize;
        if plane < max_pixsteps.len() && comp.step > max_pixsteps[plane] {
            max_pixsteps[plane] = comp.step;
            max_pixstep_comps[plane] = index as i32;
        }
    }
    MaxPixSteps {
        max_pixsteps,
        max_pixstep_comps,
    }
}

/// `AV_CEIL_RSHIFT()` for a non-negative 64-bit value.
fn ceil_rshift(value: i64, shift: u32) -> Option<i64> {
    if value < 0 || shift >= 63 {
        return None;
    }
    if shift == 0 {
        Some(value)
    } else {
        Some((value + ((1i64 << shift) - 1)) >> shift)
    }
}

/// `FFALIGN()` with the original's wrapping bit arithmetic.
fn ffalign(value: i32, align: i32) -> i32 {
    value.wrapping_add(align).wrapping_sub(1) & !(align.wrapping_sub(1))
}

/// The original's alignment helper, rejecting negative or overflowing results.
fn checked_align(value: i32, align: i32) -> Result<i32, i32> {
    if align < 0 {
        return Err(AVERROR_EINVAL);
    }
    let aligned = ffalign(value, align);
    if aligned < 0 {
        return Err(AVERROR_EINVAL);
    }
    Ok(aligned)
}

fn image_get_linesize(
    width: i32,
    max_step: i32,
    max_step_comp: i32,
    desc: &AVPixFmtDescriptor,
) -> Result<i32, i32> {
    if width < 0 || max_step < 0 {
        return Err(AVERROR_EINVAL);
    }
    let shift = if max_step_comp == 1 || max_step_comp == 2 {
        u32::from(desc.log2_chroma_w)
    } else {
        0
    };
    let shifted_width = ceil_rshift(i64::from(width), shift).ok_or(AVERROR_EINVAL)?;
    if shifted_width != 0 && i64::from(max_step) > i64::from(i32::MAX) / shifted_width {
        return Err(AVERROR_EINVAL);
    }
    let mut linesize = i64::from(max_step) * shifted_width;
    if desc.flags & AV_PIX_FMT_FLAG_BITSTREAM != 0 {
        linesize = (linesize >> 3) + i64::from(linesize & 7 != 0);
    }
    i32::try_from(linesize).map_err(|_| AVERROR_EINVAL)
}

/// `av_image_get_linesize()`: the byte width of one plane line.
///
/// Out-of-range plane numbers, hardware formats and invalid dimensions return
/// `AVERROR(EINVAL)`.
pub fn av_image_get_linesize(pix_fmt: i32, width: i32, plane: i32) -> Result<i32, i32> {
    if !(0..4).contains(&plane) {
        return Err(AVERROR_EINVAL);
    }
    let desc = av_pix_fmt_desc_get(pix_fmt).ok_or(AVERROR_EINVAL)?;
    if desc.flags & AV_PIX_FMT_FLAG_HWACCEL != 0 {
        return Err(AVERROR_EINVAL);
    }
    let steps = av_image_fill_max_pixsteps(desc);
    image_get_linesize(
        width,
        steps.max_pixsteps[plane as usize],
        steps.max_pixstep_comps[plane as usize],
        desc,
    )
}

/// `av_image_fill_linesizes()`: the byte width of all four plane lines.
pub fn av_image_fill_linesizes(pix_fmt: i32, width: i32) -> Result<[i32; 4], i32> {
    let desc = av_pix_fmt_desc_get(pix_fmt).ok_or(AVERROR_EINVAL)?;
    if desc.flags & AV_PIX_FMT_FLAG_HWACCEL != 0 {
        return Err(AVERROR_EINVAL);
    }
    let steps = av_image_fill_max_pixsteps(desc);
    let mut linesizes = [0; 4];
    for plane in 0..4 {
        linesizes[plane] = image_get_linesize(
            width,
            steps.max_pixsteps[plane],
            steps.max_pixstep_comps[plane],
            desc,
        )?;
    }
    Ok(linesizes)
}

/// `av_image_fill_plane_sizes()`: the byte size of each populated plane.
///
/// `linesizes` uses the original's `ptrdiff_t` width. Negative line sizes and
/// dimensions are rejected, and multiplication overflow returns
/// `AVERROR(EINVAL)`.
pub fn av_image_fill_plane_sizes(
    pix_fmt: i32,
    height: i32,
    linesizes: &[i64; 4],
) -> Result<[usize; 4], i32> {
    let desc = av_pix_fmt_desc_get(pix_fmt).ok_or(AVERROR_EINVAL)?;
    if desc.flags & AV_PIX_FMT_FLAG_HWACCEL != 0 || height < 0 {
        return Err(AVERROR_EINVAL);
    }
    if linesizes.iter().any(|&linesize| linesize < 0) {
        return Err(AVERROR_EINVAL);
    }

    let mut sizes = [0usize; 4];
    let height = usize::try_from(height).map_err(|_| AVERROR_EINVAL)?;
    sizes[0] = usize::try_from(linesizes[0])
        .map_err(|_| AVERROR_EINVAL)?
        .checked_mul(height)
        .ok_or(AVERROR_EINVAL)?;

    if desc.flags & AV_PIX_FMT_FLAG_PAL != 0 {
        sizes[1] = 256 * 4;
        return Ok(sizes);
    }

    let mut has_plane = [false; 4];
    for comp in &desc.comp {
        if let Some(plane) = has_plane.get_mut(comp.plane as usize) {
            *plane = true;
        }
    }

    for plane in 1..4 {
        if !has_plane[plane] {
            break;
        }
        let shift = if plane == 1 || plane == 2 {
            u32::from(desc.log2_chroma_h)
        } else {
            0
        };
        let plane_height = ceil_rshift(i64::from(height as i32), shift)
            .and_then(|height| usize::try_from(height).ok())
            .ok_or(AVERROR_EINVAL)?;
        sizes[plane] = usize::try_from(linesizes[plane])
            .map_err(|_| AVERROR_EINVAL)?
            .checked_mul(plane_height)
            .ok_or(AVERROR_EINVAL)?;
    }
    Ok(sizes)
}

/// The plane slices and size produced by [`av_image_fill_pointers()`].
#[derive(Debug)]
pub struct ImageArrays<'a> {
    planes: Vec<&'a mut [u8]>,
    linesizes: [i32; 4],
    size: i32,
}

impl<'a> ImageArrays<'a> {
    /// One slice per populated plane; empty for the null-buffer size query.
    #[must_use]
    pub fn planes(&self) -> &[&'a mut [u8]] {
        &self.planes
    }

    /// The mutable plane array.
    #[must_use]
    pub fn planes_mut(&mut self) -> &mut [&'a mut [u8]] {
        &mut self.planes
    }

    /// The line sizes supplied to [`av_image_fill_pointers()`].
    #[must_use]
    pub fn linesizes(&self) -> [i32; 4] {
        self.linesizes
    }

    /// The total byte size returned by the original.
    #[must_use]
    pub fn size(&self) -> i32 {
        self.size
    }
}

/// `av_image_fill_pointers()`: split a buffer into the image's planes.
///
/// `buf` is the original's `ptr`; `None` reproduces the null-pointer size
/// query. The buffer must hold the computed size, otherwise
/// `AVERROR(EINVAL)` is returned instead of writing past it.
pub fn av_image_fill_pointers<'a>(
    buf: Option<&'a mut [u8]>,
    pix_fmt: i32,
    height: i32,
    linesizes: &[i32; 4],
) -> Result<ImageArrays<'a>, i32> {
    let linesizes64 = linesizes.map(i64::from);
    let sizes = av_image_fill_plane_sizes(pix_fmt, height, &linesizes64)?;

    let mut total = 0usize;
    for size in sizes {
        total = total.checked_add(size).ok_or(AVERROR_EINVAL)?;
        if total > i32::MAX as usize {
            return Err(AVERROR_EINVAL);
        }
    }
    let size = total as i32;

    let mut planes = Vec::new();
    if let Some(buf) = buf {
        if buf.len() < total {
            return Err(AVERROR_EINVAL);
        }
        let mut rest = &mut buf[..total];
        for (index, &plane_size) in sizes.iter().enumerate() {
            if index > 0 && plane_size == 0 {
                break;
            }
            let (plane, tail) = rest.split_at_mut(plane_size);
            planes.push(plane);
            rest = tail;
        }
    }

    Ok(ImageArrays {
        planes,
        linesizes: *linesizes,
        size,
    })
}

fn systematic_pal_value(pix_fmt: i32, index: usize) -> Option<u32> {
    let i = index as u32;
    let (r, g, b) = match pix_fmt {
        crate::pixfmt::AV_PIX_FMT_RGB8 => ((i >> 5) * 36, ((i >> 2) & 7) * 36, (i & 3) * 85),
        crate::pixfmt::AV_PIX_FMT_BGR8 => ((i & 7) * 36, ((i >> 3) & 7) * 36, (i >> 6) * 85),
        crate::pixfmt::AV_PIX_FMT_RGB4_BYTE => ((i >> 3) * 255, ((i >> 1) & 3) * 85, (i & 1) * 255),
        crate::pixfmt::AV_PIX_FMT_BGR4_BYTE => ((i & 1) * 255, ((i >> 1) & 3) * 85, (i >> 3) * 255),
        crate::pixfmt::AV_PIX_FMT_GRAY8 => (i, i, i),
        _ => return None,
    };
    Some(
        b.wrapping_add(g << 8)
            .wrapping_add(r << 16)
            .wrapping_add(0xFF << 24),
    )
}

/// `avpriv_set_systematic_pal2()`: fill the default palette for the packed
/// 8-bit RGB and gray formats.
pub fn avpriv_set_systematic_pal2(pal: &mut [u32; 256], pix_fmt: i32) -> Result<(), i32> {
    for (index, entry) in pal.iter_mut().enumerate() {
        *entry = systematic_pal_value(pix_fmt, index).ok_or(AVERROR_EINVAL)?;
    }
    Ok(())
}

fn fill_systematic_pal_bytes(dst: &mut [u8], pix_fmt: i32) -> Result<(), i32> {
    if dst.len() < 256 * 4 {
        return Err(AVERROR_EINVAL);
    }
    let mut pal = [0u32; 256];
    avpriv_set_systematic_pal2(&mut pal, pix_fmt)?;
    let (chunks, _) = dst[..256 * 4].as_chunks_mut::<4>();
    for (chunk, value) in chunks.iter_mut().zip(pal) {
        chunk.copy_from_slice(&value.to_ne_bytes());
    }
    Ok(())
}

/// An image buffer allocated by [`av_image_alloc()`].
///
/// As in the original, the allocation is one contiguous block and every plane
/// line is aligned to the requested alignment. The extra `align` bytes the
/// original reserves are included in [`Self::data()`]; Rust zero-fills them.
#[derive(Clone, Debug)]
pub struct ImageBuffer {
    data: Vec<u8>,
    sizes: [usize; 4],
    linesizes: [i32; 4],
    size: i32,
    pix_fmt: i32,
    width: i32,
    height: i32,
}

impl ImageBuffer {
    /// The whole allocation, including per-plane padding and the original's
    /// trailing alignment reserve.
    #[must_use]
    pub fn data(&self) -> &[u8] {
        &self.data
    }

    /// The whole allocation mutably.
    pub fn data_mut(&mut self) -> &mut [u8] {
        &mut self.data
    }

    /// The aligned line size of every plane.
    #[must_use]
    pub fn linesizes(&self) -> [i32; 4] {
        self.linesizes
    }

    /// The byte size of every populated plane.
    #[must_use]
    pub fn sizes(&self) -> [usize; 4] {
        self.sizes
    }

    /// The total size returned by [`av_image_fill_pointers()`].
    #[must_use]
    pub fn size(&self) -> i32 {
        self.size
    }

    /// The pixel format the buffer was allocated for.
    #[must_use]
    pub fn pix_fmt(&self) -> i32 {
        self.pix_fmt
    }

    /// The width the buffer was allocated for.
    #[must_use]
    pub fn width(&self) -> i32 {
        self.width
    }

    /// The height the buffer was allocated for.
    #[must_use]
    pub fn height(&self) -> i32 {
        self.height
    }

    /// One slice per populated plane.
    #[must_use]
    pub fn planes(&self) -> Vec<&[u8]> {
        let mut planes = Vec::new();
        let mut offset = 0;
        for (index, &size) in self.sizes.iter().enumerate() {
            if index > 0 && size == 0 {
                break;
            }
            planes.push(&self.data[offset..offset + size]);
            offset += size;
        }
        planes
    }

    /// The mutable form of [`Self::planes`].
    #[must_use]
    pub fn planes_mut(&mut self) -> Vec<&mut [u8]> {
        let mut planes = Vec::new();
        let mut rest = &mut self.data[..];
        for (index, &size) in self.sizes.iter().enumerate() {
            if index > 0 && size == 0 {
                break;
            }
            let (plane, tail) = rest.split_at_mut(size);
            planes.push(plane);
            rest = tail;
        }
        planes
    }
}

/// `av_image_alloc()`: allocate an image and fill its plane layout.
///
/// The original returns a pointer and a size; this returns an owned
/// [`ImageBuffer`]. Palette formats require `align >= 4`, matching the
/// original's final error check without its out-of-bounds palette write.
pub fn av_image_alloc(
    width: i32,
    height: i32,
    pix_fmt: i32,
    align: i32,
) -> Result<ImageBuffer, i32> {
    let desc = av_pix_fmt_desc_get(pix_fmt).ok_or(AVERROR_EINVAL)?;
    if width < 0 || height < 0 {
        return Err(AVERROR_EINVAL);
    }
    av_image_check_size(width as u32, height as u32)?;
    if align < 0 {
        return Err(AVERROR_EINVAL);
    }
    if desc.flags & AV_PIX_FMT_FLAG_PAL != 0 && align < 4 {
        return Err(AVERROR_EINVAL);
    }

    let line_width = if align > 7 {
        checked_align(width, 8)?
    } else {
        width
    };
    let mut linesizes = av_image_fill_linesizes(pix_fmt, line_width)?;
    for linesize in &mut linesizes {
        *linesize = checked_align(*linesize, align)?;
    }
    let linesizes64 = linesizes.map(i64::from);
    let sizes = av_image_fill_plane_sizes(pix_fmt, height, &linesizes64)?;

    let mut total_size = usize::try_from(align).map_err(|_| AVERROR_EINVAL)?;
    for size in sizes {
        total_size = total_size.checked_add(size).ok_or(AVERROR_EINVAL)?;
    }

    let mut data = Vec::new();
    data.try_reserve_exact(total_size)
        .map_err(|_| AVERROR_ENOMEM)?;
    data.resize(total_size, 0);

    let size = {
        let mut arrays = av_image_fill_pointers(Some(&mut data), pix_fmt, height, &linesizes)?;
        if desc.flags & AV_PIX_FMT_FLAG_PAL != 0 {
            let palette = arrays.planes_mut().get_mut(1).ok_or(AVERROR_EINVAL)?;
            // The original ignores the unsupported-format return here and
            // leaves the palette uninitialized; the zeroed Vec keeps it
            // deterministic.
            let _ = fill_systematic_pal_bytes(palette, pix_fmt);
        }
        arrays.size()
    };

    Ok(ImageBuffer {
        data,
        sizes,
        linesizes,
        size,
        pix_fmt,
        width,
        height,
    })
}

/// `av_image_check_size2()`: check that an image can be addressed with signed
/// 32-bit line sizes.
///
/// The original logs before returning; logging is side-effect-free here and is
/// not reproduced.
pub fn av_image_check_size2(
    width: u32,
    height: u32,
    max_pixels: i64,
    pix_fmt: i32,
) -> Result<(), i32> {
    let stride = match av_image_get_linesize(pix_fmt, width as i32, 0) {
        Ok(line_size) if line_size > 0 => i64::from(line_size),
        _ => 8 * i64::from(width),
    };
    let stride = stride.checked_add(128 * 8).ok_or(AVERROR_EINVAL)?;
    let rows = i64::from(height).checked_add(128).ok_or(AVERROR_EINVAL)?;
    if width == 0
        || height == 0
        || width > i32::MAX as u32
        || height > i32::MAX as u32
        || stride >= i64::from(i32::MAX)
        || stride
            .checked_mul(rows)
            .is_none_or(|pixels| pixels >= i64::from(i32::MAX))
    {
        return Err(AVERROR_EINVAL);
    }
    if max_pixels < i64::MAX && i128::from(width) * i128::from(height) > i128::from(max_pixels) {
        return Err(AVERROR_EINVAL);
    }
    Ok(())
}

/// `av_image_check_size()`: the unlimited-pixel form of
/// [`av_image_check_size2()`].
pub fn av_image_check_size(width: u32, height: u32) -> Result<(), i32> {
    av_image_check_size2(width, height, i64::MAX, AV_PIX_FMT_NONE)
}

/// `av_image_check_sar()`: check a sample aspect ratio against an image size.
pub fn av_image_check_sar(width: u32, height: u32, sar: Rational) -> Result<(), i32> {
    if sar.den <= 0 || sar.num < 0 {
        return Err(AVERROR_EINVAL);
    }
    if sar.num == 0 || sar.num == sar.den {
        return Ok(());
    }
    let scaled = if sar.num < sar.den {
        rescale_rnd(
            i64::from(width),
            i64::from(sar.num),
            i64::from(sar.den),
            AV_ROUND_ZERO,
        )
    } else {
        rescale_rnd(
            i64::from(height),
            i64::from(sar.den),
            i64::from(sar.num),
            AV_ROUND_ZERO,
        )
    };
    if scaled > 0 {
        Ok(())
    } else {
        Err(AVERROR_EINVAL)
    }
}

fn image_copy_plane(
    dst: &mut [u8],
    dst_linesize: i64,
    src: &[u8],
    src_linesize: i64,
    bytewidth: i64,
    height: i32,
) -> Result<(), i32> {
    if dst_linesize < 0 || src_linesize < 0 || bytewidth < 0 || height < 0 {
        return Err(AVERROR_EINVAL);
    }
    if bytewidth == 0 || height == 0 {
        return Ok(());
    }
    if dst_linesize < bytewidth || src_linesize < bytewidth {
        return Err(AVERROR_EINVAL);
    }
    let width = usize::try_from(bytewidth).map_err(|_| AVERROR_EINVAL)?;
    for row in 0..usize::try_from(height).map_err(|_| AVERROR_EINVAL)? {
        let dst_offset = row
            .checked_mul(usize::try_from(dst_linesize).map_err(|_| AVERROR_EINVAL)?)
            .ok_or(AVERROR_EINVAL)?;
        let src_offset = row
            .checked_mul(usize::try_from(src_linesize).map_err(|_| AVERROR_EINVAL)?)
            .ok_or(AVERROR_EINVAL)?;
        let dst_end = dst_offset.checked_add(width).ok_or(AVERROR_EINVAL)?;
        let src_end = src_offset.checked_add(width).ok_or(AVERROR_EINVAL)?;
        dst.get_mut(dst_offset..dst_end)
            .ok_or(AVERROR_EINVAL)?
            .copy_from_slice(src.get(src_offset..src_end).ok_or(AVERROR_EINVAL)?);
    }
    Ok(())
}

/// `av_image_copy_plane()`: copy `height` rows of `bytewidth` bytes.
///
/// Both line sizes must be non-negative and at least `bytewidth`; out-of-bounds
/// rows return `AVERROR(EINVAL)` instead of reading or writing past a slice.
pub fn av_image_copy_plane(
    dst: &mut [u8],
    dst_linesize: i32,
    src: &[u8],
    src_linesize: i32,
    bytewidth: i32,
    height: i32,
) -> Result<(), i32> {
    image_copy_plane(
        dst,
        i64::from(dst_linesize),
        src,
        i64::from(src_linesize),
        i64::from(bytewidth),
        height,
    )
}

/// `av_image_copy_plane_uc_from()`: the uncached-memory copy.
///
/// Rust has no separate uncached slice type, so this performs the same checked
/// row copy as [`av_image_copy_plane()`].
pub fn av_image_copy_plane_uc_from(
    dst: &mut [u8],
    dst_linesize: i64,
    src: &[u8],
    src_linesize: i64,
    bytewidth: i64,
    height: i32,
) -> Result<(), i32> {
    image_copy_plane(dst, dst_linesize, src, src_linesize, bytewidth, height)
}

fn image_copy(
    dst_data: &mut [&mut [u8]],
    dst_linesizes: &[i64],
    src_data: &[&[u8]],
    src_linesizes: &[i64],
    pix_fmt: i32,
    width: i32,
    height: i32,
) -> Result<(), i32> {
    let desc = av_pix_fmt_desc_get(pix_fmt).ok_or(AVERROR_EINVAL)?;
    if desc.flags & AV_PIX_FMT_FLAG_HWACCEL != 0 {
        return Err(AVERROR_EINVAL);
    }
    if width < 0 || height < 0 {
        return Err(AVERROR_EINVAL);
    }

    if desc.flags & AV_PIX_FMT_FLAG_PAL != 0 {
        if let (Some(dst), Some(src)) = (dst_data.first_mut(), src_data.first()) {
            let dst_linesize = *dst_linesizes.first().ok_or(AVERROR_EINVAL)?;
            let src_linesize = *src_linesizes.first().ok_or(AVERROR_EINVAL)?;
            image_copy_plane(
                dst,
                dst_linesize,
                src,
                src_linesize,
                i64::from(width),
                height,
            )?;
        }
        if let (Some(dst), Some(src)) = (dst_data.get_mut(1), src_data.get(1)) {
            if dst.len() < 256 * 4 || src.len() < 256 * 4 {
                return Err(AVERROR_EINVAL);
            }
            dst[..256 * 4].copy_from_slice(&src[..256 * 4]);
        }
        return Ok(());
    }

    let mut planes = 0;
    for comp in desc.comp.iter().take(usize::from(desc.nb_components)) {
        planes = planes.max(comp.plane + 1);
    }
    for plane in 0..planes {
        let plane = usize::try_from(plane).map_err(|_| AVERROR_EINVAL)?;
        let bytewidth = av_image_get_linesize(pix_fmt, width, plane as i32)?;
        let plane_height = if plane == 1 || plane == 2 {
            ceil_rshift(i64::from(height), u32::from(desc.log2_chroma_h))
                .and_then(|height| i32::try_from(height).ok())
                .ok_or(AVERROR_EINVAL)?
        } else {
            height
        };
        if let (Some(dst), Some(src)) = (dst_data.get_mut(plane), src_data.get(plane)) {
            image_copy_plane(
                dst,
                *dst_linesizes.get(plane).ok_or(AVERROR_EINVAL)?,
                src,
                *src_linesizes.get(plane).ok_or(AVERROR_EINVAL)?,
                i64::from(bytewidth),
                plane_height,
            )?;
        }
    }
    Ok(())
}

/// `av_image_copy()`: copy every plane of an image.
///
/// The original returns silently for an invalid format; this returns
/// `AVERROR(EINVAL)`. Missing source or destination planes are left untouched,
/// matching the original's null-pointer early return.
#[allow(clippy::too_many_arguments)]
pub fn av_image_copy(
    dst_data: &mut [&mut [u8]],
    dst_linesizes: &[i32],
    src_data: &[&[u8]],
    src_linesizes: &[i32],
    pix_fmt: i32,
    width: i32,
    height: i32,
) -> Result<(), i32> {
    if dst_linesizes.len() < 4 || src_linesizes.len() < 4 {
        return Err(AVERROR_EINVAL);
    }
    let dst_linesizes: [i64; 4] = std::array::from_fn(|index| i64::from(dst_linesizes[index]));
    let src_linesizes: [i64; 4] = std::array::from_fn(|index| i64::from(src_linesizes[index]));
    image_copy(
        dst_data,
        &dst_linesizes,
        src_data,
        &src_linesizes,
        pix_fmt,
        width,
        height,
    )
}

/// `av_image_copy2()`: the original's const-cast wrapper.
///
/// Rust slices do not need the cast; this forwards to [`av_image_copy()`].
#[allow(clippy::too_many_arguments)]
pub fn av_image_copy2(
    dst_data: &mut [&mut [u8]],
    dst_linesizes: &[i32],
    src_data: &[&[u8]],
    src_linesizes: &[i32],
    pix_fmt: i32,
    width: i32,
    height: i32,
) -> Result<(), i32> {
    av_image_copy(
        dst_data,
        dst_linesizes,
        src_data,
        src_linesizes,
        pix_fmt,
        width,
        height,
    )
}

/// `av_image_copy_uc_from()`: the uncached-memory form of [`av_image_copy()`].
#[allow(clippy::too_many_arguments)]
pub fn av_image_copy_uc_from(
    dst_data: &mut [&mut [u8]],
    dst_linesizes: &[i64],
    src_data: &[&[u8]],
    src_linesizes: &[i64],
    pix_fmt: i32,
    width: i32,
    height: i32,
) -> Result<(), i32> {
    image_copy(
        dst_data,
        dst_linesizes,
        src_data,
        src_linesizes,
        pix_fmt,
        width,
        height,
    )
}

/// `av_image_fill_arrays()`: fill line sizes and plane slices for `buf`.
///
/// `None` for `buf` is the original's null-source size query. The returned
/// [`ImageArrays`] owns the plane slices and the aligned line sizes.
pub fn av_image_fill_arrays<'a>(
    buf: Option<&'a mut [u8]>,
    pix_fmt: i32,
    width: i32,
    height: i32,
    align: i32,
) -> Result<ImageArrays<'a>, i32> {
    av_image_check_size(width as u32, height as u32)?;
    let mut linesizes = av_image_fill_linesizes(pix_fmt, width)?;
    for linesize in &mut linesizes {
        *linesize = checked_align(*linesize, align)?;
    }
    av_image_fill_pointers(buf, pix_fmt, height, &linesizes)
}

/// `av_image_get_buffer_size()`: the byte size needed for an image buffer.
pub fn av_image_get_buffer_size(
    pix_fmt: i32,
    width: i32,
    height: i32,
    align: i32,
) -> Result<i32, i32> {
    if av_pix_fmt_desc_get(pix_fmt).is_none() {
        return Err(AVERROR_EINVAL);
    }
    av_image_check_size(width as u32, height as u32)?;
    let linesizes = av_image_fill_linesizes(pix_fmt, width)?;
    let mut aligned = [0i64; 4];
    for (aligned, linesize) in aligned.iter_mut().zip(linesizes) {
        *aligned = i64::from(checked_align(linesize, align)?);
    }
    let sizes = av_image_fill_plane_sizes(pix_fmt, height, &aligned)?;
    let mut total = 0usize;
    for size in sizes {
        total = total.checked_add(size).ok_or(AVERROR_EINVAL)?;
        if total > i32::MAX as usize {
            return Err(AVERROR_EINVAL);
        }
    }
    Ok(total as i32)
}

/// `av_image_copy_to_buffer()`: pack an image into a contiguous buffer.
///
/// The destination must be at least the computed size. Source line sizes must
/// be non-negative; short source planes return `AVERROR(EINVAL)` instead of
/// reading past them.
#[allow(clippy::too_many_arguments)]
pub fn av_image_copy_to_buffer(
    dst: &mut [u8],
    src_data: &[&[u8]],
    src_linesize: &[i32],
    pix_fmt: i32,
    width: i32,
    height: i32,
    align: i32,
) -> Result<i32, i32> {
    let desc = av_pix_fmt_desc_get(pix_fmt).ok_or(AVERROR_EINVAL)?;
    let size = av_image_get_buffer_size(pix_fmt, width, height, align)?;
    if dst.len() < size as usize {
        return Err(AVERROR_EINVAL);
    }
    let mut planes = 0;
    for comp in desc.comp.iter().take(usize::from(desc.nb_components)) {
        planes = planes.max(comp.plane + 1);
    }
    let linesizes = av_image_fill_linesizes(pix_fmt, width)?;
    let mut position = 0usize;

    for plane in 0..planes {
        let plane = usize::try_from(plane).map_err(|_| AVERROR_EINVAL)?;
        let line_size = usize::try_from(*linesizes.get(plane).ok_or(AVERROR_EINVAL)?)
            .map_err(|_| AVERROR_EINVAL)?;
        let source_stride = usize::try_from(*src_linesize.get(plane).ok_or(AVERROR_EINVAL)?)
            .map_err(|_| AVERROR_EINVAL)?;
        let plane_height = if plane == 1 || plane == 2 {
            ceil_rshift(i64::from(height), u32::from(desc.log2_chroma_h))
                .and_then(|height| usize::try_from(height).ok())
                .ok_or(AVERROR_EINVAL)?
        } else {
            usize::try_from(height).map_err(|_| AVERROR_EINVAL)?
        };
        let source = *src_data.get(plane).ok_or(AVERROR_EINVAL)?;
        let row_step = usize::try_from(checked_align(
            i32::try_from(line_size).map_err(|_| AVERROR_EINVAL)?,
            align,
        )?)
        .map_err(|_| AVERROR_EINVAL)?;
        for row in 0..plane_height {
            let source_start = row.checked_mul(source_stride).ok_or(AVERROR_EINVAL)?;
            let source_end = source_start.checked_add(line_size).ok_or(AVERROR_EINVAL)?;
            let dest_end = position.checked_add(line_size).ok_or(AVERROR_EINVAL)?;
            dst.get_mut(position..dest_end)
                .ok_or(AVERROR_EINVAL)?
                .copy_from_slice(source.get(source_start..source_end).ok_or(AVERROR_EINVAL)?);
            position = position.checked_add(row_step).ok_or(AVERROR_EINVAL)?;
        }
    }

    if desc.flags & AV_PIX_FMT_FLAG_PAL != 0 {
        let source = *src_data.get(1).ok_or(AVERROR_EINVAL)?;
        if source.len() < 256 * 4 {
            return Err(AVERROR_EINVAL);
        }
        let end = position.checked_add(256 * 4).ok_or(AVERROR_EINVAL)?;
        let dest = dst.get_mut(position..end).ok_or(AVERROR_EINVAL)?;
        for index in 0..256 {
            let start = index * 4;
            let value = u32::from_ne_bytes(
                source[start..start + 4]
                    .try_into()
                    .map_err(|_| AVERROR_EINVAL)?,
            );
            dest[start..start + 4].copy_from_slice(&value.to_le_bytes());
        }
    }

    Ok(size)
}

/// Repeat `clear` into `dst`, truncating the pattern to the destination size.
fn memset_bytes(dst: &mut [u8], clear: &[u8]) {
    if clear.is_empty() || dst.is_empty() {
        return;
    }
    let period = clear.len().min(dst.len());
    dst[..period].copy_from_slice(&clear[..period]);
    for index in period..dst.len() {
        dst[index] = dst[index - period];
    }
}

/// `av_image_fill_color()`: fill the image with one component value per plane.
///
/// An empty `dst_data` is the original's null-pointer validation query. The
/// unused `flags` argument is kept for signature parity. Negative line sizes
/// and planes that are too short return `AVERROR(EINVAL)`.
#[allow(clippy::too_many_arguments)]
pub fn av_image_fill_color(
    dst_data: &mut [&mut [u8]],
    dst_linesize: &[i64; 4],
    pix_fmt: i32,
    color: &[u32; 4],
    width: i32,
    height: i32,
    _flags: i32,
) -> Result<(), i32> {
    let desc = av_pix_fmt_desc_get(pix_fmt).ok_or(AVERROR_EINVAL)?;
    let nb_planes = av_pix_fmt_count_planes(pix_fmt)?;
    if !(1..=4).contains(&nb_planes)
        || desc.flags & AV_PIX_FMT_FLAG_HWACCEL != 0
        || width < 0
        || height < 0
    {
        return Err(AVERROR_EINVAL);
    }
    if dst_linesize.iter().any(|&linesize| linesize < 0) {
        return Err(AVERROR_EINVAL);
    }

    let bitstream = desc.flags & AV_PIX_FMT_FLAG_BITSTREAM != 0;
    let mut clear_block = [[0u8; 32]; 4];
    let mut clear_block_size = [0i32; 4];

    for comp in desc.comp.iter().take(usize::from(desc.nb_components)) {
        if comp.step <= 0 || !(0..4).contains(&comp.plane) {
            return Err(AVERROR_EINVAL);
        }
        let plane = comp.plane as usize;
        clear_block_size[plane] = clear_block_size[plane].max(comp.step);
        if clear_block_size[plane] > 32 {
            return Err(AVERROR_EINVAL);
        }
    }

    for (index, comp) in desc
        .comp
        .iter()
        .take(usize::from(desc.nb_components))
        .enumerate()
    {
        if comp.depth > 32 || comp.step <= 0 {
            return Err(AVERROR_EINVAL);
        }
        let block_size = clear_block_size[comp.plane as usize];
        let width: i32 = if bitstream { 8 } else { 1 };
        let samples = width.checked_mul(block_size).ok_or(AVERROR_EINVAL)? / comp.step;
        if samples < 1 {
            return Err(AVERROR_EINVAL);
        }
        let source = vec![color[index]; samples as usize];
        let mut planes: Vec<&mut [u8]> =
            clear_block.iter_mut().map(|plane| &mut plane[..]).collect();
        av_write_image_line2(
            &source,
            &mut planes,
            &[0; 4],
            desc,
            0,
            0,
            index as i32,
            samples,
        )?;
    }

    let mut plane_line_bytes = [0i64; 4];
    for plane in 0..nb_planes {
        plane_line_bytes[plane as usize] = i64::from(av_image_get_linesize(pix_fmt, width, plane)?);
    }

    if dst_data.is_empty() {
        return Ok(());
    }
    if dst_data.len() < nb_planes as usize {
        return Err(AVERROR_EINVAL);
    }

    for plane in 0..nb_planes as usize {
        let bytewidth = usize::try_from(plane_line_bytes[plane]).map_err(|_| AVERROR_EINVAL)?;
        let line_size = usize::try_from(dst_linesize[plane]).map_err(|_| AVERROR_EINVAL)?;
        let plane_height = if plane == 1 || plane == 2 {
            ceil_rshift(i64::from(height), u32::from(desc.log2_chroma_h))
                .and_then(|height| usize::try_from(height).ok())
                .ok_or(AVERROR_EINVAL)?
        } else {
            usize::try_from(height).map_err(|_| AVERROR_EINVAL)?
        };
        let data = &mut dst_data[plane];
        let block_size = clear_block_size[plane] as usize;
        for row in 0..plane_height {
            let start = row.checked_mul(line_size).ok_or(AVERROR_EINVAL)?;
            let end = start.checked_add(bytewidth).ok_or(AVERROR_EINVAL)?;
            let row = data.get_mut(start..end).ok_or(AVERROR_EINVAL)?;
            memset_bytes(row, &clear_block[plane][..block_size]);
        }
    }
    Ok(())
}

/// `av_image_fill_black()`: fill an image with black, honoring its color range
/// and alpha.
///
/// An empty `dst_data` validates the format without writing, like the
/// original's null pointer.
#[allow(clippy::too_many_arguments)]
pub fn av_image_fill_black(
    dst_data: &mut [&mut [u8]],
    dst_linesize: &[i64; 4],
    pix_fmt: i32,
    range: i32,
    width: i32,
    height: i32,
) -> Result<(), i32> {
    let desc = av_pix_fmt_desc_get(pix_fmt).ok_or(AVERROR_EINVAL)?;
    let nb_planes = av_pix_fmt_count_planes(pix_fmt)?;
    if !(1..=4).contains(&nb_planes) || desc.flags & AV_PIX_FMT_FLAG_HWACCEL != 0 {
        return Err(AVERROR_EINVAL);
    }

    let rgb = desc.flags & AV_PIX_FMT_FLAG_RGB != 0;
    let xyz = desc.flags & AV_PIX_FMT_FLAG_XYZ != 0;
    let pal = desc.flags & AV_PIX_FMT_FLAG_PAL != 0;
    let limited = !rgb && !xyz && !pal && range != AVCOL_RANGE_JPEG;
    let alpha = !pal && desc.flags & AV_PIX_FMT_FLAG_ALPHA != 0;
    let fltp = desc.flags & AV_PIX_FMT_FLAG_FLOAT != 0;
    let mut colors = [0u32; 4];

    for (index, comp) in desc
        .comp
        .iter()
        .take(usize::from(desc.nb_components))
        .enumerate()
    {
        if comp.depth > 32 {
            return Err(AVERROR_EINVAL);
        }
        let depth = comp.depth;
        let color = if pix_fmt == AV_PIX_FMT_MONOWHITE {
            1
        } else if index + 1 == usize::from(desc.nb_components) && alpha {
            if fltp {
                if depth != 16 && depth != 32 {
                    return Err(AVERROR_EINVAL);
                }
                if depth == 16 { 0x3C00 } else { 0x3F80_0000 }
            } else if depth == 32 {
                u32::MAX
            } else {
                (1u32 << depth) - 1
            }
        } else if index == 0 && limited && depth > 1 {
            if depth < 8 || (fltp && depth != 16 && depth != 32) {
                return Err(AVERROR_EINVAL);
            }
            if fltp {
                if depth == 16 { 0x2C00 } else { 0x3D80_0000 }
            } else {
                16u32 << (depth - 8)
            }
        } else if (index == 1 || index == 2) && !rgb && !xyz {
            if depth < 8 || (fltp && depth != 16 && depth != 32) {
                return Err(AVERROR_EINVAL);
            }
            if fltp {
                if depth == 16 { 0x3800 } else { 0x3F00_0000 }
            } else {
                128u32 << (depth - 8)
            }
        } else {
            0
        };
        colors[index] = color;
    }

    av_image_fill_color(dst_data, dst_linesize, pix_fmt, &colors, width, height, 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pixfmt::{
        AV_PIX_FMT_RGB8, AV_PIX_FMT_RGB24, AV_PIX_FMT_YUV420P, AV_PIX_FMT_YUV422P,
    };
    use crate::rational::make_q;

    #[test]
    fn line_sizes_cover_planar_packed_and_bitstream_formats() {
        assert_eq!(av_image_get_linesize(AV_PIX_FMT_YUV420P, 320, 0), Ok(320));
        assert_eq!(av_image_get_linesize(AV_PIX_FMT_YUV420P, 320, 1), Ok(160));
        assert_eq!(av_image_get_linesize(AV_PIX_FMT_RGB24, 7, 0), Ok(21));
        assert_eq!(av_image_get_linesize(AV_PIX_FMT_MONOWHITE, 9, 0), Ok(2));
        assert_eq!(
            av_image_get_linesize(AV_PIX_FMT_YUV420P, 320, 4),
            Err(AVERROR_EINVAL)
        );
        assert_eq!(
            av_image_get_linesize(AV_PIX_FMT_NONE, 320, 0),
            Err(AVERROR_EINVAL)
        );
    }

    #[test]
    fn plane_sizes_and_pointers_use_the_computed_layout() {
        let sizes =
            av_image_fill_plane_sizes(AV_PIX_FMT_YUV420P, 240, &[320, 160, 160, 0]).unwrap();
        assert_eq!(sizes, [76_800, 19_200, 19_200, 0]);

        let mut buffer = vec![0xAA; 115_200];
        let arrays = av_image_fill_pointers(
            Some(&mut buffer),
            AV_PIX_FMT_YUV420P,
            240,
            &[320, 160, 160, 0],
        )
        .unwrap();
        assert_eq!(arrays.size(), 115_200);
        assert_eq!(arrays.planes().len(), 3);
        assert_eq!(arrays.planes()[0].len(), 76_800);
        assert_eq!(arrays.planes()[1].len(), 19_200);
        assert_eq!(arrays.planes()[2].len(), 19_200);
    }

    #[test]
    fn allocation_aligns_lines_and_fills_palettes() {
        let buffer = av_image_alloc(3, 2, AV_PIX_FMT_YUV420P, 32).unwrap();
        assert_eq!(buffer.linesizes(), [32, 32, 32, 0]);
        assert_eq!(buffer.sizes(), [64, 32, 32, 0]);
        assert_eq!(buffer.size(), 128);
        assert_eq!(buffer.data().len(), 160);
        assert_eq!(buffer.planes().len(), 3);

        let palette = av_image_alloc(4, 4, crate::pixfmt::AV_PIX_FMT_PAL8, 4).unwrap();
        assert_eq!(palette.planes().len(), 2);
        assert_eq!(&palette.planes()[1][..4], &[0; 4]);

        let mut systematic = [0u32; 256];
        avpriv_set_systematic_pal2(&mut systematic, AV_PIX_FMT_RGB8).unwrap();
        assert_eq!(systematic[0], 0xFF00_0000);
        assert_eq!(systematic[1], 0xFF00_0055);
    }

    #[test]
    fn size_and_sar_checks_reject_invalid_values() {
        assert_eq!(av_image_check_size(1920, 1080), Ok(()));
        assert_eq!(av_image_check_size(0, 1080), Err(AVERROR_EINVAL));
        assert_eq!(
            av_image_check_size2(100, 100, 9_999, AV_PIX_FMT_NONE),
            Err(AVERROR_EINVAL)
        );
        assert_eq!(av_image_check_sar(1920, 1080, make_q(0, 1)), Ok(()));
        assert_eq!(av_image_check_sar(1920, 1080, make_q(1, 1)), Ok(()));
        assert_eq!(
            av_image_check_sar(1920, 1080, make_q(0, 0)),
            Err(AVERROR_EINVAL)
        );
    }

    #[test]
    fn copy_plane_and_copy_to_buffer_preserve_rows() {
        let src = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];
        let mut dst = [0u8; 12];
        av_image_copy_plane(&mut dst, 4, &src, 4, 3, 3).unwrap();
        assert_eq!(dst, [1, 2, 3, 0, 5, 6, 7, 0, 9, 10, 11, 0]);

        let src = [
            1u8, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18,
        ];
        let mut packed = [0u8; 18];
        let size =
            av_image_copy_to_buffer(&mut packed, &[&src], &[9], AV_PIX_FMT_RGB24, 3, 2, 1).unwrap();
        assert_eq!(size, 18);
        assert_eq!(packed, src);
    }

    #[test]
    fn filling_black_handles_limited_and_full_range() {
        let mut y = [0xAAu8; 4];
        let mut u = [0xAAu8; 2];
        let mut v = [0xAAu8; 2];
        {
            let mut planes: [&mut [u8]; 3] = [&mut y, &mut u, &mut v];
            av_image_fill_black(
                &mut planes,
                &[4, 2, 2, 0],
                AV_PIX_FMT_YUV420P,
                crate::pixfmt::AVCOL_RANGE_MPEG,
                4,
                1,
            )
            .unwrap();
        }
        assert_eq!(y, [16, 16, 16, 16]);
        assert_eq!(u, [128, 128]);
        assert_eq!(v, [128, 128]);

        let mut rgb = [0xAAu8; 6];
        {
            let mut planes: [&mut [u8]; 1] = [&mut rgb];
            av_image_fill_black(
                &mut planes,
                &[6, 0, 0, 0],
                AV_PIX_FMT_RGB24,
                crate::pixfmt::AVCOL_RANGE_MPEG,
                2,
                1,
            )
            .unwrap();
        }
        assert_eq!(rgb, [0; 6]);
    }

    #[test]
    fn fill_color_repeats_non_uniform_pixel_patterns() {
        let mut planes = [vec![0u8; 8]];
        let mut refs: [&mut [u8]; 1] = [&mut planes[0]];
        av_image_fill_color(
            &mut refs,
            &[8, 0, 0, 0],
            AV_PIX_FMT_RGB24,
            &[0x11, 0x22, 0x33, 0],
            2,
            1,
            0,
        )
        .unwrap();
        assert_eq!(planes[0], [0x11, 0x22, 0x33, 0x11, 0x22, 0x33, 0, 0]);
    }

    #[test]
    fn copy_copies_planar_planes_and_palettes() {
        let mut dst_y = vec![0u8; 8];
        let mut dst_u = vec![0u8; 2];
        let mut dst_v = vec![0u8; 2];
        let src_y = [1u8, 2, 3, 4, 5, 6, 7, 8];
        let src_u = [9u8, 10];
        let src_v = [11u8, 12];
        {
            let mut dst: [&mut [u8]; 3] = [&mut dst_y, &mut dst_u, &mut dst_v];
            av_image_copy(
                &mut dst,
                &[4, 2, 2, 0],
                &[&src_y, &src_u, &src_v],
                &[4, 2, 2, 0],
                AV_PIX_FMT_YUV420P,
                4,
                2,
            )
            .unwrap();
        }
        assert_eq!(dst_y, src_y);
        assert_eq!(dst_u, src_u);
        assert_eq!(dst_v, src_v);

        let mut dst_index = vec![0u8; 1];
        let mut dst_palette = vec![0u8; 1024];
        let src_index = [7u8];
        let src_palette: Vec<u8> = (0..1024).map(|value| value as u8).collect();
        {
            let mut dst: [&mut [u8]; 2] = [&mut dst_index, &mut dst_palette];
            av_image_copy(
                &mut dst,
                &[1, 0, 0, 0],
                &[&src_index, &src_palette],
                &[1, 0, 0, 0],
                crate::pixfmt::AV_PIX_FMT_PAL8,
                1,
                1,
            )
            .unwrap();
        }
        assert_eq!(dst_index, [7]);
        assert_eq!(dst_palette, src_palette);
    }

    #[test]
    fn fill_arrays_aligns_and_rejects_short_buffers() {
        let mut buffer = vec![0u8; 32];
        let arrays = av_image_fill_arrays(Some(&mut buffer), AV_PIX_FMT_RGB24, 2, 2, 16).unwrap();
        assert_eq!(arrays.linesizes(), [16, 0, 0, 0]);
        assert_eq!(arrays.size(), 32);
        assert_eq!(arrays.planes()[0].len(), 32);

        let mut short = vec![0u8; 31];
        assert!(av_image_fill_arrays(Some(&mut short), AV_PIX_FMT_RGB24, 2, 2, 16).is_err());
    }

    #[test]
    fn buffer_sizes_match_the_plane_layout() {
        assert_eq!(
            av_image_get_buffer_size(AV_PIX_FMT_YUV420P, 3, 3, 1),
            Ok(3 * 3 + 2 * 2 + 2 * 2)
        );
        assert_eq!(av_image_get_buffer_size(AV_PIX_FMT_RGB24, 2, 2, 1), Ok(12));
        assert_eq!(
            av_image_get_buffer_size(crate::pixfmt::AV_PIX_FMT_PAL8, 2, 2, 4),
            Ok(8 + 1024)
        );
        assert_eq!(
            av_image_get_buffer_size(AV_PIX_FMT_YUV422P, 4, 2, 1),
            Ok(8 + 4 + 4)
        );
    }
}
