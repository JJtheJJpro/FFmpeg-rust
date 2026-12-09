//! Memory limits, checked sizes, duplication and repeated copies.
//!
//! Rust counterpart of `libavutil/mem.c` and `libavutil/mem.h`.
//!
//! The original files are licensed under the GNU Lesser General Public License;
//! see `libavutil/mem.c` in the original tree for the full notice.
//!
//! The C API hands out raw blocks from `av_malloc()` and its relatives. Safe
//! Rust cannot expose uninitialized or freed memory, so blocks here are
//! `Vec<u8>` values that own their bytes and free them when dropped.
//! `av_malloc()` and the new tail of `av_realloc()` are therefore zero-filled;
//! the original leaves those bytes uninitialized. Allocation failure returns
//! `None` instead of a null pointer, and the `INT_MAX` block limit is kept and
//! enforced by these helpers.
//!
//! `av_free()` and `av_freep()` become `drop()`. The `av_dynarray_add*()`
//! pointer-array helpers become `Vec::push()`, so the vector chooses its own
//! capacity instead of the C doubling step.

use crate::error::AVERROR_EINVAL;
use std::sync::atomic::{AtomicUsize, Ordering};

/// `INT_MAX`: the default maximum number of bytes in one block.
pub const AV_MAX_ALLOC_DEFAULT: usize = i32::MAX as usize;

static MAX_ALLOC_SIZE: AtomicUsize = AtomicUsize::new(AV_MAX_ALLOC_DEFAULT);

/// `av_max_alloc()`: set the largest block these helpers will allocate.
pub fn av_max_alloc(max: usize) {
    MAX_ALLOC_SIZE.store(max, Ordering::Relaxed);
}

fn max_alloc_size() -> usize {
    MAX_ALLOC_SIZE.load(Ordering::Relaxed)
}

/// `av_size_mult()`: multiply two sizes, reporting overflow as
/// `AVERROR(EINVAL)`.
pub fn av_size_mult(a: usize, b: usize) -> Result<usize, i32> {
    a.checked_mul(b).ok_or(AVERROR_EINVAL)
}

fn try_zeroed(size: usize) -> Option<Vec<u8>> {
    if size > max_alloc_size() {
        return None;
    }
    let mut block = Vec::new();
    block.try_reserve_exact(size).ok()?;
    block.resize(size, 0);
    Some(block)
}

/// `av_malloc()`: allocate `size` bytes.
///
/// The original returns uninitialized bytes; safe Rust returns zeroed ones.
#[must_use]
pub fn av_malloc(size: usize) -> Option<Vec<u8>> {
    try_zeroed(size)
}

/// `av_mallocz()`: allocate `size` zeroed bytes.
#[must_use]
pub fn av_mallocz(size: usize) -> Option<Vec<u8>> {
    try_zeroed(size)
}

/// `av_malloc_array()`: allocate `nmemb * size` bytes.
#[must_use]
pub fn av_malloc_array(nmemb: usize, size: usize) -> Option<Vec<u8>> {
    av_size_mult(nmemb, size).ok().and_then(av_malloc)
}

/// `av_calloc()`: allocate a zeroed `nmemb * size`-byte array.
#[must_use]
pub fn av_calloc(nmemb: usize, size: usize) -> Option<Vec<u8>> {
    av_size_mult(nmemb, size).ok().and_then(av_mallocz)
}

/// `av_realloc()`: set `block` to `size` bytes, keeping its prefix.
///
/// New bytes are zero in the port. Returns `false` and leaves `block`
/// unchanged when the size is over the limit or the allocation fails.
#[must_use]
pub fn av_realloc(block: &mut Vec<u8>, size: usize) -> bool {
    if size > max_alloc_size() {
        return false;
    }
    if size > block.len() {
        if block.try_reserve_exact(size - block.len()).is_err() {
            return false;
        }
        block.resize(size, 0);
    } else {
        block.truncate(size);
    }
    true
}

