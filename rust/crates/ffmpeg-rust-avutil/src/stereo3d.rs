//! Stereoscopic 3D metadata.
//!
//! Rust counterpart of `libavutil/stereo3d.c` and `libavutil/stereo3d.h`.
//!
//! The original files are licensed under the GNU Lesser General Public License;
//! see `libavutil/stereo3d.c` in the original tree for the full notice.
//!
//! The C struct is returned as a pointer from the allocation and side-data
//! helpers. Here it owns its fields; `av_stereo3d_alloc()` and
//! `av_stereo3d_alloc_size()` become [`AVStereo3D::default`] and
//! [`AV_STEREO3D_SIZE`], and the create-side-data function returns the
//! [`FrameSideData`]. The name lookups return `Option` instead of `-1`.

use crate::frame::{self, Frame};
use crate::rational::Rational;
use crate::side_data::{AV_FRAME_DATA_STEREO3D, FrameSideData};

/// `AV_STEREO3D_2D`: video is not stereoscopic.
pub const AV_STEREO3D_2D: i32 = 0;
/// `AV_STEREO3D_SIDEBYSIDE`: views are next to each other.
pub const AV_STEREO3D_SIDEBYSIDE: i32 = 1;
/// `AV_STEREO3D_TOPBOTTOM`: views are on top of each other.
pub const AV_STEREO3D_TOPBOTTOM: i32 = 2;
/// `AV_STEREO3D_FRAMESEQUENCE`: views alternate in time.
pub const AV_STEREO3D_FRAMESEQUENCE: i32 = 3;
/// `AV_STEREO3D_CHECKERBOARD`: views use a checkerboard pattern.
pub const AV_STEREO3D_CHECKERBOARD: i32 = 4;
/// `AV_STEREO3D_SIDEBYSIDE_QUINCUNX`: side-by-side views with quincunx
/// subsampling.
pub const AV_STEREO3D_SIDEBYSIDE_QUINCUNX: i32 = 5;
/// `AV_STEREO3D_LINES`: views are packed per line.
pub const AV_STEREO3D_LINES: i32 = 6;
/// `AV_STEREO3D_COLUMNS`: views are packed per column.
pub const AV_STEREO3D_COLUMNS: i32 = 7;
/// `AV_STEREO3D_UNSPEC`: stereoscopic, but the packing is unknown.
pub const AV_STEREO3D_UNSPEC: i32 = 8;

/// `AV_STEREO3D_VIEW_PACKED`: the frame has two packed views.
pub const AV_STEREO3D_VIEW_PACKED: i32 = 0;
/// `AV_STEREO3D_VIEW_LEFT`: the frame has the left view only.
pub const AV_STEREO3D_VIEW_LEFT: i32 = 1;
/// `AV_STEREO3D_VIEW_RIGHT`: the frame has the right view only.
pub const AV_STEREO3D_VIEW_RIGHT: i32 = 2;
/// `AV_STEREO3D_VIEW_UNSPEC`: the view is unknown.
pub const AV_STEREO3D_VIEW_UNSPEC: i32 = 3;

/// `AV_PRIMARY_EYE_NONE`: neither eye is primary.
pub const AV_PRIMARY_EYE_NONE: i32 = 0;
/// `AV_PRIMARY_EYE_LEFT`: the left eye is primary.
pub const AV_PRIMARY_EYE_LEFT: i32 = 1;
/// `AV_PRIMARY_EYE_RIGHT`: the right eye is primary.
pub const AV_PRIMARY_EYE_RIGHT: i32 = 2;

/// `AV_STEREO3D_FLAG_INVERT`: right or bottom is the left view.
pub const AV_STEREO3D_FLAG_INVERT: i32 = 1 << 0;

/// `AVStereo3D`: how two views are packed into one video surface.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AVStereo3D {
    /// How the views are packed, one of the `AV_STEREO3D_*` type values.
    pub type_: i32,
    /// Additional packing information.
    pub flags: i32,
    /// Which views are packed, one of the `AV_STEREO3D_VIEW_*` values.
    pub view: i32,
    /// The primary eye in 2D rendering, one of the `AV_PRIMARY_EYE_*` values.
    pub primary_eye: i32,
    /// Lens distance in micrometers, zero when unset.
    pub baseline: u32,
    /// Relative shift of the images, zero when unset.
    pub horizontal_disparity_adjustment: Rational,
    /// Horizontal field of view in degrees, zero when unset.
    pub horizontal_field_of_view: Rational,
}

