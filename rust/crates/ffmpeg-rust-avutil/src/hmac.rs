//! Keyed-hash message authentication.
//!
//! Rust counterpart of `libavutil/hmac.c` and `libavutil/hmac.h`.
//!
//! The original files are licensed under the GNU Lesser General Public License;
//! see `libavutil/hmac.c` in the original tree for the full notice.
//!
//! [`Hmac`] replaces `av_hmac_alloc()` plus `av_hmac_init()`: [`Hmac::new`]
//! takes the type and the key, because Rust has no separate allocation step.
//! Dropping it replaces `av_hmac_free()`, [`Hmac::update`] is
//! `av_hmac_update()` and [`Hmac::finalize`] consumes the context and writes
//! the digest into a slice, as `av_hmac_final()` does.

use crate::error::AVERROR_EINVAL;
use crate::{md5, sha, sha512};

/// `MAX_HASHLEN`: the largest digest here, in bytes.
const MAX_HASHLEN: usize = 64;
/// `MAX_BLOCKLEN`: the largest hash block here, in bytes.
const MAX_BLOCKLEN: usize = 128;

/// `enum AVHMACType`: the hash function used for the HMAC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HmacType {
    /// `AV_HMAC_MD5`.
    Md5,
    /// `AV_HMAC_SHA1`.
    Sha1,
    /// `AV_HMAC_SHA224`.
    Sha224,
    /// `AV_HMAC_SHA256`.
    Sha256,
    /// `AV_HMAC_SHA384`.
    Sha384,
    /// `AV_HMAC_SHA512`.
    Sha512,
}

impl HmacType {
    /// The hash block size in bytes, the original's `blocklen`.
    #[must_use]
    pub const fn block_len(self) -> usize {
        match self {
            Self::Md5 | Self::Sha1 | Self::Sha224 | Self::Sha256 => 64,
            Self::Sha384 | Self::Sha512 => 128,
        }
    }

    /// The digest size in bytes, the original's `hashlen`.
    #[must_use]
    pub const fn hash_len(self) -> usize {
        match self {
            Self::Md5 => 16,
            Self::Sha1 => 20,
            Self::Sha224 => 28,
            Self::Sha256 => 32,
            Self::Sha384 => 48,
            Self::Sha512 => 64,
        }
    }
}

/// The concrete hash context behind an [`Hmac`].
enum Hash {
    Md5(md5::Md5),
    Sha(sha::Sha),
    Sha512(sha512::Sha512),
}

impl Hash {
    fn new(kind: HmacType) -> Self {
        match kind {
            HmacType::Md5 => Self::Md5(md5::Md5::new()),
            HmacType::Sha1 => Self::Sha(sha::Sha::new(160).expect("SHA-1 takes 160 bits")),
            HmacType::Sha224 => Self::Sha(sha::Sha::new(224).expect("SHA-224 takes 224 bits")),
            HmacType::Sha256 => Self::Sha(sha::Sha::new(256).expect("SHA-256 takes 256 bits")),
            HmacType::Sha384 => {
                Self::Sha512(sha512::Sha512::new(384).expect("SHA-384 takes 384 bits"))
            }
            HmacType::Sha512 => {
                Self::Sha512(sha512::Sha512::new(512).expect("SHA-512 takes 512 bits"))
            }
        }
    }

    fn update(&mut self, data: &[u8]) {
        match self {
            Self::Md5(hash) => hash.update(data),
            Self::Sha(hash) => hash.update(data),
            Self::Sha512(hash) => hash.update(data),
        }
    }

    fn finalize(self, hash_len: usize) -> [u8; MAX_HASHLEN] {
        let mut out = [0u8; MAX_HASHLEN];
        match self {
            Self::Md5(hash) => out[..hash_len].copy_from_slice(&hash.finalize()[..hash_len]),
            Self::Sha(hash) => out[..hash_len].copy_from_slice(&hash.finalize()[..hash_len]),
            Self::Sha512(hash) => out[..hash_len].copy_from_slice(&hash.finalize()[..hash_len]),
        }
        out
    }
}