/// `av_realloc_f()`: resize to `nelem * elsize` bytes and free `block` when
/// the multiplication or the allocation fails, like the original.
#[must_use]
pub fn av_realloc_f(block: &mut Vec<u8>, nelem: usize, elsize: usize) -> bool {
    let ok = av_size_mult(nelem, elsize).is_ok_and(|size| av_realloc(block, size));
    if !ok {
        *block = Vec::new();
    }
    ok
}

/// `av_realloc_array()`: resize to `nmemb * size` bytes, keeping `block` when
/// the multiplication or the allocation fails.
#[must_use]
pub fn av_realloc_array(block: &mut Vec<u8>, nmemb: usize, size: usize) -> bool {
    av_size_mult(nmemb, size).is_ok_and(|size| av_realloc(block, size))
}

/// `av_strdup()`: copy a NUL-terminated string, including its terminator.
///
/// A slice without a NUL is copied whole and gets one appended.
#[must_use]
pub fn av_strdup(s: &[u8]) -> Vec<u8> {
    let end = s.iter().position(|&byte| byte == 0).unwrap_or(s.len());
    let mut copy = s[..end].to_vec();
    copy.push(0);
    copy
}

/// `av_strndup()`: copy at most `len` bytes of a string up to its first NUL,
/// then append one terminator.
#[must_use]
pub fn av_strndup(s: &[u8], len: usize) -> Vec<u8> {
    let limit = len.min(s.len());
    let end = s[..limit]
        .iter()
        .position(|&byte| byte == 0)
        .unwrap_or(limit);
    let mut copy = s[..end].to_vec();
    copy.push(0);
    copy
}

/// `av_memdup()`: copy `p`.
///
/// The original returns null for a null pointer; a slice is never null.
#[must_use]
pub fn av_memdup(p: &[u8]) -> Vec<u8> {
    p.to_vec()
}

/// `av_memcpy_backptr()`: repeat the `back` bytes before `offset` until
/// `count` bytes at `offset` are filled.
///
/// `back == 0` does nothing, like the original. Returns `AVERROR(EINVAL)`
/// when the window starts before the buffer or the copy runs past its end.
pub fn av_memcpy_backptr(
    buffer: &mut [u8],
    offset: usize,
    back: usize,
    count: usize,
) -> Result<(), i32> {
    if back == 0 {
        return Ok(());
    }
    let Some(end) = offset.checked_add(count) else {
        return Err(AVERROR_EINVAL);
    };
    if back > offset || end > buffer.len() {
        return Err(AVERROR_EINVAL);
    }
    let mut written = 0;
    while written < count {
        let chunk = back.min(count - written);
        let from = offset + written - back;
        let to = offset + written;
        buffer.copy_within(from..from + chunk, to);
        written += chunk;
    }
    Ok(())
}

