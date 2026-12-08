//! Frame side-data arrays.
//!
//! Rust counterpart of `libavutil/side_data.c` and `libavutil/side_data.h`.
//!
//! The original stores `AVFrameSideData` pointers in a caller-owned array with
//! a separate count. Here the array is a `Vec<FrameSideData>`; every entry owns
//! a [`BufferRef`] and a byte range inside it, so the data pointer and its
//! buffer cannot get out of sync. The C functions that take `***sd` and
//! `*nb_sd` therefore take the `Vec` directly.

use crate::buffer::{BufferRef, av_buffer_alloc, av_buffer_ref};
use crate::dict::AVDictionary;
use crate::error::{AVERROR_EEXIST, AVERROR_EINVAL, AVERROR_ENOMEM};

// `AVFrameSideDataType` from `libavutil/frame.h`, in declaration order.
/// `AV_FRAME_DATA_PANSCAN`.
pub const AV_FRAME_DATA_PANSCAN: i32 = 0;
/// `AV_FRAME_DATA_A53_CC`.
pub const AV_FRAME_DATA_A53_CC: i32 = 1;
/// `AV_FRAME_DATA_STEREO3D`.
pub const AV_FRAME_DATA_STEREO3D: i32 = 2;
/// `AV_FRAME_DATA_MATRIXENCODING`.
pub const AV_FRAME_DATA_MATRIXENCODING: i32 = 3;
/// `AV_FRAME_DATA_DOWNMIX_INFO`.
pub const AV_FRAME_DATA_DOWNMIX_INFO: i32 = 4;
/// `AV_FRAME_DATA_REPLAYGAIN`.
pub const AV_FRAME_DATA_REPLAYGAIN: i32 = 5;
/// `AV_FRAME_DATA_DISPLAYMATRIX`.
pub const AV_FRAME_DATA_DISPLAYMATRIX: i32 = 6;
/// `AV_FRAME_DATA_AFD`.
pub const AV_FRAME_DATA_AFD: i32 = 7;
/// `AV_FRAME_DATA_MOTION_VECTORS`.
pub const AV_FRAME_DATA_MOTION_VECTORS: i32 = 8;
/// `AV_FRAME_DATA_SKIP_SAMPLES`.
pub const AV_FRAME_DATA_SKIP_SAMPLES: i32 = 9;
/// `AV_FRAME_DATA_AUDIO_SERVICE_TYPE`.
pub const AV_FRAME_DATA_AUDIO_SERVICE_TYPE: i32 = 10;
/// `AV_FRAME_DATA_MASTERING_DISPLAY_METADATA`.
pub const AV_FRAME_DATA_MASTERING_DISPLAY_METADATA: i32 = 11;
/// `AV_FRAME_DATA_GOP_TIMECODE`.
pub const AV_FRAME_DATA_GOP_TIMECODE: i32 = 12;
/// `AV_FRAME_DATA_SPHERICAL`.
pub const AV_FRAME_DATA_SPHERICAL: i32 = 13;
/// `AV_FRAME_DATA_CONTENT_LIGHT_LEVEL`.
pub const AV_FRAME_DATA_CONTENT_LIGHT_LEVEL: i32 = 14;
/// `AV_FRAME_DATA_ICC_PROFILE`.
pub const AV_FRAME_DATA_ICC_PROFILE: i32 = 15;
/// `AV_FRAME_DATA_S12M_TIMECODE`.
pub const AV_FRAME_DATA_S12M_TIMECODE: i32 = 16;
/// `AV_FRAME_DATA_DYNAMIC_HDR_PLUS`.
pub const AV_FRAME_DATA_DYNAMIC_HDR_PLUS: i32 = 17;
/// `AV_FRAME_DATA_REGIONS_OF_INTEREST`.
pub const AV_FRAME_DATA_REGIONS_OF_INTEREST: i32 = 18;
/// `AV_FRAME_DATA_VIDEO_ENC_PARAMS`.
pub const AV_FRAME_DATA_VIDEO_ENC_PARAMS: i32 = 19;
/// `AV_FRAME_DATA_SEI_UNREGISTERED`.
pub const AV_FRAME_DATA_SEI_UNREGISTERED: i32 = 20;
/// `AV_FRAME_DATA_FILM_GRAIN_PARAMS`.
pub const AV_FRAME_DATA_FILM_GRAIN_PARAMS: i32 = 21;
/// `AV_FRAME_DATA_DETECTION_BBOXES`.
pub const AV_FRAME_DATA_DETECTION_BBOXES: i32 = 22;
/// `AV_FRAME_DATA_DOVI_RPU_BUFFER`.
pub const AV_FRAME_DATA_DOVI_RPU_BUFFER: i32 = 23;
/// `AV_FRAME_DATA_DOVI_METADATA`.
pub const AV_FRAME_DATA_DOVI_METADATA: i32 = 24;
/// `AV_FRAME_DATA_DYNAMIC_HDR_VIVID`.
pub const AV_FRAME_DATA_DYNAMIC_HDR_VIVID: i32 = 25;
/// `AV_FRAME_DATA_AMBIENT_VIEWING_ENVIRONMENT`.
pub const AV_FRAME_DATA_AMBIENT_VIEWING_ENVIRONMENT: i32 = 26;
/// `AV_FRAME_DATA_VIDEO_HINT`.
pub const AV_FRAME_DATA_VIDEO_HINT: i32 = 27;
/// `AV_FRAME_DATA_LCEVC`.
pub const AV_FRAME_DATA_LCEVC: i32 = 28;
/// `AV_FRAME_DATA_VIEW_ID`.
pub const AV_FRAME_DATA_VIEW_ID: i32 = 29;
/// `AV_FRAME_DATA_3D_REFERENCE_DISPLAYS`.
pub const AV_FRAME_DATA_3D_REFERENCE_DISPLAYS: i32 = 30;
/// `AV_FRAME_DATA_EXIF`.
pub const AV_FRAME_DATA_EXIF: i32 = 31;
/// `AV_FRAME_DATA_DYNAMIC_HDR_SMPTE_2094_APP5`.
pub const AV_FRAME_DATA_DYNAMIC_HDR_SMPTE_2094_APP5: i32 = 32;
/// `AV_FRAME_DATA_IAMF_MIX_GAIN_PARAM`.
pub const AV_FRAME_DATA_IAMF_MIX_GAIN_PARAM: i32 = 33;
/// `AV_FRAME_DATA_IAMF_DEMIXING_INFO_PARAM`.
pub const AV_FRAME_DATA_IAMF_DEMIXING_INFO_PARAM: i32 = 34;
/// `AV_FRAME_DATA_IAMF_RECON_GAIN_INFO_PARAM`.
pub const AV_FRAME_DATA_IAMF_RECON_GAIN_INFO_PARAM: i32 = 35;
/// `AV_FRAME_DATA_RAW_COLOR_PARAMS`.
pub const AV_FRAME_DATA_RAW_COLOR_PARAMS: i32 = 36;
/// `AV_FRAME_DATA_DOWNMIX_MATRIX`.
pub const AV_FRAME_DATA_DOWNMIX_MATRIX: i32 = 37;
/// `AV_FRAME_DATA_GAIN_MAP_PARAMS`.
pub const AV_FRAME_DATA_GAIN_MAP_PARAMS: i32 = 38;