impl Default for AVStereo3D {
    fn default() -> Self {
        let zero = Rational { num: 0, den: 1 };
        Self {
            type_: AV_STEREO3D_2D,
            flags: 0,
            view: AV_STEREO3D_VIEW_PACKED,
            primary_eye: AV_PRIMARY_EYE_NONE,
            baseline: 0,
            horizontal_disparity_adjustment: zero,
            horizontal_field_of_view: zero,
        }
    }
}

impl AVStereo3D {
    /// Serialize the C layout, the bytes `create_side_data()` exposes.
    #[must_use]
    pub fn to_bytes(self) -> [u8; AV_STEREO3D_SIZE] {
        let mut bytes = [0u8; AV_STEREO3D_SIZE];
        bytes[0..4].copy_from_slice(&self.type_.to_ne_bytes());
        bytes[4..8].copy_from_slice(&self.flags.to_ne_bytes());
        bytes[8..12].copy_from_slice(&self.view.to_ne_bytes());
        bytes[12..16].copy_from_slice(&self.primary_eye.to_ne_bytes());
        bytes[16..20].copy_from_slice(&self.baseline.to_ne_bytes());
        bytes[20..24].copy_from_slice(&self.horizontal_disparity_adjustment.num.to_ne_bytes());
        bytes[24..28].copy_from_slice(&self.horizontal_disparity_adjustment.den.to_ne_bytes());
        bytes[28..32].copy_from_slice(&self.horizontal_field_of_view.num.to_ne_bytes());
        bytes[32..36].copy_from_slice(&self.horizontal_field_of_view.den.to_ne_bytes());
        bytes
    }

    /// Read the C layout; `None` when the length does not match.
    #[must_use]
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        if bytes.len() != AV_STEREO3D_SIZE {
            return None;
        }
        let rational = |offset: usize| Rational {
            num: i32::from_ne_bytes(bytes[offset..offset + 4].try_into().unwrap()),
            den: i32::from_ne_bytes(bytes[offset + 4..offset + 8].try_into().unwrap()),
        };
        Some(Self {
            type_: i32::from_ne_bytes(bytes[0..4].try_into().unwrap()),
            flags: i32::from_ne_bytes(bytes[4..8].try_into().unwrap()),
            view: i32::from_ne_bytes(bytes[8..12].try_into().unwrap()),
            primary_eye: i32::from_ne_bytes(bytes[12..16].try_into().unwrap()),
            baseline: u32::from_ne_bytes(bytes[16..20].try_into().unwrap()),
            horizontal_disparity_adjustment: rational(20),
            horizontal_field_of_view: rational(28),
        })
    }
}

/// `sizeof(AVStereo3D)`.
pub const AV_STEREO3D_SIZE: usize = std::mem::size_of::<AVStereo3D>();

const TYPE_NAMES: [&str; 9] = [
    "2D",
    "side by side",
    "top and bottom",
    "frame alternate",
    "checkerboard",
    "side by side (quincunx subsampling)",
    "interleaved lines",
    "interleaved columns",
    "unspecified",
];

const VIEW_NAMES: [&str; 4] = ["packed", "left", "right", "unspecified"];

const EYE_NAMES: [&str; 3] = ["none", "left", "right"];

fn lookup_name(names: &[&'static str], value: u32) -> &'static str {
    names.get(value as usize).copied().unwrap_or("unknown")
}

fn lookup_value(names: &[&str], name: &str) -> Option<i32> {
    names
        .iter()
        .position(|candidate| *candidate == name)
        .map(|index| index as i32)
}

/// `av_stereo3d_type_name()`: the type name, or `"unknown"`.
#[must_use]
pub fn av_stereo3d_type_name(stereo_type: u32) -> &'static str {
    lookup_name(&TYPE_NAMES, stereo_type)
}

/// `av_stereo3d_from_name()`: the type value, or `None` instead of `-1`.
#[must_use]
pub fn av_stereo3d_from_name(name: &str) -> Option<i32> {
    lookup_value(&TYPE_NAMES, name)
}

/// `av_stereo3d_view_name()`: the view name, or `"unknown"`.
#[must_use]
pub fn av_stereo3d_view_name(view: u32) -> &'static str {
    lookup_name(&VIEW_NAMES, view)
}