/// `av_fast_realloc()` growth: the new byte size for a request of `min_size`
/// when the block currently has `current_size` bytes.
///
/// `None` means the request is over the limit, where the original returns
/// null and sets the size to 0. `av_fast_malloc()` and `av_fast_mallocz()`
/// follow the same calculation.
#[must_use]
pub fn av_fast_realloc_size(current_size: usize, min_size: usize) -> Option<usize> {
    if min_size <= current_size {
        return Some(current_size);
    }
    let max_size = max_alloc_size().min(u32::MAX as usize);
    if min_size > max_size {
        return None;
    }
    Some(
        min_size
            .wrapping_add(min_size / 16)
            .wrapping_add(32)
            .max(min_size)
            .min(max_size),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    /// The block limit is global; tests that change it take this lock.
    static TEST_LOCK: Mutex<()> = Mutex::new(());

    fn lock() -> std::sync::MutexGuard<'static, ()> {
        TEST_LOCK
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    #[test]
    fn size_mult_reports_overflow() {
        assert_eq!(av_size_mult(0, 0), Ok(0));
        assert_eq!(av_size_mult(7, 9), Ok(63));
        assert_eq!(av_size_mult(usize::MAX, 1), Ok(usize::MAX));
        assert_eq!(av_size_mult(usize::MAX, 2), Err(AVERROR_EINVAL));
        assert_eq!(av_size_mult(usize::MAX / 2 + 1, 2), Err(AVERROR_EINVAL));
    }

    #[test]
    fn limit_gates_allocations_and_blocks_start_zeroed() {
        let _guard = lock();
        av_max_alloc(64);
        assert!(av_malloc(64).is_some());
        assert!(av_malloc(65).is_none());
        assert_eq!(av_mallocz(8), Some(vec![0; 8]));
        assert!(av_malloc_array(8, 8).is_some());
        assert!(av_malloc_array(9, 8).is_none());
        assert!(av_malloc_array(usize::MAX, 2).is_none());
        assert!(av_calloc(0, 9).is_some());
        av_max_alloc(AV_MAX_ALLOC_DEFAULT);
    }

    #[test]
    fn duplicates_terminate_and_stop_at_nul() {
        assert_eq!(av_strdup(b"abc"), b"abc\0".as_slice());
        assert_eq!(av_strdup(b"a\0b"), b"a\0".as_slice());
        assert_eq!(av_strdup(b""), b"\0".as_slice());
        assert_eq!(av_strndup(b"hello", 3), b"hel\0".as_slice());
        assert_eq!(av_strndup(b"hello", 0), b"\0".as_slice());
        assert_eq!(av_strndup(b"hello\0world", 11), b"hello\0".as_slice());
        assert_eq!(av_strndup(b"hello", 99), b"hello\0".as_slice());
        assert_eq!(av_memdup(b"ab\0c"), b"ab\0c".as_slice());
        assert!(av_memdup(b"").is_empty());
    }

    #[test]
    fn backptr_repeats_the_period_for_every_back() {
        for back in 1..=8usize {
            let mut buffer = vec![0u8; back + 64];
            for (index, byte) in buffer[..back].iter_mut().enumerate() {
                *byte = (0x10 + index) as u8;
            }
            av_memcpy_backptr(&mut buffer, back, back, 64).unwrap();
            assert_eq!(&buffer[back..back + 64], &buffer[..64], "back {back}");
        }

        let mut buffer = [0xaa; 5];
        av_memcpy_backptr(&mut buffer, 0, 0, 5).unwrap();
        assert_eq!(buffer, [0xaa; 5]);
        assert_eq!(av_memcpy_backptr(&mut buffer, 1, 2, 1), Err(AVERROR_EINVAL));
        assert_eq!(av_memcpy_backptr(&mut buffer, 4, 1, 2), Err(AVERROR_EINVAL));
    }

    #[test]
    fn fast_growth_follows_the_original_formula() {
        let _guard = lock();
        av_max_alloc(AV_MAX_ALLOC_DEFAULT);
        assert_eq!(av_fast_realloc_size(0, 0), Some(0));
        assert_eq!(av_fast_realloc_size(10, 10), Some(10));
        assert_eq!(av_fast_realloc_size(0, 1), Some(33));
        assert_eq!(av_fast_realloc_size(100, 200), Some(244));
        av_max_alloc(64);
        assert_eq!(av_fast_realloc_size(0, 64), Some(64));
        assert_eq!(av_fast_realloc_size(0, 65), None);
        av_max_alloc(AV_MAX_ALLOC_DEFAULT);
    }

    #[test]
    fn realloc_keeps_prefix_and_frees_on_failure() {
        let _guard = lock();
        av_max_alloc(AV_MAX_ALLOC_DEFAULT);
        let mut block = b"abcd".to_vec();
        assert!(av_realloc(&mut block, 8));
        assert_eq!(&block[..4], b"abcd");
        assert_eq!(block.len(), 8);
        assert_eq!(&block[4..], &[0, 0, 0, 0]);
        assert!(av_realloc(&mut block, 2));
        assert_eq!(block, b"ab".as_slice());

        av_max_alloc(8);
        assert!(!av_realloc(&mut block, 9));
        assert_eq!(block, b"ab".as_slice());
        let mut failing = b"xy".to_vec();
        assert!(!av_realloc_f(&mut failing, 1, 9));
        assert!(failing.is_empty());
        assert!(!av_realloc_array(&mut failing, 1, 9));
        assert!(failing.is_empty());
        assert!(!av_realloc_f(&mut failing, usize::MAX, 2));
        assert!(failing.is_empty());
        av_max_alloc(AV_MAX_ALLOC_DEFAULT);
    }
}
