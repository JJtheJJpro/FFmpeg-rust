//! Reference-counted data buffers and buffer pools.
//!
//! Rust counterpart of `libavutil/buffer.c`, `libavutil/buffer.h` and
//! `libavutil/buffer_internal.h`.
//!
//! The original pairs each `AVBufferRef` with a manually counted `AVBuffer` and
//! frees it through a callback. Here [`BufferRef`] holds an `Arc` of the
//! payload, so the `Arc` count is the reference count and dropping the last
//! reference frees the data. [`av_buffer_create()`] takes ownership of a `Vec`
//! and an optional release closure in place of the C free callback. A pooled
//! buffer returns its allocation to the pool when the last reference drops,
//! and the pool's `pool_free` closure runs after the last buffer is gone.

use std::any::Any;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::error::{AVERROR_EINVAL, AVERROR_ENOMEM};

/// `AV_BUFFER_FLAG_READONLY`: never report the buffer as writable.
pub const AV_BUFFER_FLAG_READONLY: i32 = 1 << 0;

/// User data attached to a buffer or pool, as the original's `void *opaque`.
pub type BufferOpaque = Arc<dyn Any + Send + Sync>;

/// The release callback of [`av_buffer_create()`], the original's `free`.
pub type BufferRelease = Box<dyn FnOnce() + Send + Sync>;

/// The allocator of a [`BufferPool`], the original's `alloc` callback.
///
/// It returns the new bytes and the opaque value of the allocated buffer, the
/// original's `AVBufferRef.buffer->opaque`.
pub type BufferPoolAlloc = Box<
    dyn Fn(usize, Option<BufferOpaque>) -> Option<(Vec<u8>, Option<BufferOpaque>)> + Send + Sync,
>;

/// The pool release callback, the original's `pool_free`.
pub type BufferPoolFree = Box<dyn FnOnce() + Send + Sync>;

struct BufferInner {
    data: Option<Vec<u8>>,
    flags: i32,
    opaque: Option<BufferOpaque>,
    pool_opaque: Option<BufferOpaque>,
    release: Option<BufferRelease>,
    pool: Option<Arc<PoolInner>>,
    reallocatable: bool,
}

impl Drop for BufferInner {
    fn drop(&mut self) {
        let Some(data) = self.data.take() else {
            return;
        };
        if let Some(release) = self.release.take() {
            release();
        }
        if let Some(pool) = self.pool.take() {
            pool.release(data, self.pool_opaque.take());
        }
    }
}

/// A reference to a reference-counted buffer.
///
/// Cloning a reference increments the count; dropping the last one frees the
/// data. `av_buffer_unref()` is therefore the `Drop` implementation and has no
/// separate function here.
#[derive(Clone)]
pub struct BufferRef {
    inner: Arc<BufferInner>,
    offset: usize,
    len: usize,
}

impl BufferRef {
    fn from_parts(
        data: Vec<u8>,
        flags: i32,
        opaque: Option<BufferOpaque>,
        release: Option<BufferRelease>,
        reallocatable: bool,
    ) -> Self {
        let len = data.len();
        Self {
            inner: Arc::new(BufferInner {
                data: Some(data),
                flags,
                opaque,
                pool_opaque: None,
                release,
                pool: None,
                reallocatable,
            }),
            offset: 0,
            len,
        }
    }

    fn from_pool(data: Vec<u8>, pool_opaque: Option<BufferOpaque>, pool: Arc<PoolInner>) -> Self {
        let len = data.len();
        Self {
            inner: Arc::new(BufferInner {
                data: Some(data),
                flags: 0,
                opaque: None,
                pool_opaque,
                release: None,
                pool: Some(pool),
                reallocatable: false,
            }),
            offset: 0,
            len,
        }
    }

