//! Fixed-size-element FIFOs.
//!
//! Rust counterpart of `libavutil/fifo.c` and `libavutil/fifo.h`.
//!
//! The original exposes a byte buffer with element-sized reads, writes and
//! callbacks. Here [`Fifo`] keeps the same ring bookkeeping in a `Vec<u8>`, and
//! the public API accepts byte slices. Every slice length must be a multiple of
//! [`Fifo::elem_size`]. Invalid sizes and insufficient space return an
//! `AVERROR` code instead of asserting or moving out of bounds.

use crate::error::{AVERROR_EINVAL, AVERROR_ENOMEM, AVERROR_ENOSPC};

/// `AV_FIFO_FLAG_AUTO_GROW`: grow on writes up to the auto-grow limit.
pub const AV_FIFO_FLAG_AUTO_GROW: u32 = 1 << 0;

/// The default auto-grow limit from `fifo.c`.
const AUTO_GROW_DEFAULT_BYTES: usize = 1024 * 1024;

/// `AVFifo`: a FIFO of fixed-size elements.
pub struct Fifo {
    buffer: Vec<u8>,
    elem_size: usize,
    nb_elems: usize,
    offset_r: usize,
    offset_w: usize,
    // Distinguishes `offset_r == offset_w` for a full and an empty FIFO.
    is_empty: bool,
    flags: u32,
    auto_grow_limit: usize,
}

/// `AVFifo` in the original's spelling.
pub type AVFifo = Fifo;

impl Fifo {
    fn new(nb_elems: usize, elem_size: usize, flags: u32) -> Result<Self, i32> {
        if elem_size == 0 {
            return Err(AVERROR_EINVAL);
        }
        let size = nb_elems.checked_mul(elem_size).ok_or(AVERROR_ENOMEM)?;
        let mut buffer = Vec::new();
        buffer.try_reserve_exact(size).map_err(|_| AVERROR_ENOMEM)?;
        buffer.resize(size, 0);
        Ok(Self {
            buffer,
            elem_size,
            nb_elems,
            offset_r: 0,
            offset_w: 0,
            is_empty: true,
            flags,
            auto_grow_limit: (AUTO_GROW_DEFAULT_BYTES / elem_size).max(1),
        })
    }

    /// The size of one element in bytes.
    #[must_use]
    pub fn elem_size(&self) -> usize {
        self.elem_size
    }

    /// Set the largest element count that auto-growing may reach.
    pub fn set_auto_grow_limit(&mut self, max_elems: usize) {
        self.auto_grow_limit = max_elems;
    }

    /// The number of elements that can be read.
    #[must_use]
    pub fn can_read(&self) -> usize {
        if self.offset_w <= self.offset_r && !self.is_empty {
            self.nb_elems - self.offset_r + self.offset_w
        } else {
            self.offset_w - self.offset_r
        }
    }

    /// The number of elements that fit without growing.
    #[must_use]
    pub fn can_write(&self) -> usize {
        self.nb_elems - self.can_read()
    }

    fn byte_len(&self, elems: usize) -> Result<usize, i32> {
        elems.checked_mul(self.elem_size).ok_or(AVERROR_EINVAL)
    }

    fn elems_from_bytes(&self, bytes: usize) -> Result<usize, i32> {
        if !bytes.is_multiple_of(self.elem_size) {
            return Err(AVERROR_EINVAL);
        }
        Ok(bytes / self.elem_size)
    }

