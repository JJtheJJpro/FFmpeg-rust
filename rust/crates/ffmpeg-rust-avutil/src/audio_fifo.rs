//! Audio FIFOs.
//!
//! Rust counterpart of `libavutil/audio_fifo.c` and `libavutil/audio_fifo.h`.
//!
//! The original stores one byte FIFO per audio plane and tracks sample counts.
//! Here [`AudioFifo`] holds the same [`Fifo`] buffers, while the public API
//! takes one byte slice per plane. A slice must hold at least the requested
//! number of samples, so the original's unchecked plane pointers become
//! length-checked slices.

use crate::error::{AVERROR_BUG, AVERROR_EINVAL, AVERROR_ENOMEM};
use crate::fifo::{Fifo, av_fifo_alloc2};
use crate::samplefmt::{av_sample_fmt_is_planar, av_samples_get_buffer_size};

/// `AVAudioFifo`: a sample-level FIFO for packed or planar audio.
pub struct AudioFifo {
    buffers: Vec<Fifo>,
    nb_samples: i32,
    allocated_samples: i32,
    channels: i32,
    sample_fmt: i32,
    sample_size: i32,
}

/// `AVAudioFifo` in the original's spelling.
pub type AVAudioFifo = AudioFifo;

impl AudioFifo {
    fn line_size(sample_fmt: i32, channels: i32, nb_samples: i32) -> Result<i32, i32> {
        let mut line_size = 0;
        let ret =
            av_samples_get_buffer_size(Some(&mut line_size), channels, nb_samples, sample_fmt, 1);
        if ret < 0 { Err(ret) } else { Ok(line_size) }
    }

    fn new(sample_fmt: i32, channels: i32, nb_samples: i32) -> Result<Self, i32> {
        let line_size = Self::line_size(sample_fmt, channels, nb_samples)?;

        let nb_buffers = if av_sample_fmt_is_planar(sample_fmt) != 0 {
            channels as usize
        } else {
            1
        };
        let mut buffers = Vec::new();
        buffers
            .try_reserve_exact(nb_buffers)
            .map_err(|_| AVERROR_ENOMEM)?;
        for _ in 0..nb_buffers {
            buffers.push(av_fifo_alloc2(line_size as usize, 1, 0)?);
        }

        Ok(Self {
            buffers,
            nb_samples: 0,
            allocated_samples: nb_samples,
            channels,
            sample_fmt,
            sample_size: line_size / nb_samples,
        })
    }

    fn plane_bytes(&self, nb_samples: i32) -> Result<usize, i32> {
        (nb_samples as usize)
            .checked_mul(self.sample_size as usize)
            .ok_or(AVERROR_EINVAL)
    }

    fn check_plane_lengths(
        &self,
        lengths: impl Iterator<Item = usize>,
        bytes: usize,
    ) -> Result<(), i32> {
        let mut planes = 0;
        for length in lengths {
            if length < bytes {
                return Err(AVERROR_EINVAL);
            }
            planes += 1;
        }
        if planes != self.buffers.len() {
            return Err(AVERROR_EINVAL);
        }
        Ok(())
    }

    /// `av_audio_fifo_realloc()`: make room for `nb_samples` samples.
    ///
    /// Buffers only grow. The sample limit is still set to `nb_samples`, as in
    /// the original, so a smaller limit can make [`Self::space`] negative.
    pub fn realloc(&mut self, nb_samples: i32) -> Result<(), i32> {
        let buf_size = Self::line_size(self.sample_fmt, self.channels, nb_samples)?;

        let cur_size = self.buffers[0].can_read() + self.buffers[0].can_write();
        if buf_size as usize > cur_size {
            let inc = buf_size as usize - cur_size;
            for buffer in &mut self.buffers {
                buffer.grow(inc)?;
            }
        }
        self.allocated_samples = nb_samples;
        Ok(())
    }

    /// `av_audio_fifo_write()`: append samples from one slice per plane.
    ///
    /// The FIFO grows automatically when needed. Returns the number of samples
    /// written.
    pub fn write(&mut self, data: &[&[u8]], nb_samples: i32) -> Result<i32, i32> {
        if nb_samples < 0 {
            return Err(AVERROR_EINVAL);
        }
        if nb_samples == 0 {
            return Ok(0);
        }
        let bytes = self.plane_bytes(nb_samples)?;
        self.check_plane_lengths(data.iter().map(|plane| plane.len()), bytes)?;

        if self.space() < nb_samples {
            let current_size = self.nb_samples;
            let max = i32::MAX / 2;
            if nb_samples > max.saturating_sub(current_size) {
                return Err(AVERROR_EINVAL);
            }
            self.realloc(2 * (current_size + nb_samples))?;
        }

        for (buffer, plane) in self.buffers.iter_mut().zip(data.iter()) {
            buffer.write(&plane[..bytes]).map_err(|_| AVERROR_BUG)?;
        }
        self.nb_samples += nb_samples;
        Ok(nb_samples)
    }

