//! SHA-512/224, SHA-512/256, SHA-384 and SHA-512 hashing.
//!
//! Rust counterpart of `libavutil/sha512.c` and `libavutil/sha512.h`.
//!
//! The original files are licensed under the GNU Lesser General Public License;
//! see `libavutil/sha512.c` in the original tree for the full notice.
//!
//! [`Sha512`] owns the hash context. [`Sha512::finalize`] consumes it, where the
//! original lets the caller reuse or free an `AVSHA512`; `av_sha512_alloc()`
//! and `av_sha512_size` therefore have no Rust equivalent. The original counts
//! only 64 bits of input length, so the upper half of the 128-bit length field
//! stays zero, as it does here.

use crate::error::AVERROR_EINVAL;

/// The input block size of every hash here, in bytes.
const BLOCK_SIZE: usize = 128;

/// `AVSHA512`: a SHA-512/224, SHA-512/256, SHA-384 or SHA-512 hash context.
pub struct Sha512 {
    /// `digest_len`: digest length in 64-bit words.
    digest_words: usize,
    /// `count`: number of bytes fed so far.
    count: u64,
    /// `buffer`: partial 1024-bit input block.
    buffer: [u8; BLOCK_SIZE],
    /// `state`: the current hash value.
    state: [u64; 8],
}

impl Sha512 {
    /// `av_sha512_init()`: make a context for a digest of `bits` bits.
    ///
    /// `bits` must be 224 (SHA-512/224), 256 (SHA-512/256), 384 (SHA-384) or
    /// 512 (SHA-512). Other widths return `AVERROR(EINVAL)`.
    pub fn new(bits: u32) -> Result<Self, i32> {
        let (digest_words, state) = match bits {
            224 => (
                3,
                [
                    0x8c3d_37c8_1954_4da2,
                    0x73e1_9966_89dc_d4d6,
                    0x1dfa_b7ae_32ff_9c82,
                    0x679d_d514_582f_9fcf,
                    0x0f6d_2b69_7bd4_4da8,
                    0x77e3_6f73_04c4_8942,
                    0x3f9d_85a8_6a1d_36c8,
                    0x1112_e6ad_91d6_92a1,
                ],
            ),
            256 => (
                4,
                [
                    0x2231_2194_fc2b_f72c,
                    0x9f55_5fa3_c84c_64c2,
                    0x2393_b86b_6f53_b151,
                    0x9638_7719_5940_eabd,
                    0x9628_3ee2_a88e_ffe3,
                    0xbe5e_1e25_5386_3992,
                    0x2b01_99fc_2c85_b8aa,
                    0x0eb7_2ddc_81c5_2ca2,
                ],
            ),
            384 => (
                6,
                [
                    0xcbbb_9d5d_c105_9ed8,
                    0x629a_292a_367c_d507,
                    0x9159_015a_3070_dd17,
                    0x152f_ecd8_f70e_5939,
                    0x6733_2667_ffc0_0b31,
                    0x8eb4_4a87_6858_1511,
                    0xdb0c_2e0d_64f9_8fa7,
                    0x47b5_481d_befa_4fa4,
                ],
            ),
            512 => (
                8,
                [
                    0x6a09_e667_f3bc_c908,
                    0xbb67_ae85_84ca_a73b,
                    0x3c6e_f372_fe94_f82b,
                    0xa54f_f53a_5f1d_36f1,
                    0x510e_527f_ade6_82d1,
                    0x9b05_688c_2b3e_6c1f,
                    0x1f83_d9ab_fb41_bd6b,
                    0x5be0_cd19_137e_2179,
                ],
            ),
            _ => return Err(AVERROR_EINVAL),
        };

        Ok(Self {
            digest_words,
            count: 0,
            buffer: [0; BLOCK_SIZE],
            state,
        })
    }