    /// `av_fifo_grow2()`: add `inc` elements of capacity.
    ///
    /// The old contents stay in read order. On failure the FIFO is unchanged.
    pub fn grow(&mut self, inc: usize) -> Result<(), i32> {
        let new_elems = self.nb_elems.checked_add(inc).ok_or(AVERROR_EINVAL)?;
        let new_bytes = new_elems
            .checked_mul(self.elem_size)
            .ok_or(AVERROR_ENOMEM)?;
        self.buffer
            .try_reserve_exact(new_bytes - self.buffer.len())
            .map_err(|_| AVERROR_ENOMEM)?;
        self.buffer.resize(new_bytes, 0);

        if self.offset_w <= self.offset_r && !self.is_empty {
            let old_elems = self.nb_elems;
            let copy = inc.min(self.offset_w);
            let copy_bytes = self.byte_len(copy)?;
            let old_bytes = self.byte_len(old_elems)?;
            self.buffer.copy_within(0..copy_bytes, old_bytes);
            if copy < self.offset_w {
                let remaining = self.byte_len(self.offset_w - copy)?;
                self.buffer
                    .copy_within(copy_bytes..copy_bytes + remaining, 0);
                self.offset_w -= copy;
            } else {
                self.offset_w = if copy == inc { 0 } else { old_elems + copy };
            }
        }

        self.nb_elems = new_elems;
        Ok(())
    }

    fn ensure_space(&mut self, to_write: usize) -> Result<(), i32> {
        let can_write = self.can_write();
        let need = to_write.saturating_sub(can_write);
        if need == 0 {
            return Ok(());
        }

        let can_grow = self.auto_grow_limit.saturating_sub(self.nb_elems);
        if self.flags & AV_FIFO_FLAG_AUTO_GROW != 0 && need <= can_grow {
            let inc = if need < can_grow / 2 {
                need.checked_mul(2).ok_or(AVERROR_ENOMEM)?
            } else {
                can_grow
            };
            return self.grow(inc);
        }
        Err(AVERROR_ENOSPC)
    }

    /// `av_fifo_write()`: append whole elements.
    pub fn write(&mut self, data: &[u8]) -> Result<(), i32> {
        let to_write = self.elems_from_bytes(data.len())?;
        self.ensure_space(to_write)?;

        let mut source = data;
        let mut offset_w = self.offset_w;
        while !source.is_empty() {
            let len = (self.nb_elems - offset_w).min(source.len() / self.elem_size);
            let bytes = len * self.elem_size;
            let start = offset_w * self.elem_size;
            self.buffer[start..start + bytes].copy_from_slice(&source[..bytes]);
            source = &source[bytes..];
            offset_w += len;
            if offset_w >= self.nb_elems {
                offset_w = 0;
            }
        }
        self.offset_w = offset_w;
        if !data.is_empty() {
            self.is_empty = false;
        }
        Ok(())
    }

    /// `av_fifo_write_from_cb()`: fill the FIFO from a callback.
    ///
    /// `requested` is the maximum number of elements to write. The callback
    /// receives a writable byte slice and returns the number of bytes it used,
    /// which must be a multiple of the element size. It may be called more than
    /// once. The return value is the number of elements written; on a callback
    /// error the written elements stay in the FIFO.
    pub fn write_from_cb<F>(&mut self, requested: usize, mut read_cb: F) -> Result<usize, i32>
    where
        F: FnMut(&mut [u8]) -> Result<usize, i32>,
    {
        self.ensure_space(requested)?;

        let mut to_write = requested;
        let mut offset_w = self.offset_w;
        let mut written = 0usize;
        let mut error = 0i32;
        while to_write > 0 {
            let len = (self.nb_elems - offset_w).min(to_write);
            let bytes = len * self.elem_size;
            let start = offset_w * self.elem_size;
            match read_cb(&mut self.buffer[start..start + bytes]) {
                Ok(used) => {
                    if used > bytes || !used.is_multiple_of(self.elem_size) {
                        error = AVERROR_EINVAL;
                        break;
                    }
                    let elems = used / self.elem_size;
                    if elems == 0 {
                        break;
                    }
                    offset_w += elems;
                    if offset_w >= self.nb_elems {
                        offset_w = 0;
                    }
                    to_write -= elems;
                    written += elems;
                }
                Err(ret) => {
                    error = ret;
                    break;
                }
            }
        }
        self.offset_w = offset_w;
        if written > 0 {
            self.is_empty = false;
        }
        if error != 0 { Err(error) } else { Ok(written) }
    }