/// `AV_SIDE_DATA_PROP_GLOBAL`.
pub const AV_SIDE_DATA_PROP_GLOBAL: u32 = 1 << 0;
/// `AV_SIDE_DATA_PROP_MULTI`.
pub const AV_SIDE_DATA_PROP_MULTI: u32 = 1 << 1;
/// `AV_SIDE_DATA_PROP_SIZE_DEPENDENT`.
pub const AV_SIDE_DATA_PROP_SIZE_DEPENDENT: u32 = 1 << 2;
/// `AV_SIDE_DATA_PROP_COLOR_DEPENDENT`.
pub const AV_SIDE_DATA_PROP_COLOR_DEPENDENT: u32 = 1 << 3;
/// `AV_SIDE_DATA_PROP_CHANNEL_DEPENDENT`.
pub const AV_SIDE_DATA_PROP_CHANNEL_DEPENDENT: u32 = 1 << 4;

/// `AV_FRAME_SIDE_DATA_FLAG_UNIQUE`.
pub const AV_FRAME_SIDE_DATA_FLAG_UNIQUE: i32 = 1 << 0;
/// `AV_FRAME_SIDE_DATA_FLAG_REPLACE`.
pub const AV_FRAME_SIDE_DATA_FLAG_REPLACE: i32 = 1 << 1;
/// `AV_FRAME_SIDE_DATA_FLAG_NEW_REF`.
pub const AV_FRAME_SIDE_DATA_FLAG_NEW_REF: i32 = 1 << 2;