    /// The referenced bytes, the original's `data`/`size` pair.
    #[must_use]
    pub fn data(&self) -> &[u8] {
        let data = self
            .inner
            .data
            .as_ref()
            .expect("buffer data exists until drop");
        &data[self.offset..self.offset + self.len]
    }

    /// The referenced bytes mutably.
    ///
    /// Returns `AVERROR(EINVAL)` unless this is the only reference and the
    /// buffer is not read-only, like [`av_buffer_is_writable()`].
    pub fn data_mut(&mut self) -> Result<&mut [u8], i32> {
        if !self.is_writable() {
            return Err(AVERROR_EINVAL);
        }
        let inner = Arc::get_mut(&mut self.inner).ok_or(AVERROR_EINVAL)?;
        let data = inner.data.as_mut().ok_or(AVERROR_EINVAL)?;
        Ok(&mut data[self.offset..self.offset + self.len])
    }

    /// The byte size of this reference, the original's `size`.
    #[must_use]
    pub fn size(&self) -> usize {
        self.len
    }

    /// The `AV_BUFFER_FLAG_*` combination, the original's `flags`.
    #[must_use]
    pub fn flags(&self) -> i32 {
        self.inner.flags
    }

    /// `av_buffer_is_writable()`: true when this is the only reference and the
    /// buffer is not marked read-only.
    #[must_use]
    pub fn is_writable(&self) -> bool {
        self.inner.flags & AV_BUFFER_FLAG_READONLY == 0 && Arc::strong_count(&self.inner) == 1
    }

    /// True when both references describe the same allocation.
    #[must_use]
    pub fn is_same_buffer(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.inner, &other.inner)
    }

    /// The user opaque pointer from [`av_buffer_create()`].
    #[must_use]
    pub fn opaque(&self) -> Option<&(dyn Any + Send + Sync)> {
        self.inner.opaque.as_ref().map(|opaque| opaque.as_ref())
    }
}

fn allocate_data(size: usize) -> Result<Vec<u8>, i32> {
    let mut data = Vec::new();
    data.try_reserve_exact(size).map_err(|_| AVERROR_ENOMEM)?;
    data.resize(size, 0);
    Ok(data)
}

/// `av_buffer_alloc()`: allocate a zero-filled buffer.
///
/// The original leaves the bytes uninitialized; a Rust allocation is zeroed.
pub fn av_buffer_alloc(size: usize) -> Result<BufferRef, i32> {
    Ok(BufferRef::from_parts(
        allocate_data(size)?,
        0,
        None,
        None,
        false,
    ))
}

/// `av_buffer_allocz()`: allocate a zero-filled buffer.
pub fn av_buffer_allocz(size: usize) -> Result<BufferRef, i32> {
    av_buffer_alloc(size)
}

/// `av_buffer_create()`: wrap owned data in a reference-counted buffer.
///
/// `release` replaces the original free callback and runs when the last
/// reference drops. The original's `opaque` is kept for
/// [`av_buffer_get_opaque()`].
pub fn av_buffer_create(
    data: Vec<u8>,
    flags: i32,
    opaque: Option<BufferOpaque>,
    release: Option<BufferRelease>,
) -> BufferRef {
    BufferRef::from_parts(data, flags, opaque, release, false)
}

/// `av_buffer_get_opaque()`: the opaque pointer passed to
/// [`av_buffer_create()`].
#[must_use]
pub fn av_buffer_get_opaque(buf: &BufferRef) -> Option<&(dyn Any + Send + Sync)> {
    buf.opaque()
}

/// `av_buffer_get_ref_count()`: the number of live references.
#[must_use]
pub fn av_buffer_get_ref_count(buf: &BufferRef) -> usize {
    Arc::strong_count(&buf.inner)
}

/// `av_buffer_is_writable()`: true when the caller may write to the data.
#[must_use]
pub fn av_buffer_is_writable(buf: &BufferRef) -> bool {
    buf.is_writable()
}