    fn ring_position(&self, offset: usize) -> usize {
        if self.offset_r >= self.nb_elems - offset {
            self.offset_r - (self.nb_elems - offset)
        } else {
            self.offset_r + offset
        }
    }

    fn copy_from_ring(&self, out: &mut [u8], offset: usize) {
        let mut source = self.ring_position(offset);
        let mut written = 0usize;
        while written < out.len() {
            let len = (self.nb_elems - source).min((out.len() - written) / self.elem_size);
            let bytes = len * self.elem_size;
            let start = source * self.elem_size;
            out[written..written + bytes].copy_from_slice(&self.buffer[start..start + bytes]);
            written += bytes;
            source = if source + len >= self.nb_elems {
                0
            } else {
                source + len
            };
        }
    }

    /// `av_fifo_peek()`: copy elements without removing them.
    pub fn peek(&self, out: &mut [u8], offset: usize) -> Result<(), i32> {
        let elems = self.elems_from_bytes(out.len())?;
        let can_read = self.can_read();
        if offset > can_read || elems > can_read - offset {
            return Err(AVERROR_EINVAL);
        }
        self.copy_from_ring(out, offset);
        Ok(())
    }

    fn drain_elems(&mut self, size: usize) {
        let can_read = self.can_read();
        if size == can_read {
            self.is_empty = true;
        }
        if self.offset_r >= self.nb_elems - size {
            self.offset_r -= self.nb_elems - size;
        } else {
            self.offset_r += size;
        }
    }

    /// `av_fifo_read()`: copy and remove whole elements.
    pub fn read(&mut self, out: &mut [u8]) -> Result<(), i32> {
        let elems = self.elems_from_bytes(out.len())?;
        if elems > self.can_read() {
            return Err(AVERROR_EINVAL);
        }
        self.copy_from_ring(out, 0);
        self.drain_elems(elems);
        Ok(())
    }

    fn peek_to_cb_count<F>(&self, requested: usize, offset: usize, write_cb: &mut F) -> (usize, i32)
    where
        F: FnMut(&[u8]) -> Result<usize, i32>,
    {
        let can_read = self.can_read();
        if offset > can_read || requested > can_read - offset {
            return (0, AVERROR_EINVAL);
        }

        let mut to_read = requested;
        let mut source = self.ring_position(offset);
        let mut read = 0usize;
        let mut error = 0i32;
        while to_read > 0 {
            let len = (self.nb_elems - source).min(to_read);
            let bytes = len * self.elem_size;
            let start = source * self.elem_size;
            match write_cb(&self.buffer[start..start + bytes]) {
                Ok(used) => {
                    if used > bytes || !used.is_multiple_of(self.elem_size) {
                        error = AVERROR_EINVAL;
                        break;
                    }
                    let elems = used / self.elem_size;
                    if elems == 0 {
                        break;
                    }
                    source += elems;
                    if source >= self.nb_elems {
                        source = 0;
                    }
                    to_read -= elems;
                    read += elems;
                }
                Err(ret) => {
                    error = ret;
                    break;
                }
            }
        }
        (read, error)
    }

    /// `av_fifo_read_to_cb()`: read into a callback and remove what it used.
    ///
    /// The callback receives a readable byte slice and returns the number of
    /// bytes it used. The return value is the number of elements read; on a
    /// callback error the elements it already used are removed.
    pub fn read_to_cb<F>(&mut self, requested: usize, mut write_cb: F) -> Result<usize, i32>
    where
        F: FnMut(&[u8]) -> Result<usize, i32>,
    {
        let (read, error) = self.peek_to_cb_count(requested, 0, &mut write_cb);
        if read > 0 {
            self.drain_elems(read);
        }
        if error != 0 { Err(error) } else { Ok(read) }
    }

    /// `av_fifo_peek_to_cb()`: read into a callback without removing anything.
    pub fn peek_to_cb<F>(
        &self,
        requested: usize,
        offset: usize,
        mut write_cb: F,
    ) -> Result<usize, i32>
    where
        F: FnMut(&[u8]) -> Result<usize, i32>,
    {
        let (read, error) = self.peek_to_cb_count(requested, offset, &mut write_cb);
        if error != 0 { Err(error) } else { Ok(read) }
    }