/// `AVSideDataDescriptor`: the name and properties of one side-data type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AVSideDataDescriptor {
    /// Human-readable name.
    pub name: &'static str,
    /// `AV_SIDE_DATA_PROP_*` properties.
    pub props: u32,
}

/// `sd_props[]` from `libavutil/side_data.c`, indexed by side-data type.
///
/// Entries the original leaves unnamed have an empty name.
static SIDE_DATA_DESCRIPTORS: [AVSideDataDescriptor; 39] = [
    AVSideDataDescriptor {
        name: "AVPanScan",
        props: AV_SIDE_DATA_PROP_SIZE_DEPENDENT,
    },
    AVSideDataDescriptor {
        name: "ATSC A53 Part 4 Closed Captions",
        props: 0,
    },
    AVSideDataDescriptor {
        name: "Stereo 3D",
        props: AV_SIDE_DATA_PROP_GLOBAL,
    },
    AVSideDataDescriptor {
        name: "AVMatrixEncoding",
        props: AV_SIDE_DATA_PROP_CHANNEL_DEPENDENT,
    },
    AVSideDataDescriptor {
        name: "Metadata relevant to a downmix procedure",
        props: AV_SIDE_DATA_PROP_CHANNEL_DEPENDENT,
    },
    AVSideDataDescriptor {
        name: "AVReplayGain",
        props: AV_SIDE_DATA_PROP_GLOBAL,
    },
    AVSideDataDescriptor {
        name: "3x3 displaymatrix",
        props: AV_SIDE_DATA_PROP_GLOBAL,
    },
    AVSideDataDescriptor {
        name: "Active format description",
        props: 0,
    },
    AVSideDataDescriptor {
        name: "Motion vectors",
        props: AV_SIDE_DATA_PROP_SIZE_DEPENDENT,
    },
    AVSideDataDescriptor {
        name: "Skip samples",
        props: 0,
    },
    AVSideDataDescriptor {
        name: "Audio service type",
        props: AV_SIDE_DATA_PROP_GLOBAL,
    },
    AVSideDataDescriptor {
        name: "Mastering display metadata",
        props: AV_SIDE_DATA_PROP_GLOBAL | AV_SIDE_DATA_PROP_COLOR_DEPENDENT,
    },
    AVSideDataDescriptor {
        name: "GOP timecode",
        props: 0,
    },
    AVSideDataDescriptor {
        name: "Spherical Mapping",
        props: AV_SIDE_DATA_PROP_GLOBAL | AV_SIDE_DATA_PROP_SIZE_DEPENDENT,
    },
    AVSideDataDescriptor {
        name: "Content light level metadata",
        props: AV_SIDE_DATA_PROP_GLOBAL | AV_SIDE_DATA_PROP_COLOR_DEPENDENT,
    },
    AVSideDataDescriptor {
        name: "ICC profile",
        props: AV_SIDE_DATA_PROP_GLOBAL | AV_SIDE_DATA_PROP_COLOR_DEPENDENT,
    },
    AVSideDataDescriptor {
        name: "SMPTE 12-1 timecode",
        props: 0,
    },
    AVSideDataDescriptor {
        name: "HDR Dynamic Metadata SMPTE2094-40 (HDR10+)",
        props: AV_SIDE_DATA_PROP_COLOR_DEPENDENT,
    },
    AVSideDataDescriptor {
        name: "Regions Of Interest",
        props: AV_SIDE_DATA_PROP_SIZE_DEPENDENT,
    },
    AVSideDataDescriptor {
        name: "Video encoding parameters",
        props: 0,
    },
    AVSideDataDescriptor {
        name: "H.26[45] User Data Unregistered SEI message",
        props: AV_SIDE_DATA_PROP_MULTI,
    },
    AVSideDataDescriptor {
        name: "Film grain parameters",
        props: 0,
    },
    AVSideDataDescriptor {
        name: "Bounding boxes for object detection and classification",
        props: AV_SIDE_DATA_PROP_SIZE_DEPENDENT,
    },
    AVSideDataDescriptor {
        name: "Dolby Vision RPU Data",
        props: AV_SIDE_DATA_PROP_COLOR_DEPENDENT,
    },
    AVSideDataDescriptor {
        name: "Dolby Vision Metadata",
        props: AV_SIDE_DATA_PROP_COLOR_DEPENDENT,
    },
    AVSideDataDescriptor {
        name: "HDR Dynamic Metadata CUVA 005.1 2021 (Vivid)",
        props: AV_SIDE_DATA_PROP_COLOR_DEPENDENT,
    },
    AVSideDataDescriptor {
        name: "Ambient viewing environment",
        props: AV_SIDE_DATA_PROP_GLOBAL,
    },
    AVSideDataDescriptor {
        name: "Encoding video hint",
        props: AV_SIDE_DATA_PROP_SIZE_DEPENDENT,
    },
    AVSideDataDescriptor {
        name: "LCEVC NAL data",
        props: AV_SIDE_DATA_PROP_SIZE_DEPENDENT,
    },
    AVSideDataDescriptor {
        name: "View ID",
        props: 0,
    },
    AVSideDataDescriptor {
        name: "3D Reference Displays Information",
        props: AV_SIDE_DATA_PROP_GLOBAL,
    },
    AVSideDataDescriptor {
        name: "EXIF metadata",
        props: AV_SIDE_DATA_PROP_GLOBAL,
    },
    AVSideDataDescriptor {
        name: "HDR Dynamic Metadata SMPTE2094-50",
        props: AV_SIDE_DATA_PROP_COLOR_DEPENDENT,
    },
    AVSideDataDescriptor {
        name: "IAMF Mix Gain Parameter Data",
        props: 0,
    },
    AVSideDataDescriptor {
        name: "IAMF Demixing Info Parameter Data",
        props: AV_SIDE_DATA_PROP_CHANNEL_DEPENDENT,
    },
    AVSideDataDescriptor {
        name: "IAMF Recon Gain Info Parameter Data",
        props: 0,
    },
    AVSideDataDescriptor {
        name: "RAW camera color parameters",
        props: AV_SIDE_DATA_PROP_GLOBAL | AV_SIDE_DATA_PROP_COLOR_DEPENDENT,
    },
    AVSideDataDescriptor {
        name: "Downmix Matrix",
        props: AV_SIDE_DATA_PROP_CHANNEL_DEPENDENT,
    },
    AVSideDataDescriptor {
        name: "Gain map parameters",
        props: AV_SIDE_DATA_PROP_GLOBAL | AV_SIDE_DATA_PROP_COLOR_DEPENDENT,
    },
];