/// `av_buffer_ref()`: create another reference to the same buffer.
#[must_use]
pub fn av_buffer_ref(buf: &BufferRef) -> BufferRef {
    buf.clone()
}

/// `av_buffer_make_writable()`: replace a shared or read-only reference with a
/// writable copy when necessary.
pub fn av_buffer_make_writable(buf: &mut BufferRef) -> Result<(), i32> {
    if buf.is_writable() {
        return Ok(());
    }
    let data = allocate_data(buf.len)?;
    let mut writable = BufferRef::from_parts(data, 0, None, None, false);
    writable.data_mut()?.copy_from_slice(buf.data());
    *buf = writable;
    Ok(())
}

fn new_reallocatable(size: usize) -> Result<BufferRef, i32> {
    Ok(BufferRef::from_parts(
        allocate_data(size)?,
        0,
        None,
        None,
        true,
    ))
}

/// `av_buffer_realloc()`: resize a buffer, copying the old contents.
///
/// `None` allocates a new reallocatable buffer. A unique, reallocatable,
/// unoffset buffer grows or shrinks in place; any other case allocates a new
/// buffer and copies the smaller of the two sizes. On failure the input is
/// unchanged.
pub fn av_buffer_realloc(buf: &mut Option<BufferRef>, size: usize) -> Result<(), i32> {
    let Some(current) = buf.as_mut() else {
        *buf = Some(new_reallocatable(size)?);
        return Ok(());
    };
    if current.len == size {
        return Ok(());
    }
    if current.inner.reallocatable
        && current.offset == 0
        && current.is_writable()
        && let Some(inner) = Arc::get_mut(&mut current.inner)
        && let Some(data) = inner.data.as_mut()
    {
        data.try_reserve_exact(size.saturating_sub(data.len()))
            .map_err(|_| AVERROR_ENOMEM)?;
        data.resize(size, 0);
        current.len = size;
        return Ok(());
    }

    let mut new = new_reallocatable(size)?;
    let copy = size.min(current.len);
    new.data_mut()?[..copy].copy_from_slice(&current.data()[..copy]);
    *buf = Some(new);
    Ok(())
}

/// `av_buffer_replace()`: make `dst` refer to the same buffer as `src`.
///
/// `src` of `None` clears `dst`, like the original's `av_buffer_unref()` path.
/// The original reports `AVERROR(ENOMEM)` when the new reference cannot be
/// allocated; cloning an `Arc` is infallible here.
pub fn av_buffer_replace(dst: &mut Option<BufferRef>, src: Option<&BufferRef>) {
    match src {
        None => *dst = None,
        Some(src) => {
            if let Some(dst) = dst
                && Arc::ptr_eq(&dst.inner, &src.inner)
            {
                dst.offset = src.offset;
                dst.len = src.len;
                return;
            }
            *dst = Some(src.clone());
        }
    }
}

struct PoolEntry {
    data: Vec<u8>,
    opaque: Option<BufferOpaque>,
}

struct PoolInner {
    size: usize,
    opaque: Option<BufferOpaque>,
    alloc: Option<BufferPoolAlloc>,
    free_list: Mutex<Vec<PoolEntry>>,
    pool_free: Mutex<Option<BufferPoolFree>>,
    uninit: AtomicBool,
}

impl PoolInner {
    fn release(&self, mut data: Vec<u8>, opaque: Option<BufferOpaque>) {
        let mut free_list = self.free_list.lock().expect("buffer pool mutex");
        if self.uninit.load(Ordering::Acquire) {
            return;
        }
        if data.len() != self.size {
            data.resize(self.size, 0);
        }
        free_list.push(PoolEntry { data, opaque });
    }
}

impl Drop for PoolInner {
    fn drop(&mut self) {
        let free_list = self
            .free_list
            .get_mut()
            .unwrap_or_else(|error| error.into_inner());
        free_list.clear();
        let pool_free = self
            .pool_free
            .get_mut()
            .unwrap_or_else(|error| error.into_inner());
        if let Some(pool_free) = pool_free.take() {
            pool_free();
        }
    }
}