    /// `av_audio_fifo_peek()`: copy samples without removing them.
    pub fn peek(&self, data: &mut [&mut [u8]], nb_samples: i32) -> Result<i32, i32> {
        self.peek_at(data, nb_samples, 0)
    }

    /// `av_audio_fifo_peek_at()`: copy samples at an offset without removing
    /// them.
    pub fn peek_at(
        &self,
        data: &mut [&mut [u8]],
        nb_samples: i32,
        offset: i32,
    ) -> Result<i32, i32> {
        if offset < 0 || offset >= self.nb_samples {
            return Err(AVERROR_EINVAL);
        }
        if nb_samples < 0 {
            return Err(AVERROR_EINVAL);
        }
        let count = nb_samples.min(self.nb_samples);
        if count == 0 {
            return Ok(0);
        }
        if offset > self.nb_samples - count {
            return Err(AVERROR_EINVAL);
        }

        let bytes = self.plane_bytes(count)?;
        let byte_offset = (offset as usize)
            .checked_mul(self.sample_size as usize)
            .ok_or(AVERROR_EINVAL)?;
        self.check_plane_lengths(data.iter().map(|plane| plane.len()), bytes)?;
        for (buffer, plane) in self.buffers.iter().zip(data.iter_mut()) {
            buffer
                .peek(&mut plane[..bytes], byte_offset)
                .map_err(|_| AVERROR_BUG)?;
        }
        Ok(count)
    }

    /// `av_audio_fifo_read()`: copy and remove samples.
    pub fn read(&mut self, data: &mut [&mut [u8]], nb_samples: i32) -> Result<i32, i32> {
        if nb_samples < 0 {
            return Err(AVERROR_EINVAL);
        }
        let count = nb_samples.min(self.nb_samples);
        if count == 0 {
            return Ok(0);
        }

        let bytes = self.plane_bytes(count)?;
        self.check_plane_lengths(data.iter().map(|plane| plane.len()), bytes)?;
        for (buffer, plane) in self.buffers.iter_mut().zip(data.iter_mut()) {
            buffer.read(&mut plane[..bytes]).map_err(|_| AVERROR_BUG)?;
        }
        self.nb_samples -= count;
        Ok(count)
    }

    /// `av_audio_fifo_drain()`: remove samples without copying them.
    pub fn drain(&mut self, nb_samples: i32) -> Result<(), i32> {
        if nb_samples < 0 {
            return Err(AVERROR_EINVAL);
        }
        let count = nb_samples.min(self.nb_samples);
        if count > 0 {
            let bytes = self.plane_bytes(count)?;
            for buffer in &mut self.buffers {
                buffer.drain(bytes).map_err(|_| AVERROR_BUG)?;
            }
            self.nb_samples -= count;
        }
        Ok(())
    }

    /// `av_audio_fifo_reset()`: discard all samples and keep the allocation.
    pub fn reset(&mut self) {
        for buffer in &mut self.buffers {
            buffer.reset();
        }
        self.nb_samples = 0;
    }

    /// `av_audio_fifo_size()`: samples available for reading.
    #[must_use]
    pub fn size(&self) -> i32 {
        self.nb_samples
    }

    /// `av_audio_fifo_space()`: samples available without growing.
    #[must_use]
    pub fn space(&self) -> i32 {
        self.allocated_samples - self.nb_samples
    }
}

/// `av_audio_fifo_alloc()`: allocate a FIFO.
pub fn av_audio_fifo_alloc(
    sample_fmt: i32,
    channels: i32,
    nb_samples: i32,
) -> Result<AudioFifo, i32> {
    AudioFifo::new(sample_fmt, channels, nb_samples)
}

/// `av_audio_fifo_free()`: drop the FIFO and clear the caller's option.
pub fn av_audio_fifo_free(fifo: &mut Option<AudioFifo>) {
    *fifo = None;
}

/// `av_audio_fifo_realloc()`.
pub fn av_audio_fifo_realloc(fifo: &mut AudioFifo, nb_samples: i32) -> Result<(), i32> {
    fifo.realloc(nb_samples)
}

/// `av_audio_fifo_write()`.
pub fn av_audio_fifo_write(
    fifo: &mut AudioFifo,
    data: &[&[u8]],
    nb_samples: i32,
) -> Result<i32, i32> {
    fifo.write(data, nb_samples)
}