/// `av_frame_side_data_desc()`: the descriptor for `type`, if the original has
/// one.
#[must_use]
pub fn av_frame_side_data_desc(type_: i32) -> Option<&'static AVSideDataDescriptor> {
    let index = usize::try_from(type_).ok()?;
    let descriptor = SIDE_DATA_DESCRIPTORS.get(index)?;
    (!descriptor.name.is_empty()).then_some(descriptor)
}

/// `av_frame_side_data_name()`: the human-readable name for `type`.
#[must_use]
pub fn av_frame_side_data_name(type_: i32) -> Option<&'static str> {
    av_frame_side_data_desc(type_).map(|descriptor| descriptor.name)
}

/// One `AVFrameSideData` entry.
///
/// The bytes are a range in `buf`; [`Self::offset`] is kept so a cloned entry
/// can point at a sub-range of the original buffer, as the C data pointer can.
#[derive(Clone)]
pub struct FrameSideData {
    /// `AVFrameSideData.type`.
    pub type_: i32,
    /// `AVFrameSideData.metadata`.
    pub metadata: AVDictionary,
    buf: BufferRef,
    offset: usize,
    size: usize,
}

impl FrameSideData {
    pub(crate) fn new(type_: i32, buf: BufferRef, offset: usize, size: usize) -> Self {
        Self {
            type_,
            metadata: AVDictionary::default(),
            buf,
            offset,
            size,
        }
    }

