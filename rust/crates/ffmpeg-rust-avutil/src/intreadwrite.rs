//! Checked integer reads, writes and block operations.
//!
//! Rust counterpart of `libavutil/intreadwrite.h`.
//!
//! The original file is licensed under the GNU Lesser General Public License;
//! see `libavutil/intreadwrite.h` in the original tree for the full notice.
//!
//! The C macros take raw pointers and do not check the buffer length. The Rust
//! functions take byte slices and return [`None`] when a read, write, copy,
//! swap or zero operation would go past the end. A failed write leaves the
//! buffer unchanged.
//!
//! Rust slices have no alignment requirement, so the aligned `*A` names are
//! aliases of the unaligned functions. `AV_COPY16U()` and `AV_COPY16()` also
//! share one function, as do the other copy widths. The native-endian `RN` and
//! `WN` functions use the target's byte order.
//!
//! The copy and swap functions take separate slices, so Rust's borrow rules
//! reject overlapping buffers. The C macros allow identical or overlapping
//! pointers.

fn read_array<const N: usize>(buf: &[u8]) -> Option<[u8; N]> {
    buf.first_chunk::<N>().copied()
}

fn write_array<const N: usize>(dst: &mut [u8], bytes: [u8; N]) -> Option<()> {
    *dst.first_chunk_mut::<N>()? = bytes;
    Some(())
}

fn copy_bytes<const N: usize>(dst: &mut [u8], src: &[u8]) -> Option<()> {
    write_array(dst, read_array::<N>(src)?)
}

/// `AV_RB8()` and `AV_RL8()`: read one byte.
#[must_use]
pub fn av_rb8(buf: &[u8]) -> Option<u8> {
    buf.first().copied()
}

/// `AV_WB8()` and `AV_WL8()`: write one byte.
pub fn av_wb8(dst: &mut [u8], value: u8) -> Option<()> {
    *dst.first_mut()? = value;
    Some(())
}

/// `AV_RL8()`: the same byte as [`av_rb8`].
#[must_use]
pub fn av_rl8(buf: &[u8]) -> Option<u8> {
    av_rb8(buf)
}

/// `AV_WL8()`: the same byte as [`av_wb8`].
pub fn av_wl8(dst: &mut [u8], value: u8) -> Option<()> {
    av_wb8(dst, value)
}

macro_rules! define_be_read {
    ($name:ident, $ty:ty, $width:literal, $cname:literal) => {
        #[doc = concat!("`", $cname, "`: read a big-endian ", stringify!($ty), " from the first ", $width, " bytes.")]
        #[must_use]
        pub fn $name(buf: &[u8]) -> Option<$ty> {
            Some(<$ty>::from_be_bytes(read_array(buf)?))
        }
    };
}

macro_rules! define_le_read {
    ($name:ident, $ty:ty, $width:literal, $cname:literal) => {
        #[doc = concat!("`", $cname, "`: read a little-endian ", stringify!($ty), " from the first ", $width, " bytes.")]
        #[must_use]
        pub fn $name(buf: &[u8]) -> Option<$ty> {
            Some(<$ty>::from_le_bytes(read_array(buf)?))
        }
    };
}

macro_rules! define_ne_read {
    ($name:ident, $ty:ty, $width:literal, $cname:literal) => {
        #[doc = concat!("`", $cname, "`: read a native-endian ", stringify!($ty), " from the first ", $width, " bytes.")]
        #[must_use]
        pub fn $name(buf: &[u8]) -> Option<$ty> {
            Some(<$ty>::from_ne_bytes(read_array(buf)?))
        }
    };
}

macro_rules! define_be_write {
    ($name:ident, $ty:ty, $width:literal, $cname:literal) => {
        #[doc = concat!("`", $cname, "`: write a big-endian ", stringify!($ty), " to the first ", $width, " bytes.")]
        pub fn $name(dst: &mut [u8], value: $ty) -> Option<()> {
            write_array(dst, value.to_be_bytes())
        }
    };
}

macro_rules! define_le_write {
    ($name:ident, $ty:ty, $width:literal, $cname:literal) => {
        #[doc = concat!("`", $cname, "`: write a little-endian ", stringify!($ty), " to the first ", $width, " bytes.")]
        pub fn $name(dst: &mut [u8], value: $ty) -> Option<()> {
            write_array(dst, value.to_le_bytes())
        }
    };
}

