//! libavutil version numbers and build diagnostics.
//!
//! Rust counterpart of `libavutil/version.h` and `libavutil/version.c`.
//!
//! The original files are licensed under the GNU Lesser General Public
//! License; see `libavutil/version.c` in the original tree for the full
//! notice.
//!
//! The version values match the C tree this port follows. `av_version_info()`,
//! `avutil_configuration()` and `avutil_license()` describe the build: this
//! module returns the Rust crate's values, so they differ from the compiled C
//! build by design.

/// `LIBAVUTIL_VERSION_MAJOR`.
pub const LIBAVUTIL_VERSION_MAJOR: u32 = 61;
/// `LIBAVUTIL_VERSION_MINOR`.
pub const LIBAVUTIL_VERSION_MINOR: u32 = 21;
/// `LIBAVUTIL_VERSION_MICRO`.
pub const LIBAVUTIL_VERSION_MICRO: u32 = 102;

/// `AV_VERSION_INT()`: pack the three version components.
#[must_use]
pub const fn av_version_int(a: u32, b: u32, c: u32) -> u32 {
    (a << 16) | (b << 8) | c
}

/// `AV_VERSION_MAJOR()`: extract the major component.
#[must_use]
pub const fn av_version_major(version: u32) -> u32 {
    version >> 16
}

/// `AV_VERSION_MINOR()`: extract the minor component.
#[must_use]
pub const fn av_version_minor(version: u32) -> u32 {
    (version & 0x00FF00) >> 8
}

/// `AV_VERSION_MICRO()`: extract the micro component.
#[must_use]
pub const fn av_version_micro(version: u32) -> u32 {
    version & 0xFF
}

/// `LIBAVUTIL_VERSION_INT`.
pub const LIBAVUTIL_VERSION_INT: u32 = av_version_int(
    LIBAVUTIL_VERSION_MAJOR,
    LIBAVUTIL_VERSION_MINOR,
    LIBAVUTIL_VERSION_MICRO,
);
/// `LIBAVUTIL_BUILD`.
pub const LIBAVUTIL_BUILD: u32 = LIBAVUTIL_VERSION_INT;
/// `LIBAVUTIL_VERSION` as text.
pub const LIBAVUTIL_VERSION: &str = "61.21.102";
/// `LIBAVUTIL_IDENT`.
pub const LIBAVUTIL_IDENT: &str = "Lavu61.21.102";

// The original checks the same invariants with static asserts.
const _: () = assert!(crate::samplefmt::AV_SAMPLE_FMT_S64P == 11);
const _: () = assert!(crate::avutil::AVMEDIA_TYPE_ATTACHMENT == 4);
const _: () = assert!(crate::avutil::AV_PICTURE_TYPE_BI == 7);
const _: () = assert!(LIBAVUTIL_VERSION_MICRO >= 100);

/// `avutil_version()`: the `LIBAVUTIL_VERSION_INT` value.
#[must_use]
pub fn avutil_version() -> u32 {
    LIBAVUTIL_VERSION_INT
}

/// `av_version_info()`: this Rust crate's version text.
#[must_use]
pub fn av_version_info() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// `avutil_configuration()`: the Rust build has no configure flags.
#[must_use]
pub fn avutil_configuration() -> &'static str {
    ""
}

/// `avutil_license()`: the libavutil license text.
#[must_use]
pub fn avutil_license() -> &'static str {
    "libavutil license: LGPL version 2.1 or later"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_numbers_match_the_header() {
        assert_eq!(
            av_version_int(
                LIBAVUTIL_VERSION_MAJOR,
                LIBAVUTIL_VERSION_MINOR,
                LIBAVUTIL_VERSION_MICRO
            ),
            LIBAVUTIL_VERSION_INT
        );
        assert_eq!(av_version_major(LIBAVUTIL_VERSION_INT), 61);
        assert_eq!(av_version_minor(LIBAVUTIL_VERSION_INT), 21);
        assert_eq!(av_version_micro(LIBAVUTIL_VERSION_INT), 102);
        assert_eq!(avutil_version(), LIBAVUTIL_VERSION_INT);
        assert!(!av_version_info().is_empty());
        assert!(avutil_license().starts_with("libavutil license: "));
        assert_eq!(avutil_configuration(), "");
    }
}