    /// The side-data bytes, the original's `data`/`size` pair.
    #[must_use]
    pub fn data(&self) -> &[u8] {
        &self.buf.data()[self.offset..self.offset + self.size]
    }

    /// The side-data bytes mutably.
    pub fn data_mut(&mut self) -> Result<&mut [u8], i32> {
        let data = self.buf.data_mut()?;
        data.get_mut(self.offset..self.offset + self.size)
            .ok_or(AVERROR_EINVAL)
    }

    /// The buffer that owns the bytes.
    #[must_use]
    pub fn buffer(&self) -> &BufferRef {
        &self.buf
    }

    /// The byte size, the original's `size`.
    #[must_use]
    pub fn size(&self) -> usize {
        self.size
    }
}

fn find_index(sd: &[FrameSideData], type_: i32) -> Option<usize> {
    sd.iter().position(|entry| entry.type_ == type_)
}

/// `av_frame_side_data_get()`: the first entry with `type`.
#[must_use]
pub fn av_frame_side_data_get(sd: &[FrameSideData], type_: i32) -> Option<&FrameSideData> {
    sd.get(find_index(sd, type_)?)
}

/// The mutable form of [`av_frame_side_data_get()`].
#[must_use]
pub fn av_frame_side_data_get_mut(
    sd: &mut [FrameSideData],
    type_: i32,
) -> Option<&mut FrameSideData> {
    let index = find_index(sd, type_)?;
    sd.get_mut(index)
}

/// `av_frame_side_data_get_c()`: the const form of the lookup.
#[must_use]
pub fn av_frame_side_data_get_c(sd: &[FrameSideData], type_: i32) -> Option<&FrameSideData> {
    av_frame_side_data_get(sd, type_)
}

/// `av_frame_side_data_free()`: free all entries and empty the array.
pub fn av_frame_side_data_free(sd: &mut Vec<FrameSideData>) {
    sd.clear();
}

fn remove_entry(sd: &mut Vec<FrameSideData>, index: usize) {
    sd.swap_remove(index);
}

/// `av_frame_side_data_remove()`: remove every entry with `type`.
pub fn av_frame_side_data_remove(sd: &mut Vec<FrameSideData>, type_: i32) {
    let mut index = sd.len();
    while index > 0 {
        index -= 1;
        if sd[index].type_ == type_ {
            remove_entry(sd, index);
        }
    }
}

/// `av_frame_side_data_remove_by_props()`: remove entries whose descriptor
/// matches any of `props`.
pub fn av_frame_side_data_remove_by_props(sd: &mut Vec<FrameSideData>, props: i32) {
    let props = props as u32;
    let mut index = sd.len();
    while index > 0 {
        index -= 1;
        let remove = av_frame_side_data_desc(sd[index].type_)
            .is_some_and(|descriptor| descriptor.props & props != 0);
        if remove {
            remove_entry(sd, index);
        }
    }
}