/// `av_stereo3d_view_from_name()`: the view value, or `None` instead of `-1`.
#[must_use]
pub fn av_stereo3d_view_from_name(name: &str) -> Option<i32> {
    lookup_value(&VIEW_NAMES, name)
}

/// `av_stereo3d_primary_eye_name()`: the eye name, or `"unknown"`.
#[must_use]
pub fn av_stereo3d_primary_eye_name(eye: u32) -> &'static str {
    lookup_name(&EYE_NAMES, eye)
}

/// `av_stereo3d_primary_eye_from_name()`: the eye value, or `None` instead of
/// `-1`.
#[must_use]
pub fn av_stereo3d_primary_eye_from_name(name: &str) -> Option<i32> {
    lookup_value(&EYE_NAMES, name)
}

/// `av_stereo3d_create_side_data()`: attach the default payload to `frame` and
/// return the new side-data entry.
pub fn av_stereo3d_create_side_data(frame: &mut Frame) -> Result<&mut FrameSideData, i32> {
    let side_data = frame::av_frame_new_side_data(frame, AV_FRAME_DATA_STEREO3D, AV_STEREO3D_SIZE)?;
    side_data
        .data_mut()?
        .copy_from_slice(&AVStereo3D::default().to_bytes());
    Ok(side_data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_bytes_round_trip() {
        assert_eq!(AV_STEREO3D_SIZE, 36);
        let stereo = AVStereo3D {
            type_: AV_STEREO3D_SIDEBYSIDE,
            flags: AV_STEREO3D_FLAG_INVERT,
            view: AV_STEREO3D_VIEW_LEFT,
            primary_eye: AV_PRIMARY_EYE_RIGHT,
            baseline: 63_500,
            horizontal_disparity_adjustment: Rational { num: -1, den: 2 },
            horizontal_field_of_view: Rational { num: 90, den: 1 },
        };
        assert_eq!(AVStereo3D::from_bytes(&stereo.to_bytes()), Some(stereo));
        assert_eq!(AVStereo3D::from_bytes(&[0; AV_STEREO3D_SIZE - 1]), None);

        let defaults = AVStereo3D::default();
        assert_eq!(defaults.type_, AV_STEREO3D_2D);
        assert_eq!(defaults.view, AV_STEREO3D_VIEW_PACKED);
        assert_eq!(defaults.primary_eye, AV_PRIMARY_EYE_NONE);
        assert_eq!(
            defaults.horizontal_disparity_adjustment,
            Rational { num: 0, den: 1 }
        );
        assert_eq!(
            defaults.horizontal_field_of_view,
            Rational { num: 0, den: 1 }
        );
    }

    #[test]
    fn names_round_trip_and_unknowns_are_reported() {
        for (value, name) in TYPE_NAMES.iter().enumerate() {
            assert_eq!(av_stereo3d_type_name(value as u32), *name);
            assert_eq!(av_stereo3d_from_name(name), Some(value as i32));
        }
        assert_eq!(av_stereo3d_type_name(9), "unknown");
        assert_eq!(av_stereo3d_from_name("no such type"), None);

        for (value, name) in VIEW_NAMES.iter().enumerate() {
            assert_eq!(av_stereo3d_view_name(value as u32), *name);
            assert_eq!(av_stereo3d_view_from_name(name), Some(value as i32));
        }
        assert_eq!(av_stereo3d_view_name(4), "unknown");
        assert_eq!(av_stereo3d_view_from_name("no such view"), None);

        for (value, name) in EYE_NAMES.iter().enumerate() {
            assert_eq!(av_stereo3d_primary_eye_name(value as u32), *name);
            assert_eq!(av_stereo3d_primary_eye_from_name(name), Some(value as i32));
        }
        assert_eq!(av_stereo3d_primary_eye_name(3), "unknown");
        assert_eq!(av_stereo3d_primary_eye_from_name("no such eye"), None);
    }
}