/// Build a full hash block: `value` in every byte, with `key` XORed into the
/// first `keylen` bytes.
fn padded_key(key: &[u8], keylen: usize, value: u8) -> [u8; MAX_BLOCKLEN] {
    let mut block = [value; MAX_BLOCKLEN];
    for (byte, key_byte) in block.iter_mut().zip(key).take(keylen) {
        *byte = key_byte ^ value;
    }
    block
}

/// `AVHMAC`: a keyed-hash context.
pub struct Hmac {
    kind: HmacType,
    key: [u8; MAX_BLOCKLEN],
    keylen: usize,
    hash: Hash,
}

impl Hmac {
    /// `av_hmac_alloc()` and `av_hmac_init()`: make a context for `key`.
    ///
    /// A key longer than the hash block size is hashed first, as the original
    /// does; the result becomes the key.
    #[must_use]
    pub fn new(kind: HmacType, key: &[u8]) -> Self {
        let mut key_block = [0u8; MAX_BLOCKLEN];
        let keylen = if key.len() > kind.block_len() {
            let mut hash = Hash::new(kind);
            hash.update(key);
            let digest = hash.finalize(kind.hash_len());
            key_block[..kind.hash_len()].copy_from_slice(&digest[..kind.hash_len()]);
            kind.hash_len()
        } else {
            key_block[..key.len()].copy_from_slice(key);
            key.len()
        };

        let mut hash = Hash::new(kind);
        hash.update(&padded_key(&key_block, keylen, 0x36)[..kind.block_len()]);

        Self {
            kind,
            key: key_block,
            keylen,
            hash,
        }
    }

    /// `av_hmac_update()`: add bytes to the message.
    pub fn update(&mut self, data: &[u8]) {
        self.hash.update(data);
    }

    /// `av_hmac_final()`: finish the HMAC and write its digest to `out`.
    ///
    /// Consumes the context. Returns the number of bytes written, or
    /// `AVERROR(EINVAL)` when `out` is shorter than the digest. Nothing is
    /// written on error.
    pub fn finalize(self, out: &mut [u8]) -> Result<usize, i32> {
        let hash_len = self.kind.hash_len();
        if out.len() < hash_len {
            return Err(AVERROR_EINVAL);
        }

        let inner = self.hash.finalize(hash_len);
        let mut hash = Hash::new(self.kind);
        hash.update(&padded_key(&self.key, self.keylen, 0x5c)[..self.kind.block_len()]);
        hash.update(&inner[..hash_len]);
        out[..hash_len].copy_from_slice(&hash.finalize(hash_len)[..hash_len]);
        Ok(hash_len)
    }
}