fn append(sd: &mut Vec<FrameSideData>, entry: FrameSideData) -> Result<&mut FrameSideData, i32> {
    sd.try_reserve(1).map_err(|_| AVERROR_ENOMEM)?;
    sd.push(entry);
    Ok(sd.last_mut().expect("the entry was just pushed"))
}

fn add_entry(
    sd: &mut Vec<FrameSideData>,
    type_: i32,
    buf: BufferRef,
    offset: usize,
    size: usize,
    flags: i32,
) -> Result<&mut FrameSideData, i32> {
    if flags & AV_FRAME_SIDE_DATA_FLAG_UNIQUE != 0 {
        av_frame_side_data_remove(sd, type_);
    }
    let multi = av_frame_side_data_desc(type_)
        .is_some_and(|descriptor| descriptor.props & AV_SIDE_DATA_PROP_MULTI != 0);
    if !multi && let Some(index) = find_index(sd, type_) {
        if flags & AV_FRAME_SIDE_DATA_FLAG_REPLACE == 0 {
            return Err(AVERROR_EINVAL);
        }
        sd[index].buf = buf;
        sd[index].offset = offset;
        sd[index].size = size;
        sd[index].metadata = AVDictionary::default();
        return Ok(&mut sd[index]);
    }
    append(sd, FrameSideData::new(type_, buf, offset, size))
}

/// `ff_frame_side_data_add_from_buf()`: add `buf` as side data of `type`.
pub fn ff_frame_side_data_add_from_buf(
    sd: &mut Vec<FrameSideData>,
    type_: i32,
    buf: BufferRef,
) -> Result<&mut FrameSideData, i32> {
    let size = buf.size();
    append(sd, FrameSideData::new(type_, buf, 0, size))
}

/// `av_frame_side_data_new()`: allocate `size` bytes and add them as side data.
pub fn av_frame_side_data_new(
    sd: &mut Vec<FrameSideData>,
    type_: i32,
    size: usize,
    flags: i32,
) -> Result<&mut FrameSideData, i32> {
    let buf = av_buffer_alloc(size)?;
    add_entry(sd, type_, buf, 0, size, flags)
}

/// `av_frame_side_data_add()`: add an existing buffer as side data.
///
/// Without [`AV_FRAME_SIDE_DATA_FLAG_NEW_REF`], success moves the buffer out of
/// `pbuf`; on failure `pbuf` is unchanged.
pub fn av_frame_side_data_add<'a>(
    sd: &'a mut Vec<FrameSideData>,
    type_: i32,
    pbuf: &mut Option<BufferRef>,
    flags: i32,
) -> Result<&'a mut FrameSideData, i32> {
    let source = pbuf.as_ref().ok_or(AVERROR_EINVAL)?;
    let buf = av_buffer_ref(source);
    let size = buf.size();
    let entry = add_entry(sd, type_, buf, 0, size, flags)?;
    if flags & AV_FRAME_SIDE_DATA_FLAG_NEW_REF == 0 {
        *pbuf = None;
    }
    Ok(entry)
}

