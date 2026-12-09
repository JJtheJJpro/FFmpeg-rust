//! Lagged Fibonacci and multiplicative pseudorandom generators.
//!
//! Rust counterpart of `libavutil/lfg.c` and `libavutil/lfg.h`.
//!
//! The original files are licensed under the GNU Lesser General Public License;
//! see `libavutil/lfg.c` in the original tree for the full notice.
//!
//! [`Lfg`] owns the 64-word state. `av_lfg_init_from_data()` returns a
//! `Result` and rejects lengths over `UINT_MAX / 128` with `AVERROR(EINVAL)`
//! instead of relying on an `unsigned int` parameter.

use crate::crc::{self, AvCrcId, CrcTable};
use crate::error::AVERROR_EINVAL;
use crate::md5;

/// `AVLFG`: a lagged Fibonacci generator state.
pub struct Lfg {
    state: [u32; 64],
    index: u32,
}

impl Lfg {
    /// `av_lfg_init()`: seed the state with MD5 mixes of `seed`.
    #[must_use]
    pub fn new(seed: u32) -> Self {
        let mut state = [0u32; 64];
        let mut tmp = [0u8; 16];
        for i in (8..64).step_by(4) {
            tmp[..4].copy_from_slice(&seed.to_le_bytes());
            tmp[4] = i as u8;
            tmp = md5::av_md5_sum(&tmp);
            for (j, word) in tmp.as_chunks::<4>().0.iter().enumerate() {
                state[i + j] = u32::from_le_bytes(*word);
            }
        }
        Self { state, index: 0 }
    }

    /// `av_lfg_init_from_data()`: seed 64 state words from CRC segments.
    pub fn from_data(data: &[u8]) -> Result<Self, i32> {
        if data.len() > (u32::MAX / 128) as usize {
            return Err(AVERROR_EINVAL);
        }

        let table = CrcTable::for_id(AvCrcId::Crc32Ieee);
        let mut state = [0u32; 64];
        let mut crc = 1u32;
        let mut beg = 0usize;
        for (segm, slot) in state.iter_mut().enumerate() {
            let end = (segm + 1) * data.len() / 64;
            crc = crc::crc(table, crc, &data[beg..end]);
            *slot = crc;
            beg = end;
        }
        Ok(Self { state, index: 0 })
    }

    /// `av_lfg_get()`: the next 32-bit number from the additive generator.
    #[must_use]
    pub fn get(&mut self) -> u32 {
        let index = self.index;
        let value = self.state[(index.wrapping_sub(24) & 63) as usize]
            .wrapping_add(self.state[(index.wrapping_sub(55) & 63) as usize]);
        self.state[(index & 63) as usize] = value;
        self.index = index.wrapping_add(1);
        value
    }

    /// `av_mlfg_get()`: the next 32-bit number from the multiplicative
    /// generator.
    #[must_use]
    pub fn mlfg_get(&mut self) -> u32 {
        let index = self.index;
        let a = self.state[(index.wrapping_sub(55) & 63) as usize];
        let b = self.state[(index.wrapping_sub(24) & 63) as usize];
        let value = a
            .wrapping_mul(2)
            .wrapping_mul(b)
            .wrapping_add(a)
            .wrapping_add(b);
        self.state[(index & 63) as usize] = value;
        self.index = index.wrapping_add(1);
        value
    }

    /// `av_bmg_get()`: the next pair from the Box-Muller Gaussian generator.
    #[must_use]
    pub fn bmg_get(&mut self) -> [f64; 2] {
        let mut x1;
        let mut x2;
        let mut w;
        loop {
            x1 = 2.0 / f64::from(u32::MAX) * f64::from(self.get()) - 1.0;
            x2 = 2.0 / f64::from(u32::MAX) * f64::from(self.get()) - 1.0;
            w = x1 * x1 + x2 * x2;
            if w < 1.0 {
                break;
            }
        }
        let scale = (-2.0 * w.ln() / w).sqrt();
        [x1 * scale, x2 * scale]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeds_repeat_their_sequence() {
        let mut first = Lfg::new(0x1234_5678);
        let mut second = Lfg::new(0x1234_5678);
        let mut other = Lfg::new(0x9abc_def0);
        let mut differs = false;
        for _ in 0..200 {
            let (a, b) = (first.get(), second.get());
            assert_eq!(a, b);
            differs |= a != other.get();
        }
        assert!(differs);
    }

    #[test]
    fn data_seeding_repeats_its_sequence() {
        let data: Vec<u8> = (0..512).map(|i| (i * 37 + 11) as u8).collect();
        let mut first = Lfg::from_data(&data).unwrap();
        let mut second = Lfg::from_data(&data).unwrap();
        for _ in 0..200 {
            assert_eq!(first.get(), second.get());
        }
    }

    #[test]
    fn gaussian_pairs_are_finite_and_repeatable() {
        let mut first = Lfg::new(1);
        let mut second = Lfg::new(1);
        for _ in 0..100 {
            let pair = first.bmg_get();
            assert_eq!(pair, second.bmg_get());
            assert!(pair[0].is_finite() && pair[1].is_finite());
        }
    }
}