/// `av_hmac_calc()`: hash one buffer with a key.
///
/// Returns the number of bytes written, or `AVERROR(EINVAL)` when `out` is
/// shorter than the digest.
pub fn av_hmac_calc(kind: HmacType, key: &[u8], data: &[u8], out: &mut [u8]) -> Result<usize, i32> {
    let mut hmac = Hmac::new(kind, key);
    hmac.update(data);
    hmac.finalize(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex_decode(text: &str) -> Vec<u8> {
        text.as_bytes()
            .chunks(2)
            .map(|pair| u8::from_str_radix(core::str::from_utf8(pair).unwrap(), 16).unwrap())
            .collect()
    }

    #[test]
    fn rfc_vectors_match() {
        let key16 = [0x0b; 16];
        let key20 = [0x0b; 20];
        let vectors: [(HmacType, &[u8], &str); 6] = [
            (HmacType::Md5, &key16, "9294727a3638bb1c13f48ef8158bfc9d"),
            (
                HmacType::Sha1,
                &key20,
                "b617318655057264e28bc0b6fb378c8ef146be00",
            ),
            (
                HmacType::Sha224,
                &key20,
                "896fb1128abbdf196832107cd49df33f47b4b1169912ba4f53684b22",
            ),
            (
                HmacType::Sha256,
                &key20,
                "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7",
            ),
            (
                HmacType::Sha384,
                &key20,
                "afd03944d84895626b0825f4ab46907f15f9dadbe4101ec682aa034c7cebc59cfaea9ea9076ede7f4af152e8b2fa9cb6",
            ),
            (
                HmacType::Sha512,
                &key20,
                "87aa7cdea5ef619d4ff0b4241a1d6cb02379f4e2ce4ec2787ad0b30545e17cdedaa833b7d6b8a702038b274eaea3f4e4be9d914eeb61f1702e696c203a126854",
            ),
        ];
        for (kind, key, expected) in vectors {
            let mut out = [0u8; MAX_HASHLEN];
            let written = av_hmac_calc(kind, key, b"Hi There", &mut out).unwrap();
            assert_eq!(written, kind.hash_len());
            assert_eq!(&out[..written], hex_decode(expected), "{kind:?}");
        }
    }

    #[test]
    fn long_keys_match() {
        let key = [0xaa; 131];
        let data = b"Test Using Larger Than Block-Size Key - Hash Key First";
        let vectors = [
            (HmacType::Sha1, "90d0dace1c1bdc957339307803160335bde6df2b"),
            (
                HmacType::Sha224,
                "95e9a0db962095adaebe9b2d6f0dbce2d499f112f2d2b7273fa6870e",
            ),
            (
                HmacType::Sha256,
                "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54",
            ),
            (
                HmacType::Sha384,
                "4ece084485813e9088d2c63a041bc5b44f9ef1012a2b588f3cd11f05033ac4c60c2ef6ab4030fe8296248df163f44952",
            ),
            (
                HmacType::Sha512,
                "80b24263c7c1a3ebb71493c1dd7be8b49b46d1f41b4aeec1121b013783f8f3526b56d037e05f2598bd0fd2215d6a1e5295e64f73f63f0aec8b915a985d786598",
            ),
        ];
        for (kind, expected) in vectors {
            let mut out = [0u8; MAX_HASHLEN];
            let written = av_hmac_calc(kind, &key, data, &mut out).unwrap();
            assert_eq!(&out[..written], hex_decode(expected), "{kind:?}");
        }
    }

    #[test]
    fn chunked_updates_match_one_shot() {
        let key: Vec<u8> = (0..130).map(|i| (i * 13 + 7) as u8).collect();
        let data: Vec<u8> = (0..200).map(|i| (i * 37 + 11) as u8).collect();
        for kind in [
            HmacType::Md5,
            HmacType::Sha1,
            HmacType::Sha224,
            HmacType::Sha256,
            HmacType::Sha384,
            HmacType::Sha512,
        ] {
            let mut expected = [0u8; MAX_HASHLEN];
            let len = av_hmac_calc(kind, &key, &data, &mut expected).unwrap();
            for chunk in [1usize, 7, 64] {
                let mut ctx = Hmac::new(kind, &key);
                for piece in data.chunks(chunk) {
                    ctx.update(piece);
                }
                let mut out = [0u8; MAX_HASHLEN];
                let written = ctx.finalize(&mut out).unwrap();
                assert_eq!(written, len);
                assert_eq!(&out[..written], &expected[..len], "{kind:?} chunk {chunk}");
            }
        }
    }

    #[test]
    fn short_output_is_rejected() {
        for kind in [
            HmacType::Md5,
            HmacType::Sha1,
            HmacType::Sha224,
            HmacType::Sha256,
            HmacType::Sha384,
            HmacType::Sha512,
        ] {
            let mut out = [0xaau8; MAX_HASHLEN];
            let err = Hmac::new(kind, b"key")
                .finalize(&mut out[..kind.hash_len() - 1])
                .unwrap_err();
            assert_eq!(err, AVERROR_EINVAL, "{kind:?}");
            assert!(
                out.iter().all(|byte| *byte == 0xaa),
                "{kind:?} wrote to out"
            );
        }
    }
}