/// `av_frame_side_data_clone()`: copy `src` into the array.
pub fn av_frame_side_data_clone(
    sd: &mut Vec<FrameSideData>,
    src: &FrameSideData,
    flags: i32,
) -> Result<(), i32> {
    if flags & AV_FRAME_SIDE_DATA_FLAG_UNIQUE != 0 {
        av_frame_side_data_remove(sd, src.type_);
    }
    let multi = av_frame_side_data_desc(src.type_)
        .is_some_and(|descriptor| descriptor.props & AV_SIDE_DATA_PROP_MULTI != 0);
    let buf = av_buffer_ref(&src.buf);
    if !multi && let Some(index) = find_index(sd, src.type_) {
        if flags & AV_FRAME_SIDE_DATA_FLAG_REPLACE == 0 {
            return Err(AVERROR_EEXIST);
        }
        sd[index].buf = buf;
        sd[index].offset = src.offset;
        sd[index].size = src.size;
        sd[index].metadata = src.metadata.clone();
        return Ok(());
    }
    let mut entry = FrameSideData::new(src.type_, buf, src.offset, src.size);
    entry.metadata = src.metadata.clone();
    append(sd, entry)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::buffer::av_buffer_create;

    fn entry(type_: i32, byte: u8) -> FrameSideData {
        FrameSideData::new(type_, av_buffer_create(vec![byte; 4], 0, None, None), 0, 4)
    }

    #[test]
    fn descriptors_have_the_recorded_names_and_props() {
        assert_eq!(
            av_frame_side_data_name(AV_FRAME_DATA_PANSCAN),
            Some("AVPanScan")
        );
        assert_eq!(
            av_frame_side_data_desc(AV_FRAME_DATA_PANSCAN)
                .unwrap()
                .props,
            AV_SIDE_DATA_PROP_SIZE_DEPENDENT
        );
        assert_eq!(
            av_frame_side_data_desc(AV_FRAME_DATA_SEI_UNREGISTERED)
                .unwrap()
                .props,
            AV_SIDE_DATA_PROP_MULTI
        );
        assert_eq!(
            av_frame_side_data_desc(AV_FRAME_DATA_MASTERING_DISPLAY_METADATA)
                .unwrap()
                .props,
            AV_SIDE_DATA_PROP_GLOBAL | AV_SIDE_DATA_PROP_COLOR_DEPENDENT
        );
        assert!(av_frame_side_data_desc(-1).is_none());
        assert!(av_frame_side_data_desc(39).is_none());
    }

    #[test]
    fn add_get_and_remove_follow_the_original_rules() {
        let mut sd = Vec::new();
        let mut buffer = Some(entry(AV_FRAME_DATA_A53_CC, 1).buf);
        av_frame_side_data_add(&mut sd, AV_FRAME_DATA_A53_CC, &mut buffer, 0).unwrap();
        assert!(buffer.is_none());
        assert_eq!(sd.len(), 1);
        assert_eq!(
            av_frame_side_data_get(&sd, AV_FRAME_DATA_A53_CC)
                .unwrap()
                .data(),
            &[1; 4]
        );

        let mut second = Some(entry(AV_FRAME_DATA_A53_CC, 2).buf);
        assert_eq!(
            av_frame_side_data_add(&mut sd, AV_FRAME_DATA_A53_CC, &mut second, 0).err(),
            Some(AVERROR_EINVAL)
        );
        assert!(second.is_some());
        assert_eq!(sd.len(), 1);

        av_frame_side_data_clone(
            &mut sd,
            &entry(AV_FRAME_DATA_A53_CC, 3),
            AV_FRAME_SIDE_DATA_FLAG_REPLACE,
        )
        .unwrap();
        assert_eq!(
            av_frame_side_data_get(&sd, AV_FRAME_DATA_A53_CC)
                .unwrap()
                .data(),
            &[3; 4]
        );
        assert_eq!(
            av_frame_side_data_clone(&mut sd, &entry(AV_FRAME_DATA_A53_CC, 4), 0).unwrap_err(),
            AVERROR_EEXIST
        );
        av_frame_side_data_remove(&mut sd, AV_FRAME_DATA_A53_CC);
        assert!(sd.is_empty());
    }

    #[test]
    fn multi_types_keep_instances_and_props_remove_each_one() {
        let mut sd = Vec::new();
        for byte in 0..3 {
            sd.push(entry(AV_FRAME_DATA_SEI_UNREGISTERED, byte));
        }
        sd.push(entry(AV_FRAME_DATA_PANSCAN, 9));
        av_frame_side_data_remove_by_props(&mut sd, AV_SIDE_DATA_PROP_MULTI as i32);
        assert_eq!(sd.len(), 1);
        assert_eq!(sd[0].type_, AV_FRAME_DATA_PANSCAN);
    }
}