    /// `av_fifo_drain2()`: discard elements.
    ///
    /// Returns `AVERROR(EINVAL)` when `size` is larger than the readable
    /// element count; the original asserts in that case.
    pub fn drain(&mut self, size: usize) -> Result<(), i32> {
        if size > self.can_read() {
            return Err(AVERROR_EINVAL);
        }
        self.drain_elems(size);
        Ok(())
    }

    /// `av_fifo_reset2()`: discard all contents and keep the capacity.
    pub fn reset(&mut self) {
        self.offset_r = 0;
        self.offset_w = 0;
        self.is_empty = true;
    }
}

/// `av_fifo_alloc2()`: create a FIFO.
pub fn av_fifo_alloc2(nb_elems: usize, elem_size: usize, flags: u32) -> Result<Fifo, i32> {
    Fifo::new(nb_elems, elem_size, flags)
}

/// `av_fifo_elem_size()`.
#[must_use]
pub fn av_fifo_elem_size(fifo: &Fifo) -> usize {
    fifo.elem_size()
}

/// `av_fifo_auto_grow_limit()`.
pub fn av_fifo_auto_grow_limit(fifo: &mut Fifo, max_elems: usize) {
    fifo.set_auto_grow_limit(max_elems);
}

/// `av_fifo_can_read()`.
#[must_use]
pub fn av_fifo_can_read(fifo: &Fifo) -> usize {
    fifo.can_read()
}

/// `av_fifo_can_write()`.
#[must_use]
pub fn av_fifo_can_write(fifo: &Fifo) -> usize {
    fifo.can_write()
}

/// `av_fifo_grow2()`.
pub fn av_fifo_grow2(fifo: &mut Fifo, inc: usize) -> Result<(), i32> {
    fifo.grow(inc)
}

/// `av_fifo_write()`.
pub fn av_fifo_write(fifo: &mut Fifo, data: &[u8]) -> Result<(), i32> {
    fifo.write(data)
}

/// `av_fifo_write_from_cb()`.
pub fn av_fifo_write_from_cb<F>(fifo: &mut Fifo, requested: usize, read_cb: F) -> Result<usize, i32>
where
    F: FnMut(&mut [u8]) -> Result<usize, i32>,
{
    fifo.write_from_cb(requested, read_cb)
}

/// `av_fifo_read()`.
pub fn av_fifo_read(fifo: &mut Fifo, out: &mut [u8]) -> Result<(), i32> {
    fifo.read(out)
}

/// `av_fifo_read_to_cb()`.
pub fn av_fifo_read_to_cb<F>(fifo: &mut Fifo, requested: usize, write_cb: F) -> Result<usize, i32>
where
    F: FnMut(&[u8]) -> Result<usize, i32>,
{
    fifo.read_to_cb(requested, write_cb)
}

/// `av_fifo_peek()`.
pub fn av_fifo_peek(fifo: &Fifo, out: &mut [u8], offset: usize) -> Result<(), i32> {
    fifo.peek(out, offset)
}

/// `av_fifo_peek_to_cb()`.
pub fn av_fifo_peek_to_cb<F>(
    fifo: &Fifo,
    requested: usize,
    offset: usize,
    write_cb: F,
) -> Result<usize, i32>
where
    F: FnMut(&[u8]) -> Result<usize, i32>,
{
    fifo.peek_to_cb(requested, offset, write_cb)
}

/// `av_fifo_drain2()`.
pub fn av_fifo_drain2(fifo: &mut Fifo, size: usize) -> Result<(), i32> {
    fifo.drain(size)
}

/// `av_fifo_reset2()`.
pub fn av_fifo_reset2(fifo: &mut Fifo) {
    fifo.reset();
}