macro_rules! define_ne_write {
    ($name:ident, $ty:ty, $width:literal, $cname:literal) => {
        #[doc = concat!("`", $cname, "`: write a native-endian ", stringify!($ty), " to the first ", $width, " bytes.")]
        pub fn $name(dst: &mut [u8], value: $ty) -> Option<()> {
            write_array(dst, value.to_ne_bytes())
        }
    };
}

define_be_read!(av_rb16, u16, 2, "AV_RB16()");
define_be_read!(av_rb32, u32, 4, "AV_RB32()");
define_be_read!(av_rb64, u64, 8, "AV_RB64()");
define_le_read!(av_rl16, u16, 2, "AV_RL16()");
define_le_read!(av_rl32, u32, 4, "AV_RL32()");
define_le_read!(av_rl64, u64, 8, "AV_RL64()");
define_ne_read!(av_rn16, u16, 2, "AV_RN16()");
define_ne_read!(av_rn32, u32, 4, "AV_RN32()");
define_ne_read!(av_rn64, u64, 8, "AV_RN64()");

define_be_write!(av_wb16, u16, 2, "AV_WB16()");
define_be_write!(av_wb32, u32, 4, "AV_WB32()");
define_be_write!(av_wb64, u64, 8, "AV_WB64()");
define_le_write!(av_wl16, u16, 2, "AV_WL16()");
define_le_write!(av_wl32, u32, 4, "AV_WL32()");
define_le_write!(av_wl64, u64, 8, "AV_WL64()");
define_ne_write!(av_wn16, u16, 2, "AV_WN16()");
define_ne_write!(av_wn32, u32, 4, "AV_WN32()");
define_ne_write!(av_wn64, u64, 8, "AV_WN64()");

/// `AV_RB24()`: read a big-endian 24-bit value.
#[must_use]
pub fn av_rb24(buf: &[u8]) -> Option<u32> {
    let bytes = read_array::<3>(buf)?;
    Some((u32::from(bytes[0]) << 16) | (u32::from(bytes[1]) << 8) | u32::from(bytes[2]))
}

/// `AV_RL24()`: read a little-endian 24-bit value.
#[must_use]
pub fn av_rl24(buf: &[u8]) -> Option<u32> {
    let bytes = read_array::<3>(buf)?;
    Some((u32::from(bytes[2]) << 16) | (u32::from(bytes[1]) << 8) | u32::from(bytes[0]))
}

/// `AV_WB24()`: write the low 24 bits in big-endian order.
pub fn av_wb24(dst: &mut [u8], value: u32) -> Option<()> {
    write_array(dst, [(value >> 16) as u8, (value >> 8) as u8, value as u8])
}

/// `AV_WL24()`: write the low 24 bits in little-endian order.
pub fn av_wl24(dst: &mut [u8], value: u32) -> Option<()> {
    write_array(dst, [value as u8, (value >> 8) as u8, (value >> 16) as u8])
}

/// `AV_RB48()`: read a big-endian 48-bit value.
#[must_use]
pub fn av_rb48(buf: &[u8]) -> Option<u64> {
    let bytes = read_array::<6>(buf)?;
    Some(
        (u64::from(bytes[0]) << 40)
            | (u64::from(bytes[1]) << 32)
            | (u64::from(bytes[2]) << 24)
            | (u64::from(bytes[3]) << 16)
            | (u64::from(bytes[4]) << 8)
            | u64::from(bytes[5]),
    )
}

/// `AV_RL48()`: read a little-endian 48-bit value.
#[must_use]
pub fn av_rl48(buf: &[u8]) -> Option<u64> {
    let bytes = read_array::<6>(buf)?;
    Some(
        (u64::from(bytes[5]) << 40)
            | (u64::from(bytes[4]) << 32)
            | (u64::from(bytes[3]) << 24)
            | (u64::from(bytes[2]) << 16)
            | (u64::from(bytes[1]) << 8)
            | u64::from(bytes[0]),
    )
}

/// `AV_WB48()`: write the low 48 bits in big-endian order.
pub fn av_wb48(dst: &mut [u8], value: u64) -> Option<()> {
    write_array(
        dst,
        [
            (value >> 40) as u8,
            (value >> 32) as u8,
            (value >> 24) as u8,
            (value >> 16) as u8,
            (value >> 8) as u8,
            value as u8,
        ],
    )
}