/// A pool of fixed-size buffers, the original's `AVBufferPool`.
///
/// Dropping the pool with [`av_buffer_pool_uninit()`] marks it closed; the
/// pool's memory and `pool_free` callback are released after the last buffer
/// returns.
pub struct BufferPool {
    inner: Arc<PoolInner>,
}

impl BufferPool {
    /// The byte size of every buffer this pool hands out.
    #[must_use]
    pub fn size(&self) -> usize {
        self.inner.size
    }

    fn allocate(&self) -> Result<PoolEntry, i32> {
        let (mut data, opaque) = match &self.inner.alloc {
            Some(alloc) => {
                alloc(self.inner.size, self.inner.opaque.clone()).ok_or(AVERROR_ENOMEM)?
            }
            None => (allocate_data(self.inner.size)?, None),
        };
        if data.len() != self.inner.size {
            data.resize(self.inner.size, 0);
        }
        Ok(PoolEntry { data, opaque })
    }
}

/// `av_buffer_pool_init()`: create a pool with the default allocator.
///
/// The original takes the allocator as a second argument; use
/// [`av_buffer_pool_init2()`] for a custom one.
#[must_use]
pub fn av_buffer_pool_init(size: usize) -> BufferPool {
    BufferPool {
        inner: Arc::new(PoolInner {
            size,
            opaque: None,
            alloc: None,
            free_list: Mutex::new(Vec::new()),
            pool_free: Mutex::new(None),
            uninit: AtomicBool::new(false),
        }),
    }
}

/// `av_buffer_pool_init2()`: create a pool with a custom allocator and opaque.
///
/// `alloc` receives the pool's `opaque` and returns the bytes plus the new
/// buffer's own opaque; a different length is resized to the pool size.
/// `pool_free` runs once, after the pool and all its buffers are gone.
#[must_use]
pub fn av_buffer_pool_init2(
    size: usize,
    opaque: Option<BufferOpaque>,
    alloc: Option<BufferPoolAlloc>,
    pool_free: Option<BufferPoolFree>,
) -> BufferPool {
    BufferPool {
        inner: Arc::new(PoolInner {
            size,
            opaque,
            alloc,
            free_list: Mutex::new(Vec::new()),
            pool_free: Mutex::new(pool_free),
            uninit: AtomicBool::new(false),
        }),
    }
}

/// `av_buffer_pool_get()`: get a buffer, reusing a returned allocation.
pub fn av_buffer_pool_get(pool: &BufferPool) -> Result<BufferRef, i32> {
    if pool.inner.uninit.load(Ordering::Acquire) {
        return Err(AVERROR_EINVAL);
    }
    let data = pool
        .inner
        .free_list
        .lock()
        .expect("buffer pool mutex")
        .pop();
    let entry = match data {
        Some(entry) => entry,
        None => pool.allocate()?,
    };
    Ok(BufferRef::from_pool(
        entry.data,
        entry.opaque,
        Arc::clone(&pool.inner),
    ))
}

/// `av_buffer_pool_uninit()`: close the pool and flush unused buffers.
pub fn av_buffer_pool_uninit(pool: BufferPool) {
    pool.inner.uninit.store(true, Ordering::Release);
    pool.inner
        .free_list
        .lock()
        .expect("buffer pool mutex")
        .clear();
}