    /// `av_sha512_update()`: add bytes to the hash.
    pub fn update(&mut self, mut data: &[u8]) {
        let mut buffered = (self.count & 127) as usize;
        self.count = self.count.wrapping_add(data.len() as u64);

        if data.len() >= BLOCK_SIZE - buffered {
            let take = BLOCK_SIZE - buffered;
            self.buffer[buffered..].copy_from_slice(&data[..take]);
            sha512_transform(&mut self.state, &self.buffer);
            data = &data[take..];

            let (blocks, remainder) = data.as_chunks::<BLOCK_SIZE>();
            for block in blocks {
                sha512_transform(&mut self.state, block);
            }
            data = remainder;
            buffered = 0;
        }

        self.buffer[buffered..buffered + data.len()].copy_from_slice(data);
    }

    /// `av_sha512_final()`: finish the hash and return the digest.
    ///
    /// Only the first 28, 32, 48 or 64 bytes are meaningful, depending on the
    /// width passed to [`Sha512::new`]; the rest are zero.
    #[must_use]
    pub fn finalize(mut self) -> [u8; 64] {
        let bit_len = self.count.wrapping_mul(8);
        self.update(&[0x80]);
        while self.count & 127 != 112 {
            self.update(&[0]);
        }
        self.update(&[0u8; 8]);
        self.update(&bit_len.to_be_bytes());

        let mut digest = [0u8; 64];
        for (word, out) in self.state[..self.digest_words]
            .iter()
            .zip(digest.as_chunks_mut::<8>().0)
        {
            out.copy_from_slice(&word.to_be_bytes());
        }
        if self.digest_words & 1 != 0 {
            let offset = self.digest_words * 8;
            let tail = (self.state[self.digest_words] >> 32) as u32;
            digest[offset..offset + 4].copy_from_slice(&tail.to_be_bytes());
        }
        digest
    }
}

/// The SHA-512 round constants, from `sha512.c`.
const K512: [u64; 80] = [
    0x428a_2f98_d728_ae22,
    0x7137_4491_23ef_65cd,
    0xb5c0_fbcf_ec4d_3b2f,
    0xe9b5_dba5_8189_dbbc,
    0x3956_c25b_f348_b538,
    0x59f1_11f1_b605_d019,
    0x923f_82a4_af19_4f9b,
    0xab1c_5ed5_da6d_8118,
    0xd807_aa98_a303_0242,
    0x1283_5b01_4570_6fbe,
    0x2431_85be_4ee4_b28c,
    0x550c_7dc3_d5ff_b4e2,
    0x72be_5d74_f27b_896f,
    0x80de_b1fe_3b16_96b1,
    0x9bdc_06a7_25c7_1235,
    0xc19b_f174_cf69_2694,
    0xe49b_69c1_9ef1_4ad2,
    0xefbe_4786_384f_25e3,
    0x0fc1_9dc6_8b8c_d5b5,
    0x240c_a1cc_77ac_9c65,
    0x2de9_2c6f_592b_0275,
    0x4a74_84aa_6ea6_e483,
    0x5cb0_a9dc_bd41_fbd4,
    0x76f9_88da_8311_53b5,
    0x983e_5152_ee66_dfab,
    0xa831_c66d_2db4_3210,
    0xb003_27c8_98fb_213f,
    0xbf59_7fc7_beef_0ee4,
    0xc6e0_0bf3_3da8_8fc2,
    0xd5a7_9147_930a_a725,
    0x06ca_6351_e003_826f,
    0x1429_2967_0a0e_6e70,
    0x27b7_0a85_46d2_2ffc,
    0x2e1b_2138_5c26_c926,
    0x4d2c_6dfc_5ac4_2aed,
    0x5338_0d13_9d95_b3df,
    0x650a_7354_8baf_63de,
    0x766a_0abb_3c77_b2a8,
    0x81c2_c92e_47ed_aee6,
    0x9272_2c85_1482_353b,
    0xa2bf_e8a1_4cf1_0364,
    0xa81a_664b_bc42_3001,
    0xc24b_8b70_d0f8_9791,
    0xc76c_51a3_0654_be30,
    0xd192_e819_d6ef_5218,
    0xd699_0624_5565_a910,
    0xf40e_3585_5771_202a,
    0x106a_a070_32bb_d1b8,
    0x19a4_c116_b8d2_d0c8,
    0x1e37_6c08_5141_ab53,
    0x2748_774c_df8e_eb99,
    0x34b0_bcb5_e19b_48a8,
    0x391c_0cb3_c5c9_5a63,
    0x4ed8_aa4a_e341_8acb,
    0x5b9c_ca4f_7763_e373,
    0x682e_6ff3_d6b2_b8a3,
    0x748f_82ee_5def_b2fc,
    0x78a5_636f_4317_2f60,
    0x84c8_7814_a1f0_ab72,
    0x8cc7_0208_1a64_39ec,
    0x90be_fffa_2363_1e28,
    0xa450_6ceb_de82_bde9,
    0xbef9_a3f7_b2c6_7915,
    0xc671_78f2_e372_532b,
    0xca27_3ece_ea26_619c,
    0xd186_b8c7_21c0_c207,
    0xeada_7dd6_cde0_eb1e,
    0xf57d_4f7f_ee6e_d178,
    0x06f0_67aa_7217_6fba,
    0x0a63_7dc5_a2c8_98a6,
    0x113f_9804_bef9_0dae,
    0x1b71_0b35_131c_471b,
    0x28db_77f5_2304_7d84,
    0x32ca_ab7b_40c7_2493,
    0x3c9e_be0a_15c9_bebc,
    0x431d_67c4_9c10_0d4c,
    0x4cc5_d4be_cb3e_42b6,
    0x597f_299c_fc65_7e2a,
    0x5fcb_6fab_3ad6_faec,
    0x6c44_198c_4a47_5817,
];