/// `av_audio_fifo_peek()`.
pub fn av_audio_fifo_peek(
    fifo: &AudioFifo,
    data: &mut [&mut [u8]],
    nb_samples: i32,
) -> Result<i32, i32> {
    fifo.peek(data, nb_samples)
}

/// `av_audio_fifo_peek_at()`.
pub fn av_audio_fifo_peek_at(
    fifo: &AudioFifo,
    data: &mut [&mut [u8]],
    nb_samples: i32,
    offset: i32,
) -> Result<i32, i32> {
    fifo.peek_at(data, nb_samples, offset)
}

/// `av_audio_fifo_read()`.
pub fn av_audio_fifo_read(
    fifo: &mut AudioFifo,
    data: &mut [&mut [u8]],
    nb_samples: i32,
) -> Result<i32, i32> {
    fifo.read(data, nb_samples)
}

/// `av_audio_fifo_drain()`.
pub fn av_audio_fifo_drain(fifo: &mut AudioFifo, nb_samples: i32) -> Result<(), i32> {
    fifo.drain(nb_samples)
}

/// `av_audio_fifo_reset()`.
pub fn av_audio_fifo_reset(fifo: &mut AudioFifo) {
    fifo.reset();
}

/// `av_audio_fifo_size()`.
#[must_use]
pub fn av_audio_fifo_size(fifo: &AudioFifo) -> i32 {
    fifo.size()
}