/// `AV_WL48()`: write the low 48 bits in little-endian order.
pub fn av_wl48(dst: &mut [u8], value: u64) -> Option<()> {
    write_array(
        dst,
        [
            value as u8,
            (value >> 8) as u8,
            (value >> 16) as u8,
            (value >> 24) as u8,
            (value >> 32) as u8,
            (value >> 40) as u8,
        ],
    )
}

macro_rules! define_aligned_read {
    ($name:ident, $target:ident, $ty:ty, $cname:literal) => {
        #[doc = concat!("`", $cname, "`: aligned form of [`", stringify!($target), "`]. Safe slices need no alignment, so this is an alias.")]
        #[inline]
        #[must_use]
        pub fn $name(buf: &[u8]) -> Option<$ty> {
            $target(buf)
        }
    };
}

macro_rules! define_aligned_write {
    ($name:ident, $target:ident, $ty:ty, $cname:literal) => {
        #[doc = concat!("`", $cname, "`: aligned form of [`", stringify!($target), "`]. Safe slices need no alignment, so this is an alias.")]
        #[inline]
        pub fn $name(dst: &mut [u8], value: $ty) -> Option<()> {
            $target(dst, value)
        }
    };
}

define_aligned_read!(av_rba16, av_rb16, u16, "AV_RB16A()");
define_aligned_read!(av_rba32, av_rb32, u32, "AV_RB32A()");
define_aligned_read!(av_rba64, av_rb64, u64, "AV_RB64A()");
define_aligned_read!(av_rla16, av_rl16, u16, "AV_RL16A()");
define_aligned_read!(av_rla32, av_rl32, u32, "AV_RL32A()");
define_aligned_read!(av_rla64, av_rl64, u64, "AV_RL64A()");
define_aligned_read!(av_rna16, av_rn16, u16, "AV_RN16A()");
define_aligned_read!(av_rna32, av_rn32, u32, "AV_RN32A()");
define_aligned_read!(av_rna64, av_rn64, u64, "AV_RN64A()");

define_aligned_write!(av_wba16, av_wb16, u16, "AV_WB16A()");
define_aligned_write!(av_wba32, av_wb32, u32, "AV_WB32A()");
define_aligned_write!(av_wba64, av_wb64, u64, "AV_WB64A()");
define_aligned_write!(av_wla16, av_wl16, u16, "AV_WL16A()");
define_aligned_write!(av_wla32, av_wl32, u32, "AV_WL32A()");
define_aligned_write!(av_wla64, av_wl64, u64, "AV_WL64A()");
define_aligned_write!(av_wna16, av_wn16, u16, "AV_WN16A()");
define_aligned_write!(av_wna32, av_wn32, u32, "AV_WN32A()");
define_aligned_write!(av_wna64, av_wn64, u64, "AV_WN64A()");

macro_rules! define_copy {
    ($name:ident, $width:literal, $cname:literal) => {
        #[doc = concat!("`", $cname, "`: copy ", $width, " bytes.")]
        pub fn $name(dst: &mut [u8], src: &[u8]) -> Option<()> {
            copy_bytes::<$width>(dst, src)
        }
    };
}

define_copy!(av_copy16u, 2, "AV_COPY16U()");
define_copy!(av_copy32u, 4, "AV_COPY32U()");
define_copy!(av_copy64u, 8, "AV_COPY64U()");
define_copy!(av_copy128u, 16, "AV_COPY128U()");
define_copy!(av_copy16, 2, "AV_COPY16()");
define_copy!(av_copy32, 4, "AV_COPY32()");
define_copy!(av_copy64, 8, "AV_COPY64()");
define_copy!(av_copy128, 16, "AV_COPY128()");

macro_rules! define_zero {
    ($name:ident, $width:literal, $cname:literal) => {
        #[doc = concat!("`", $cname, "`: set ", $width, " bytes to zero.")]
        pub fn $name(dst: &mut [u8]) -> Option<()> {
            write_array(dst, [0u8; $width])
        }
    };
}