/// `av_fifo_freep2()`: drop the FIFO and clear the caller's option.
pub fn av_fifo_freep2(fifo: &mut Option<Fifo>) {
    *fifo = None;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::AVERROR_EIO;

    #[test]
    fn writes_reads_and_wraps_in_element_order() {
        let mut fifo = av_fifo_alloc2(4, 2, 0).unwrap();
        assert_eq!(av_fifo_elem_size(&fifo), 2);
        assert_eq!(av_fifo_can_read(&fifo), 0);
        assert_eq!(av_fifo_can_write(&fifo), 4);

        av_fifo_write(&mut fifo, &[0, 1, 2, 3, 4, 5]).unwrap();
        assert_eq!(av_fifo_can_read(&fifo), 3);
        assert_eq!(av_fifo_can_write(&fifo), 1);

        let mut peek = [0u8; 4];
        av_fifo_peek(&fifo, &mut peek, 1).unwrap();
        assert_eq!(peek, [2, 3, 4, 5]);
        assert_eq!(av_fifo_can_read(&fifo), 3);

        let mut out = [0u8; 2];
        av_fifo_read(&mut fifo, &mut out).unwrap();
        assert_eq!(out, [0, 1]);
        assert_eq!(av_fifo_can_read(&fifo), 2);
        assert_eq!(av_fifo_can_write(&fifo), 2);

        av_fifo_write(&mut fifo, &[6, 7, 8, 9]).unwrap();
        assert_eq!(av_fifo_can_read(&fifo), 4);
        assert_eq!(av_fifo_can_write(&fifo), 0);
        assert_eq!(av_fifo_write(&mut fifo, &[10, 11]), Err(AVERROR_ENOSPC));
        assert_eq!(av_fifo_can_read(&fifo), 4);

        let mut all = [0u8; 8];
        av_fifo_peek(&fifo, &mut all, 0).unwrap();
        assert_eq!(all, [2, 3, 4, 5, 6, 7, 8, 9]);

        av_fifo_grow2(&mut fifo, 2).unwrap();
        assert_eq!(av_fifo_can_write(&fifo), 2);
        av_fifo_write(&mut fifo, &[10, 11]).unwrap();
        assert_eq!(av_fifo_can_read(&fifo), 5);
        assert_eq!(av_fifo_can_write(&fifo), 1);

        av_fifo_drain2(&mut fifo, 3).unwrap();
        let mut rest = [0u8; 4];
        av_fifo_read(&mut fifo, &mut rest).unwrap();
        assert_eq!(rest, [8, 9, 10, 11]);
        assert_eq!(av_fifo_can_read(&fifo), 0);
        assert_eq!(av_fifo_read(&mut fifo, &mut rest[..2]), Err(AVERROR_EINVAL));
    }

    #[test]
    fn auto_grow_respects_its_limit_and_failures_are_atomic() {
        let mut fifo = av_fifo_alloc2(1, 3, AV_FIFO_FLAG_AUTO_GROW).unwrap();
        av_fifo_auto_grow_limit(&mut fifo, 4);

        av_fifo_write(&mut fifo, &[0, 1, 2, 3, 4, 5]).unwrap();
        assert_eq!(av_fifo_can_read(&fifo), 2);
        assert_eq!(av_fifo_can_write(&fifo), 2);
        av_fifo_write(&mut fifo, &[6, 7, 8, 9, 10, 11]).unwrap();
        assert_eq!(av_fifo_can_write(&fifo), 0);

        av_fifo_auto_grow_limit(&mut fifo, 4);
        assert_eq!(av_fifo_write(&mut fifo, &[12, 13, 14]), Err(AVERROR_ENOSPC));
        assert_eq!(av_fifo_can_read(&fifo), 4);

        av_fifo_reset2(&mut fifo);
        assert_eq!(av_fifo_can_write(&fifo), 4);

        let mut limited = av_fifo_alloc2(1, 3, AV_FIFO_FLAG_AUTO_GROW).unwrap();
        av_fifo_auto_grow_limit(&mut limited, 2);
        assert_eq!(
            av_fifo_write(&mut limited, &[0, 1, 2, 3, 4, 5, 6, 7, 8]),
            Err(AVERROR_ENOSPC)
        );
        assert_eq!(av_fifo_can_read(&limited), 0);
    }

    #[test]
    fn wrapped_growth_keeps_read_order_when_it_moves_data_down() {
        let mut fifo = av_fifo_alloc2(6, 1, 0).unwrap();
        av_fifo_write(&mut fifo, &[0, 1, 2, 3, 4, 5]).unwrap();

        let mut out = [0u8; 2];
        av_fifo_read(&mut fifo, &mut out).unwrap();
        assert_eq!(out, [0, 1]);
        av_fifo_write(&mut fifo, &[6, 7]).unwrap();
        assert_eq!(av_fifo_can_write(&fifo), 0);

        av_fifo_grow2(&mut fifo, 1).unwrap();
        assert_eq!(av_fifo_can_read(&fifo), 6);
        assert_eq!(av_fifo_can_write(&fifo), 1);
        let mut all = [0u8; 6];
        av_fifo_peek(&fifo, &mut all, 0).unwrap();
        assert_eq!(all, [2, 3, 4, 5, 6, 7]);

        av_fifo_write(&mut fifo, &[8]).unwrap();
        let mut all = [0u8; 7];
        av_fifo_read(&mut fifo, &mut all).unwrap();
        assert_eq!(all, [2, 3, 4, 5, 6, 7, 8]);
        assert_eq!(av_fifo_can_read(&fifo), 0);
    }

    #[test]
    fn callbacks_can_write_partial_chunks_and_read_without_peeking() {
        let mut fifo = av_fifo_alloc2(4, 2, 0).unwrap();
        let mut next = 0u8;
        let written = av_fifo_write_from_cb(&mut fifo, 4, |buf| {
            let bytes = buf.len().min(4);
            for byte in &mut buf[..bytes] {
                *byte = next;
                next = next.wrapping_add(1);
            }
            Ok(bytes)
        })
        .unwrap();
        assert_eq!(written, 4);
        assert_eq!(av_fifo_can_read(&fifo), 4);

        let mut chunks = Vec::new();
        let read = av_fifo_read_to_cb(&mut fifo, 3, |buf| {
            chunks.push(buf[..2].to_vec());
            Ok(2)
        })
        .unwrap();
        assert_eq!(read, 3);
        assert_eq!(chunks, [vec![0, 1], vec![2, 3], vec![4, 5]]);
        assert_eq!(av_fifo_can_read(&fifo), 1);

        let mut peeked = Vec::new();
        let read = av_fifo_peek_to_cb(&fifo, 1, 0, |buf| {
            peeked.extend_from_slice(buf);
            Ok(2)
        })
        .unwrap();
        assert_eq!(read, 1);
        assert_eq!(peeked, [6, 7]);
        assert_eq!(av_fifo_can_read(&fifo), 1);
    }

    #[test]
    fn callback_errors_and_bad_sizes_leave_valid_state() {
        let mut fifo = av_fifo_alloc2(4, 2, 0).unwrap();
        let mut calls = 0;
        let written = av_fifo_write_from_cb(&mut fifo, 4, |buf| {
            calls += 1;
            if calls == 2 {
                return Err(AVERROR_EIO);
            }
            buf[..2].fill(7);
            Ok(2)
        });
        assert_eq!(written, Err(AVERROR_EIO));
        assert_eq!(av_fifo_can_read(&fifo), 1);

        assert_eq!(av_fifo_write(&mut fifo, &[1]), Err(AVERROR_EINVAL));
        assert_eq!(av_fifo_peek(&fifo, &mut [0; 1], 0), Err(AVERROR_EINVAL));
        assert_eq!(av_fifo_drain2(&mut fifo, 2), Err(AVERROR_EINVAL));
        assert_eq!(av_fifo_can_read(&fifo), 1);
        assert_eq!(av_fifo_alloc2(4, 0, 0).err(), Some(AVERROR_EINVAL));
    }
}