/// The 80-round SHA-512 compression function on one block.
fn sha512_transform(state: &mut [u64; 8], block: &[u8; BLOCK_SIZE]) {
    let mut words = [0u64; 80];
    for (i, word) in words[..16].iter_mut().enumerate() {
        *word = u64::from_be_bytes(block[i * 8..i * 8 + 8].try_into().unwrap());
    }
    for i in 16..80 {
        let s0 =
            words[i - 15].rotate_right(1) ^ words[i - 15].rotate_right(8) ^ (words[i - 15] >> 7);
        let s1 =
            words[i - 2].rotate_right(19) ^ words[i - 2].rotate_right(61) ^ (words[i - 2] >> 6);
        words[i] = words[i - 16]
            .wrapping_add(s0)
            .wrapping_add(words[i - 7])
            .wrapping_add(s1);
    }

    let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = *state;
    for (i, word) in words.iter().enumerate() {
        let s1 = e.rotate_right(14) ^ e.rotate_right(18) ^ e.rotate_right(41);
        let ch = (e & f) ^ (!e & g);
        let t1 = h
            .wrapping_add(s1)
            .wrapping_add(ch)
            .wrapping_add(K512[i])
            .wrapping_add(*word);
        let s0 = a.rotate_right(28) ^ a.rotate_right(34) ^ a.rotate_right(39);
        let maj = (a & b) ^ (a & c) ^ (b & c);
        let t2 = s0.wrapping_add(maj);
        h = g;
        g = f;
        f = e;
        e = d.wrapping_add(t1);
        d = c;
        c = b;
        b = a;
        a = t1.wrapping_add(t2);
    }

    state[0] = state[0].wrapping_add(a);
    state[1] = state[1].wrapping_add(b);
    state[2] = state[2].wrapping_add(c);
    state[3] = state[3].wrapping_add(d);
    state[4] = state[4].wrapping_add(e);
    state[5] = state[5].wrapping_add(f);
    state[6] = state[6].wrapping_add(g);
    state[7] = state[7].wrapping_add(h);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sum(bits: u32, data: &[u8]) -> Vec<u8> {
        let mut sha = Sha512::new(bits).unwrap();
        sha.update(data);
        sha.finalize()[..bits as usize / 8].to_vec()
    }

    #[test]
    fn rfc_vectors_match() {
        const BOUNDARY: &str = "abcdefghbcdefghicdefghijdefghijkefghijklfghijklmghijklmnhijklmnoijklmnopjklmnopqklmnopqrlmnopqrsmnopqrstnopqrstu";
        let vectors = [
            (
                224,
                "",
                "6ed0dd02806fa89e25de060c19d3ac86cabb87d6a0ddd05c333b84f4",
            ),
            (
                224,
                "abc",
                "4634270f707b6a54daae7530460842e20e37ed265ceee9a43e8924aa",
            ),
            (
                224,
                BOUNDARY,
                "23fec5bb94d60b23308192640b0c453335d664734fe40e7268674af9",
            ),
            (
                256,
                "",
                "c672b8d1ef56ed28ab87c3622c5114069bdd3ad7b8f9737498d0c01ecef0967a",
            ),
            (
                256,
                "abc",
                "53048e2681941ef99b2e29b76b4c7dabe4c2d0c634fc6d46e0e2f13107e7af23",
            ),
            (
                256,
                BOUNDARY,
                "3928e184fb8690f840da3988121d31be65cb9d3ef83ee6146feac861e19b563a",
            ),
            (
                384,
                "",
                "38b060a751ac96384cd9327eb1b1e36a21fdb71114be07434c0cc7bf63f6e1da274edebfe76f65fbd51ad2f14898b95b",
            ),
            (
                384,
                "abc",
                "cb00753f45a35e8bb5a03d699ac65007272c32ab0eded1631a8b605a43ff5bed8086072ba1e7cc2358baeca134c825a7",
            ),
            (
                384,
                BOUNDARY,
                "09330c33f71147e83d192fc782cd1b4753111b173b3b05d22fa08086e3b0f712fcc7c71a557e2db966c3e9fa91746039",
            ),
            (
                512,
                "",
                "cf83e1357eefb8bdf1542850d66d8007d620e4050b5715dc83f4a921d36ce9ce47d0d13c5d85f2b0ff8318d2877eec2f63b931bd47417a81a538327af927da3e",
            ),
            (
                512,
                "abc",
                "ddaf35a193617abacc417349ae20413112e6fa4e89a97ea20a9eeee64b55d39a2192992a274fc1a836ba3c23a3feebbd454d4423643ce80e2a9ac94fa54ca49f",
            ),
            (
                512,
                BOUNDARY,
                "8e959b75dae313da8cf4f72814fc143f8f7779c6eb9f7fa17299aeadb6889018501d289e4900f7e4331b99dec4b5433ac7d329eeb6dd26545e96e55b874be909",
            ),
        ];
        for (bits, input, expected) in vectors {
            assert_eq!(
                sum(bits, input.as_bytes()),
                hex_decode(expected),
                "SHA-{bits} of {input:?}"
            );
        }
    }

    #[test]
    fn chunked_updates_match_one_shot() {
        let data: Vec<u8> = (0..512).map(|i| (i * 37 + 11) as u8).collect();
        for bits in [224, 256, 384, 512] {
            let expected = sum(bits, &data);
            for chunk in [1usize, 3, 7, 128, 100] {
                let mut sha = Sha512::new(bits).unwrap();
                for piece in data.chunks(chunk) {
                    sha.update(piece);
                }
                let digest = sha.finalize();
                assert_eq!(
                    &digest[..expected.len()],
                    expected.as_slice(),
                    "SHA-{bits} in {chunk}-byte chunks"
                );
            }
        }
    }

    #[test]
    fn invalid_bits_are_rejected() {
        for bits in [0, 160, 1024] {
            let err = Sha512::new(bits).err().expect("invalid width accepted");
            assert_eq!(err, AVERROR_EINVAL, "SHA-{bits}");
        }
    }

    /// Decode a hex string in the test vectors.
    fn hex_decode(text: &str) -> Vec<u8> {
        text.as_bytes()
            .chunks(2)
            .map(|pair| u8::from_str_radix(core::str::from_utf8(pair).unwrap(), 16).unwrap())
            .collect()
    }
}