/// `av_audio_fifo_space()`.
#[must_use]
pub fn av_audio_fifo_space(fifo: &AudioFifo) -> i32 {
    fifo.space()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::samplefmt::{AV_SAMPLE_FMT_FLTP, AV_SAMPLE_FMT_S16};

    #[test]
    fn planar_write_peek_read_realloc_and_reset() {
        let mut fifo = av_audio_fifo_alloc(AV_SAMPLE_FMT_FLTP, 2, 4).unwrap();
        assert_eq!((fifo.size(), fifo.space()), (0, 4));

        let left: Vec<u8> = (0..16).map(|index| index as u8).collect();
        let right: Vec<u8> = (100..116).map(|index| index as u8).collect();
        assert_eq!(
            av_audio_fifo_write(&mut fifo, &[&left[..12], &right[..12]], 3),
            Ok(3)
        );
        assert_eq!((fifo.size(), fifo.space()), (3, 1));

        let mut peek_left = [0u8; 8];
        let mut peek_right = [0u8; 8];
        let mut planes: [&mut [u8]; 2] = [&mut peek_left, &mut peek_right];
        assert_eq!(av_audio_fifo_peek_at(&fifo, &mut planes, 2, 1), Ok(2));
        assert_eq!(&peek_left[..], &left[4..12]);
        assert_eq!(&peek_right[..], &right[4..12]);
        assert_eq!(fifo.size(), 3);

        let mut read_left = [0u8; 4];
        let mut read_right = [0u8; 4];
        let mut planes: [&mut [u8]; 2] = [&mut read_left, &mut read_right];
        assert_eq!(av_audio_fifo_read(&mut fifo, &mut planes, 1), Ok(1));
        assert_eq!(&read_left[..], &left[..4]);
        assert_eq!(&read_right[..], &right[..4]);
        assert_eq!((fifo.size(), fifo.space()), (2, 2));

        assert_eq!(
            av_audio_fifo_write(&mut fifo, &[&left[..12], &right[..12]], 3),
            Ok(3)
        );
        assert_eq!((fifo.size(), fifo.space()), (5, 5));
        assert_eq!(av_audio_fifo_drain(&mut fifo, 2), Ok(()));
        assert_eq!(fifo.size(), 3);
        av_audio_fifo_reset(&mut fifo);
        assert_eq!((fifo.size(), fifo.space()), (0, 10));
    }

    #[test]
    fn packed_format_uses_one_interleaved_buffer() {
        let mut fifo = av_audio_fifo_alloc(AV_SAMPLE_FMT_S16, 2, 3).unwrap();
        let input: Vec<u8> = (0..8).map(|index| index * 3).collect();
        assert_eq!(av_audio_fifo_write(&mut fifo, &[&input], 2), Ok(2));
        assert_eq!((fifo.size(), fifo.space()), (2, 1));

        let mut peeked = [0u8; 8];
        let mut planes: [&mut [u8]; 1] = [&mut peeked];
        assert_eq!(av_audio_fifo_peek(&fifo, &mut planes, 2), Ok(2));
        assert_eq!(&peeked[..], &input[..]);

        let mut read = [0u8; 4];
        let mut planes: [&mut [u8]; 1] = [&mut read];
        assert_eq!(av_audio_fifo_read(&mut fifo, &mut planes, 1), Ok(1));
        assert_eq!(&read[..], &input[..4]);
        assert_eq!(fifo.size(), 1);
    }

    #[test]
    fn invalid_allocations_planes_and_offsets_are_rejected() {
        assert_eq!(av_audio_fifo_alloc(-1, 2, 4).err(), Some(AVERROR_EINVAL));
        assert_eq!(
            av_audio_fifo_alloc(AV_SAMPLE_FMT_S16, 0, 4).err(),
            Some(AVERROR_EINVAL)
        );
        assert_eq!(
            av_audio_fifo_alloc(AV_SAMPLE_FMT_S16, 2, 0).err(),
            Some(AVERROR_EINVAL)
        );

        let mut fifo = av_audio_fifo_alloc(AV_SAMPLE_FMT_S16, 1, 2).unwrap();
        assert_eq!(
            av_audio_fifo_write(&mut fifo, &[&[0u8; 2]], -1),
            Err(AVERROR_EINVAL)
        );
        assert_eq!(av_audio_fifo_write(&mut fifo, &[], 1), Err(AVERROR_EINVAL));
        assert_eq!(
            av_audio_fifo_write(&mut fifo, &[&[0u8; 1]], 1),
            Err(AVERROR_EINVAL)
        );
        assert_eq!(fifo.size(), 0);

        let mut empty = [0u8; 4];
        let mut planes: [&mut [u8]; 1] = [&mut empty];
        assert_eq!(
            av_audio_fifo_peek(&fifo, &mut planes, 1),
            Err(AVERROR_EINVAL)
        );
        assert_eq!(av_audio_fifo_read(&mut fifo, &mut planes, 1), Ok(0));
        assert_eq!(av_audio_fifo_drain(&mut fifo, -1), Err(AVERROR_EINVAL));

        let input = [1u8, 2, 3, 4];
        assert_eq!(av_audio_fifo_write(&mut fifo, &[&input], 2), Ok(2));
        assert_eq!(
            av_audio_fifo_peek_at(&fifo, &mut planes, 1, 2),
            Err(AVERROR_EINVAL)
        );
        assert_eq!(av_audio_fifo_peek(&fifo, &mut planes, 5), Ok(2));
        assert_eq!(av_audio_fifo_read(&mut fifo, &mut planes, 5), Ok(2));

        assert_eq!(av_audio_fifo_write(&mut fifo, &[&input], 2), Ok(2));
        assert_eq!(av_audio_fifo_drain(&mut fifo, 5), Ok(()));
        assert_eq!(fifo.size(), 0);
    }

    #[test]
    fn short_planes_are_rejected_before_any_write() {
        let mut fifo = av_audio_fifo_alloc(AV_SAMPLE_FMT_FLTP, 2, 2).unwrap();
        let left = [1u8; 4];
        let short = [2u8; 3];
        assert_eq!(
            av_audio_fifo_write(&mut fifo, &[&left, &short], 1),
            Err(AVERROR_EINVAL)
        );
        assert_eq!(fifo.size(), 0);

        let good_left = [9u8; 4];
        let good_right = [8u8; 4];
        assert_eq!(
            av_audio_fifo_write(&mut fifo, &[&good_left, &good_right], 1),
            Ok(1)
        );
        let mut out_left = [0u8; 4];
        let mut out_right = [0u8; 4];
        let mut planes: [&mut [u8]; 2] = [&mut out_left, &mut out_right];
        assert_eq!(av_audio_fifo_read(&mut fifo, &mut planes, 1), Ok(1));
        assert_eq!(out_left, good_left);
        assert_eq!(out_right, good_right);
    }

    #[test]
    fn realloc_grows_without_losing_samples() {
        let mut fifo = av_audio_fifo_alloc(AV_SAMPLE_FMT_S16, 1, 2).unwrap();
        let input = [1u8, 2, 3, 4, 5, 6];
        av_audio_fifo_write(&mut fifo, &[&input], 2).unwrap();
        assert_eq!(av_audio_fifo_realloc(&mut fifo, 8), Ok(()));
        assert_eq!((fifo.size(), fifo.space()), (2, 6));

        let mut out = [0u8; 4];
        let mut planes: [&mut [u8]; 1] = [&mut out];
        assert_eq!(av_audio_fifo_read(&mut fifo, &mut planes, 2), Ok(2));
        assert_eq!(&out[..], &input[..4]);

        assert_eq!(av_audio_fifo_write(&mut fifo, &[&input], 2), Ok(2));
        assert_eq!(av_audio_fifo_realloc(&mut fifo, 1), Ok(()));
        assert_eq!((fifo.size(), fifo.space()), (2, -1));
        assert_eq!(av_audio_fifo_write(&mut fifo, &[&input], 3), Ok(3));
        assert_eq!((fifo.size(), fifo.space()), (5, 5));
    }
}