/// `av_buffer_pool_buffer_get_opaque()`: the opaque value given to
/// [`av_buffer_pool_init2()`].
#[must_use]
pub fn av_buffer_pool_buffer_get_opaque(buf: &BufferRef) -> Option<&(dyn Any + Send + Sync)> {
    buf.inner.pool_opaque.as_ref().map(|opaque| opaque.as_ref())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn pattern(size: usize) -> Vec<u8> {
        (0..size).map(|index| (index * 7 + 3) as u8).collect()
    }

    #[test]
    fn allocation_is_zeroed_and_writable() {
        let buffer = av_buffer_alloc(8).unwrap();
        assert_eq!(buffer.data(), &[0; 8]);
        assert_eq!(buffer.size(), 8);
        assert_eq!(buffer.flags(), 0);
        assert!(buffer.is_writable());
        assert_eq!(av_buffer_get_ref_count(&buffer), 1);

        let empty = av_buffer_alloc(0).unwrap();
        assert!(empty.data().is_empty());
        assert!(empty.is_writable());
    }

    #[test]
    fn references_share_one_allocation() {
        let first = av_buffer_allocz(4).unwrap();
        let second = av_buffer_ref(&first);
        assert!(first.is_same_buffer(&second));
        assert_eq!(av_buffer_get_ref_count(&first), 2);
        assert_eq!(av_buffer_get_ref_count(&second), 2);
        assert!(!first.is_writable());
        assert!(!second.is_writable());

        drop(second);
        assert_eq!(av_buffer_get_ref_count(&first), 1);
        assert!(first.is_writable());
    }

    #[test]
    fn readonly_buffers_are_copied_by_make_writable() {
        let mut buffer = av_buffer_create(pattern(8), AV_BUFFER_FLAG_READONLY, None, None);
        assert!(!buffer.is_writable());
        assert_eq!(av_buffer_make_writable(&mut buffer), Ok(()));
        assert!(buffer.is_writable());
        assert_eq!(buffer.data(), pattern(8));
        assert_eq!(av_buffer_get_ref_count(&buffer), 1);
    }

    #[test]
    fn make_writable_copies_shared_data() {
        let mut first = av_buffer_create(pattern(8), 0, None, None);
        first.data_mut().unwrap()[0] = 0xAA;
        let mut second = av_buffer_ref(&first);
        assert_eq!(av_buffer_make_writable(&mut second), Ok(()));
        assert!(!first.is_same_buffer(&second));
        assert_eq!(first.data(), second.data());
        assert_eq!(av_buffer_get_ref_count(&first), 1);

        second.data_mut().unwrap()[0] = 0x55;
        assert_eq!(first.data()[0], 0xAA);
        assert_eq!(second.data()[0], 0x55);
    }

    #[test]
    fn realloc_grows_shrinks_and_copies_when_shared() {
        let mut grown = None;
        assert_eq!(av_buffer_realloc(&mut grown, 10), Ok(()));
        grown
            .as_mut()
            .unwrap()
            .data_mut()
            .unwrap()
            .copy_from_slice(&pattern(10));
        assert_eq!(av_buffer_realloc(&mut grown, 20), Ok(()));
        assert_eq!(grown.as_ref().unwrap().size(), 20);
        assert_eq!(&grown.as_ref().unwrap().data()[..10], pattern(10));
        assert_eq!(av_buffer_realloc(&mut grown, 4), Ok(()));
        assert_eq!(grown.as_ref().unwrap().size(), 4);
        assert_eq!(grown.as_ref().unwrap().data(), &pattern(10)[..4]);

        let mut shared = Some(av_buffer_ref(grown.as_ref().unwrap()));
        let other = av_buffer_ref(grown.as_ref().unwrap());
        assert_eq!(av_buffer_realloc(&mut shared, 10), Ok(()));
        assert!(!shared.as_ref().unwrap().is_same_buffer(&other));
        assert_eq!(&shared.as_ref().unwrap().data()[..4], &pattern(10)[..4]);
        assert_eq!(other.data(), &pattern(10)[..4]);
        drop(other);

        let created = av_buffer_create(pattern(6), 0, None, None);
        let mut option = Some(created);
        assert_eq!(av_buffer_realloc(&mut option, 10), Ok(()));
        assert_eq!(option.as_ref().unwrap().size(), 10);
        assert_eq!(&option.as_ref().unwrap().data()[..6], pattern(6));
    }

    #[test]
    fn replace_moves_references_and_clears_on_none() {
        let first = av_buffer_create(pattern(4), 0, None, None);
        let second = av_buffer_create(pattern(8), 0, None, None);
        let mut dst = Some(first);
        av_buffer_replace(&mut dst, Some(&second));
        let dst_ref = dst.as_ref().unwrap();
        assert!(dst_ref.is_same_buffer(&second));
        assert_eq!(dst_ref.data(), pattern(8));
        assert_eq!(av_buffer_get_ref_count(&second), 2);

        av_buffer_replace(&mut dst, None);
        assert!(dst.is_none());
        assert_eq!(av_buffer_get_ref_count(&second), 1);
    }

    #[test]
    fn create_reports_opaque_and_runs_release_once() {
        let releases = Arc::new(AtomicUsize::new(0));
        let marker: BufferOpaque = Arc::new(7u32);
        let release = Arc::clone(&releases);
        let buffer = av_buffer_create(
            pattern(4),
            0,
            Some(Arc::clone(&marker)),
            Some(Box::new(move || {
                release.fetch_add(1, Ordering::SeqCst);
            })),
        );
        assert_eq!(
            av_buffer_get_opaque(&buffer).unwrap().downcast_ref::<u32>(),
            Some(&7)
        );
        drop(buffer);
        assert_eq!(releases.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn pool_reuses_buffers_and_frees_after_the_last_one() {
        let allocs = Arc::new(AtomicUsize::new(0));
        let frees = Arc::new(AtomicUsize::new(0));
        let marker: BufferOpaque = Arc::new("pool".to_string());
        let alloc_counter = Arc::clone(&allocs);
        let pool = av_buffer_pool_init2(
            16,
            Some(Arc::clone(&marker)),
            Some(Box::new({
                let marker = Arc::clone(&marker);
                move |size, _pool_opaque| {
                    alloc_counter.fetch_add(1, Ordering::SeqCst);
                    Some((vec![0; size], Some(Arc::clone(&marker))))
                }
            })),
            {
                let frees = Arc::clone(&frees);
                Some(Box::new(move || {
                    frees.fetch_add(1, Ordering::SeqCst);
                }))
            },
        );
        assert_eq!(pool.size(), 16);

        let mut first = av_buffer_pool_get(&pool).unwrap();
        let second = av_buffer_pool_get(&pool).unwrap();
        assert_eq!(allocs.load(Ordering::SeqCst), 2);
        assert_eq!(
            av_buffer_pool_buffer_get_opaque(&first)
                .unwrap()
                .downcast_ref::<String>()
                .map(String::as_str),
            Some("pool")
        );
        first.data_mut().unwrap().copy_from_slice(&pattern(16));
        let first_pointer = first.data().as_ptr();
        drop(first);

        let third = av_buffer_pool_get(&pool).unwrap();
        assert_eq!(allocs.load(Ordering::SeqCst), 2);
        assert_eq!(third.data().as_ptr(), first_pointer);
        assert_eq!(third.data(), pattern(16));
        assert!(third.is_writable());

        av_buffer_pool_uninit(pool);
        assert_eq!(frees.load(Ordering::SeqCst), 0);
        drop(second);
        assert_eq!(frees.load(Ordering::SeqCst), 0);
        drop(third);
        assert_eq!(frees.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn default_pool_reuses_and_has_no_opaque() {
        let pool = av_buffer_pool_init(8);
        let first = av_buffer_pool_get(&pool).unwrap();
        let pointer = first.data().as_ptr();
        assert!(av_buffer_pool_buffer_get_opaque(&first).is_none());
        drop(first);
        let second = av_buffer_pool_get(&pool).unwrap();
        assert_eq!(second.data().as_ptr(), pointer);
        av_buffer_pool_uninit(pool);
    }
}
