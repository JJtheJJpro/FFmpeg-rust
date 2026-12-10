//! Rust counterpart of FFmpeg's `libavutil`.
//!
//! Each module here corresponds to a file under `libavutil/` in the original
//! tree. The original sources are read-only and remain authoritative; see
//! `RUST.md` at the repository root.
//!
//! Only modules whose behavior has actually been ported are declared here.

pub mod adler32;
pub mod aes;
pub mod aes_ctr;
pub mod audio_fifo;
pub mod avstring;
pub mod avutil;
pub mod base64;
pub mod bprint;
pub mod bswap;
pub mod buffer;
pub mod channel_layout;
pub mod common;
pub mod cpu;
pub mod crc;
pub mod csp;
pub mod des;
pub mod dict;
pub mod display;
pub mod error;
pub mod eval;
pub mod ffmath;
pub mod fifo;
pub mod frame;
pub mod hmac;
pub mod imgutils;
pub mod intfloat;
pub mod intmath;
pub mod intreadwrite;
pub mod lfg;
pub mod lls;
pub mod log;
pub mod lzo;
pub mod mastering_display_metadata;
pub mod mathematics;
pub mod md5;
pub mod mem;
pub mod murmur3;
pub mod opt;
pub mod parseutils;
pub mod pixdesc;
pub mod pixfmt;
pub mod qsort;
pub mod rational;
pub mod rc4;
pub mod samplefmt;
pub mod sha;
pub mod sha512;
pub mod side_data;
pub mod stereo3d;
pub mod time;
pub mod timecode;
pub mod timecode_internal;
pub mod timestamp;
pub mod utils;
pub mod uuid;
pub mod version;
pub mod video_enc_params;

/// CPU detection and the retained x86 assembly bindings, present on x86
/// targets. The assembly itself needs a selection file, which the build
/// script reports as `cfg(ffmpeg_rust_asm)`.
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
pub mod x86;