define_zero!(av_zero16, 2, "AV_ZERO16()");
define_zero!(av_zero32, 4, "AV_ZERO32()");
define_zero!(av_zero64, 8, "AV_ZERO64()");
define_zero!(av_zero128, 16, "AV_ZERO128()");

/// `AV_SWAP64()`: swap the first eight bytes of two buffers.
pub fn av_swap64(a: &mut [u8], b: &mut [u8]) -> Option<()> {
    a.first_chunk_mut::<8>()?
        .swap_with_slice(b.first_chunk_mut::<8>()?);
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_match_both_byte_orders() {
        let bytes = [0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef];

        assert_eq!(av_rb8(&bytes), Some(0x01));
        assert_eq!(av_rl8(&bytes), Some(0x01));
        assert_eq!(av_rb16(&bytes), Some(0x0123));
        assert_eq!(av_rl16(&bytes), Some(0x2301));
        assert_eq!(av_rb24(&bytes), Some(0x0001_2345));
        assert_eq!(av_rl24(&bytes), Some(0x0045_2301));
        assert_eq!(av_rb32(&bytes), Some(0x0123_4567));
        assert_eq!(av_rl32(&bytes), Some(0x6745_2301));
        assert_eq!(av_rb48(&bytes), Some(0x0123_4567_89ab));
        assert_eq!(av_rl48(&bytes), Some(0xab89_6745_2301));
        assert_eq!(av_rb64(&bytes), Some(0x0123_4567_89ab_cdef));
        assert_eq!(av_rl64(&bytes), Some(0xefcd_ab89_6745_2301));

        let native16 = u16::from_ne_bytes([0x01, 0x23]);
        let native32 = u32::from_ne_bytes([0x01, 0x23, 0x45, 0x67]);
        let native64 = u64::from_ne_bytes(bytes);
        assert_eq!(av_rn16(&bytes), Some(native16));
        assert_eq!(av_rn32(&bytes), Some(native32));
        assert_eq!(av_rn64(&bytes), Some(native64));
        assert_eq!(av_rna16(&bytes), Some(native16));
        assert_eq!(av_rna32(&bytes), Some(native32));
        assert_eq!(av_rna64(&bytes), Some(native64));
    }

    #[test]
    fn writes_match_both_byte_orders() {
        let mut buf = [0xaa; 16];
        assert_eq!(av_wl8(&mut buf, 0x5a), Some(()));
        assert_eq!(buf[0], 0x5a);
        assert_eq!(av_wb16(&mut buf, 0x1234), Some(()));
        assert_eq!(&buf[..3], &[0x12, 0x34, 0xaa]);
        assert_eq!(av_wl16(&mut buf, 0x1234), Some(()));
        assert_eq!(&buf[..3], &[0x34, 0x12, 0xaa]);
        assert_eq!(av_wb24(&mut buf, 0x123456), Some(()));
        assert_eq!(&buf[..3], &[0x12, 0x34, 0x56]);
        assert_eq!(av_wl24(&mut buf, 0x123456), Some(()));
        assert_eq!(&buf[..3], &[0x56, 0x34, 0x12]);
        assert_eq!(av_wb32(&mut buf, 0x1234_5678), Some(()));
        assert_eq!(&buf[..4], &[0x12, 0x34, 0x56, 0x78]);
        assert_eq!(av_wl32(&mut buf, 0x1234_5678), Some(()));
        assert_eq!(&buf[..4], &[0x78, 0x56, 0x34, 0x12]);
        assert_eq!(av_wb48(&mut buf, 0x1234_5678_9abc), Some(()));
        assert_eq!(&buf[..6], &[0x12, 0x34, 0x56, 0x78, 0x9a, 0xbc]);
        assert_eq!(av_wl48(&mut buf, 0x1234_5678_9abc), Some(()));
        assert_eq!(&buf[..6], &[0xbc, 0x9a, 0x78, 0x56, 0x34, 0x12]);
        assert_eq!(av_wb64(&mut buf, 0x0123_4567_89ab_cdef), Some(()));
        assert_eq!(
            buf,
            [
                0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef, 0xaa, 0xaa, 0xaa, 0xaa, 0xaa, 0xaa,
                0xaa, 0xaa
            ]
        );
        assert_eq!(av_wl64(&mut buf, 0x0123_4567_89ab_cdef), Some(()));
        assert_eq!(
            buf,
            [
                0xef, 0xcd, 0xab, 0x89, 0x67, 0x45, 0x23, 0x01, 0xaa, 0xaa, 0xaa, 0xaa, 0xaa, 0xaa,
                0xaa, 0xaa
            ]
        );

        assert_eq!(av_wn16(&mut buf, 0x1234), Some(()));
        assert_eq!(&buf[..2], &0x1234u16.to_ne_bytes());
        assert_eq!(av_wn32(&mut buf, 0x1234_5678), Some(()));
        assert_eq!(&buf[..4], &0x1234_5678u32.to_ne_bytes());
        assert_eq!(av_wn64(&mut buf, 0x0123_4567_89ab_cdef), Some(()));
        assert_eq!(&buf[..8], &0x0123_4567_89ab_cdefu64.to_ne_bytes());
        assert_eq!(av_wba16(&mut buf, 0x1234), Some(()));
        assert_eq!(&buf[..2], &[0x12, 0x34]);
        assert_eq!(av_wla32(&mut buf, 0x1234_5678), Some(()));
        assert_eq!(&buf[..4], &[0x78, 0x56, 0x34, 0x12]);
        assert_eq!(av_wna64(&mut buf, 0x0123_4567_89ab_cdef), Some(()));
        assert_eq!(&buf[..8], &0x0123_4567_89ab_cdefu64.to_ne_bytes());
    }

    #[test]
    fn copy_swap_and_zero_helpers_work() {
        let src = [
            0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef, 0x10, 0x32, 0x54, 0x76, 0x98, 0xba,
            0xdc, 0xfe,
        ];
        let mut dst = [0xaa; 32];
        assert_eq!(av_copy16u(&mut dst[1..], &src), Some(()));
        assert_eq!(&dst[1..3], &src[..2]);
        assert_eq!(av_copy32(&mut dst[1..], &src), Some(()));
        assert_eq!(&dst[1..5], &src[..4]);
        assert_eq!(av_copy64u(&mut dst[1..], &src), Some(()));
        assert_eq!(&dst[1..9], &src[..8]);
        assert_eq!(av_copy128(&mut dst[1..], &src), Some(()));
        assert_eq!(&dst[1..17], &src[..]);

        assert_eq!(av_zero16(&mut dst[2..]), Some(()));
        assert_eq!(&dst[2..4], &[0, 0]);
        assert_eq!(av_zero32(&mut dst[2..]), Some(()));
        assert_eq!(&dst[2..6], &[0; 4]);
        assert_eq!(av_zero64(&mut dst[2..]), Some(()));
        assert_eq!(&dst[2..10], &[0; 8]);
        assert_eq!(av_zero128(&mut dst[2..]), Some(()));
        assert_eq!(&dst[2..18], &[0; 16]);

        let mut a = *b"abcdefgh";
        let mut b = *b"12345678";
        assert_eq!(av_swap64(&mut a, &mut b), Some(()));
        assert_eq!(&a, b"12345678");
        assert_eq!(&b, b"abcdefgh");
    }

    #[test]
    fn short_buffers_are_rejected_without_changes() {
        assert_eq!(av_rb8(&[]), None);
        assert_eq!(av_rb16(&[0x12]), None);
        assert_eq!(av_rl24(&[0x12, 0x34]), None);
        assert_eq!(av_rb48(&[0; 5]), None);
        assert_eq!(av_rn64(&[0; 7]), None);

        assert_eq!(av_wb8(&mut [], 0), None);
        let mut short = [0xaa; 2];
        assert_eq!(av_wb32(&mut short, 0x1234_5678), None);
        assert_eq!(short, [0xaa; 2]);

        let mut short_copy = [0xaa; 15];
        assert_eq!(av_copy128(&mut short_copy, &[0; 16]), None);
        assert_eq!(short_copy, [0xaa; 15]);
        let mut short_zero = [0xaa; 7];
        assert_eq!(av_zero64(&mut short_zero), None);
        assert_eq!(short_zero, [0xaa; 7]);

        let mut a = [0xaa; 7];
        let mut b = [0xbb; 8];
        assert_eq!(av_swap64(&mut a, &mut b), None);
        assert_eq!(a, [0xaa; 7]);
        assert_eq!(b, [0xbb; 8]);
    }
}
