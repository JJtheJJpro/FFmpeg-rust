//! Colorspace constants and transfer functions.
//!
//! Rust counterpart of `libavutil/csp.c` and `libavutil/csp.h`.
//!
//! The original files are licensed under the GNU Lesser General Public License;
//! see `libavutil/csp.c` in the original tree for the full notice.
//!
//! The C API returns pointers to static tables and function pointers. The Rust
//! API returns copies of the table entries and `Option<fn>` values, so callers
//! cannot keep mutable aliases or call a missing function.
//!
//! The extended range checks in the original use casts to `unsigned`; invalid
//! small values therefore fall through to the null result. The Rust code
//! rejects every out-of-range value, including negative ones.

use crate::pixfmt::{
    AVCOL_PRI_EXT_BASE, AVCOL_PRI_EXT_NB, AVCOL_PRI_NB, AVCOL_PRI_UNSPECIFIED, AVCOL_PRI_V_GAMUT,
    AVCOL_SPC_NB, AVCOL_TRC_ARIB_STD_B67, AVCOL_TRC_BT709, AVCOL_TRC_BT1361_ECG,
    AVCOL_TRC_BT2020_10, AVCOL_TRC_BT2020_12, AVCOL_TRC_GAMMA22, AVCOL_TRC_GAMMA28,
    AVCOL_TRC_IEC61966_2_1, AVCOL_TRC_IEC61966_2_4, AVCOL_TRC_LINEAR, AVCOL_TRC_LOG,
    AVCOL_TRC_LOG_SQRT, AVCOL_TRC_NB, AVCOL_TRC_SMPTE170M, AVCOL_TRC_SMPTE240M, AVCOL_TRC_SMPTE428,
    AVCOL_TRC_SMPTE2084, AVCOL_TRC_V_LOG,
};
use crate::rational::{Rational, add_q, cmp_q, make_q, sub_q};

/// Luma coefficients used for RGB to YUV or YCoCg conversion.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LumaCoefficients {
    pub cr: Rational,
    pub cg: Rational,
    pub cb: Rational,
}

/// CIE 1931 chromaticity coordinates.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CieXy {
    pub x: Rational,
    pub y: Rational,
}

/// Red, green and blue primary locations.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PrimaryCoefficients {
    pub r: CieXy,
    pub g: CieXy,
    pub b: CieXy,
}

/// White point location.
pub type WhitepointCoefficients = CieXy;

/// Complete color gamut description.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColorPrimariesDesc {
    pub wp: WhitepointCoefficients,
    pub prim: PrimaryCoefficients,
}

/// A double-to-double transfer function.
pub type TrcFunction = fn(f64) -> f64;

/// A display EOTF function.
///
/// The C function writes into its three-element array. The Rust form takes and
/// returns the array by value.
pub type EotfFunction = fn(f64, f64, [f64; 3]) -> [f64; 3];

const fn xy(x: i32, y: i32) -> CieXy {
    CieXy {
        x: make_q(x, 100000),
        y: make_q(y, 100000),
    }
}

const fn desc(wp: (i32, i32), r: (i32, i32), g: (i32, i32), b: (i32, i32)) -> ColorPrimariesDesc {
    ColorPrimariesDesc {
        wp: xy(wp.0, wp.1),
        prim: PrimaryCoefficients {
            r: xy(r.0, r.1),
            g: xy(g.0, g.1),
            b: xy(b.0, b.1),
        },
    }
}

const fn luma(cr: i32, cg: i32, cb: i32) -> LumaCoefficients {
    LumaCoefficients {
        cr: make_q(cr, 100000),
        cg: make_q(cg, 100000),
        cb: make_q(cb, 100000),
    }
}

const BT709: ColorPrimariesDesc = desc(
    (31270, 32900),
    (64000, 33000),
    (30000, 60000),
    (15000, 6000),
);
const BT470M: ColorPrimariesDesc = desc(
    (31000, 31600),
    (67000, 33000),
    (21000, 71000),
    (14000, 8000),
);
const SMPTE431: ColorPrimariesDesc = desc(
    (31400, 35100),
    (68000, 32000),
    (26500, 69000),
    (15000, 6000),
);

static LUMA_COEFFICIENTS: [Option<LumaCoefficients>; AVCOL_SPC_NB as usize] = [
    Some(luma(100000, 100000, 100000)),
    Some(luma(21260, 71520, 7220)),
    None,
    None,
    Some(luma(30000, 59000, 11000)),
    Some(luma(29900, 58700, 11400)),
    Some(luma(29900, 58700, 11400)),
    Some(luma(21200, 70100, 8700)),
    Some(luma(25000, 50000, 25000)),
    Some(luma(26270, 67800, 5930)),
    Some(luma(26270, 67800, 5930)),
    None,
    None,
    None,
    None,
    None,
    None,
    None,
];

static COLOR_PRIMARIES: [Option<ColorPrimariesDesc>; AVCOL_PRI_NB as usize] = [
    None,
    Some(BT709),
    None,
    None,
    Some(BT470M),
    Some(desc(
        (31270, 32900),
        (64000, 33000),
        (29000, 60000),
        (15000, 6000),
    )),
    Some(desc(
        (31270, 32900),
        (63000, 34000),
        (31000, 59500),
        (15500, 7000),
    )),
    Some(desc(
        (31270, 32900),
        (63000, 34000),
        (31000, 59500),
        (15500, 7000),
    )),
    Some(desc(
        (31000, 31600),
        (68100, 31900),
        (24300, 69200),
        (14500, 4900),
    )),
    Some(desc(
        (31270, 32900),
        (70800, 29200),
        (17000, 79700),
        (13100, 4600),
    )),
    Some(ColorPrimariesDesc {
        wp: CieXy {
            x: make_q(1, 3),
            y: make_q(1, 3),
        },
        prim: PrimaryCoefficients {
            r: xy(100000, 0),
            g: xy(0, 100000),
            b: xy(0, 0),
        },
    }),
    Some(SMPTE431),
    Some(desc(
        (31270, 32900),
        (68000, 32000),
        (26500, 69000),
        (15000, 6000),
    )),
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    None,
    Some(desc(
        (31270, 32900),
        (63000, 34000),
        (29500, 60500),
        (15500, 7700),
    )),
];

/// The V-Gamut extended primaries descriptor.
static V_GAMUT: ColorPrimariesDesc = desc(
    (31270, 32900),
    (73000, 28000),
    (16500, 84000),
    (10000, -2999),
);

/// `av_csp_luma_coeffs_from_avcsp()`.
#[must_use]
pub fn av_csp_luma_coeffs_from_avcsp(csp: i32) -> Option<LumaCoefficients> {
    LUMA_COEFFICIENTS
        .get(usize::try_from(csp).ok()?)
        .copied()
        .flatten()
}

/// `av_csp_primaries_desc_from_id()`.
#[must_use]
pub fn av_csp_primaries_desc_from_id(prm: i32) -> Option<ColorPrimariesDesc> {
    if (0..AVCOL_PRI_NB).contains(&prm) {
        COLOR_PRIMARIES.get(prm as usize).copied().flatten()
    } else if (AVCOL_PRI_EXT_BASE..AVCOL_PRI_EXT_NB).contains(&prm) {
        (prm == AVCOL_PRI_V_GAMUT).then_some(V_GAMUT)
    } else {
        None
    }
}

fn abs_sub_q(r1: Rational, r2: Rational) -> Rational {
    let diff = sub_q(r1, r2);
    make_q(diff.num.wrapping_abs(), diff.den)
}

/// `av_csp_primaries_id_from_desc()`.
///
/// Returns [`AVCOL_PRI_UNSPECIFIED`] when no standard gamut matches.
#[must_use]
pub fn av_csp_primaries_id_from_desc(prm: &ColorPrimariesDesc) -> i32 {
    for (p, reference) in COLOR_PRIMARIES.iter().enumerate() {
        let Some(reference) = reference else {
            continue;
        };

        let mut delta = abs_sub_q(prm.prim.r.x, reference.prim.r.x);
        delta = add_q(delta, abs_sub_q(prm.prim.r.y, reference.prim.r.y));
        delta = add_q(delta, abs_sub_q(prm.prim.g.x, reference.prim.g.x));
        delta = add_q(delta, abs_sub_q(prm.prim.g.y, reference.prim.g.y));
        delta = add_q(delta, abs_sub_q(prm.prim.b.x, reference.prim.b.x));
        delta = add_q(delta, abs_sub_q(prm.prim.b.y, reference.prim.b.y));
        delta = add_q(delta, abs_sub_q(prm.wp.x, reference.wp.x));
        delta = add_q(delta, abs_sub_q(prm.wp.y, reference.wp.y));

        if cmp_q(delta, make_q(1, 1000)) < 0 {
            return p as i32;
        }
    }

    AVCOL_PRI_UNSPECIFIED
}

static APPROXIMATE_GAMMA: [f64; AVCOL_TRC_NB as usize] = [
    0.0, 1.961, 0.0, 0.0, 2.2, 2.8, 1.961, 1.961, 1.0, 0.0, 0.0, 0.0, 1.961, 2.2, 1.961, 1.961,
    0.0, 2.6, 0.0,
];

static APPROXIMATE_EOTF_GAMMA: [f64; AVCOL_TRC_NB as usize] = [
    0.0, 2.2, 0.0, 0.0, 2.2, 2.8, 2.2, 2.2, 1.0, 0.0, 0.0, 0.0, 2.2, 2.2, 2.2, 2.2, 0.0, 2.6, 0.0,
];

/// `av_csp_approximate_trc_gamma()`.
#[must_use]
pub fn av_csp_approximate_trc_gamma(trc: i32) -> f64 {
    if (0..AVCOL_TRC_NB).contains(&trc) {
        APPROXIMATE_GAMMA[trc as usize]
    } else if trc == AVCOL_TRC_V_LOG {
        2.2
    } else {
        0.0
    }
}

/// `av_csp_approximate_eotf_gamma()`.
#[must_use]
pub fn av_csp_approximate_eotf_gamma(trc: i32) -> f64 {
    if (0..AVCOL_TRC_NB).contains(&trc) {
        APPROXIMATE_EOTF_GAMMA[trc as usize]
    } else if trc == AVCOL_TRC_V_LOG {
        2.2
    } else {
        0.0
    }
}

const BT709_ALPHA: f64 = 1.099296826809442;
const BT709_BETA: f64 = 0.018053968510807;

fn trc_bt709(lc: f64) -> f64 {
    if 0.0 > lc {
        0.0
    } else if BT709_BETA > lc {
        4.500 * lc
    } else {
        BT709_ALPHA * lc.powf(0.45) - (BT709_ALPHA - 1.0)
    }
}

fn trc_bt709_inv(e: f64) -> f64 {
    let b = 4.500 * BT709_BETA;
    if 0.0 > e {
        0.0
    } else if b > e {
        e / 4.500
    } else {
        ((e + (BT709_ALPHA - 1.0)) / BT709_ALPHA).powf(1.0 / 0.45)
    }
}

fn trc_gamma22(lc: f64) -> f64 {
    if 0.0 > lc { 0.0 } else { lc.powf(1.0 / 2.2) }
}

fn trc_gamma22_inv(e: f64) -> f64 {
    if 0.0 > e { 0.0 } else { e.powf(2.2) }
}

fn trc_gamma28(lc: f64) -> f64 {
    if 0.0 > lc { 0.0 } else { lc.powf(1.0 / 2.8) }
}

fn trc_gamma28_inv(e: f64) -> f64 {
    if 0.0 > e { 0.0 } else { e.powf(2.8) }
}

fn trc_smpte240m(lc: f64) -> f64 {
    const A: f64 = 1.1115;
    const B: f64 = 0.0228;
    if 0.0 > lc {
        0.0
    } else if B > lc {
        4.000 * lc
    } else {
        A * lc.powf(0.45) - (A - 1.0)
    }
}

fn trc_smpte240m_inv(e: f64) -> f64 {
    const A: f64 = 1.1115;
    let b = 4.000 * 0.0228;
    if 0.0 > e {
        0.0
    } else if b > e {
        e / 4.000
    } else {
        ((e + (A - 1.0)) / A).powf(1.0 / 0.45)
    }
}

fn trc_linear(lc: f64) -> f64 {
    lc
}

fn trc_log(lc: f64) -> f64 {
    if 0.01 > lc {
        0.0
    } else {
        1.0 + lc.log10() / 2.0
    }
}

fn trc_log_inv(e: f64) -> f64 {
    if 0.0 > e {
        0.01
    } else {
        10.0f64.powf(2.0 * (e - 1.0))
    }
}

fn trc_log_sqrt(lc: f64) -> f64 {
    if 0.00316227766 > lc {
        0.0
    } else {
        1.0 + lc.log10() / 2.5
    }
}

fn trc_log_sqrt_inv(e: f64) -> f64 {
    if 0.0 > e {
        0.00316227766
    } else {
        10.0f64.powf(2.5 * (e - 1.0))
    }
}

fn trc_iec61966_2_4(lc: f64) -> f64 {
    if -BT709_BETA >= lc {
        -BT709_ALPHA * (-lc).powf(0.45) + (BT709_ALPHA - 1.0)
    } else if BT709_BETA > lc {
        4.500 * lc
    } else {
        BT709_ALPHA * lc.powf(0.45) - (BT709_ALPHA - 1.0)
    }
}

fn trc_iec61966_2_4_inv(e: f64) -> f64 {
    let b = 4.500 * BT709_BETA;
    if -b >= e {
        -(((-e + (BT709_ALPHA - 1.0)) / BT709_ALPHA).powf(1.0 / 0.45))
    } else if b > e {
        e / 4.500
    } else {
        ((e + (BT709_ALPHA - 1.0)) / BT709_ALPHA).powf(1.0 / 0.45)
    }
}

fn trc_bt1361(lc: f64) -> f64 {
    if -0.0045 >= lc {
        -(BT709_ALPHA * (-4.0 * lc).powf(0.45) - (BT709_ALPHA - 1.0)) / 4.0
    } else if BT709_BETA > lc {
        4.500 * lc
    } else {
        BT709_ALPHA * lc.powf(0.45) - (BT709_ALPHA - 1.0)
    }
}

fn trc_bt1361_inv(e: f64) -> f64 {
    let b = 4.500 * BT709_BETA;
    if -0.02025 >= e {
        -(((-4.0 * e + (BT709_ALPHA - 1.0)) / BT709_ALPHA).powf(1.0 / 0.45)) / 4.0
    } else if b > e {
        e / 4.500
    } else {
        ((e + (BT709_ALPHA - 1.0)) / BT709_ALPHA).powf(1.0 / 0.45)
    }
}

fn trc_iec61966_2_1(lc: f64) -> f64 {
    const A: f64 = 1.055;
    const B: f64 = 0.0031308;
    if 0.0 > lc {
        0.0
    } else if B > lc {
        12.92 * lc
    } else {
        A * lc.powf(1.0 / 2.4) - (A - 1.0)
    }
}

fn trc_iec61966_2_1_inv(e: f64) -> f64 {
    const A: f64 = 1.055;
    let b = 12.92 * 0.0031308;
    if 0.0 > e {
        0.0
    } else if b > e {
        e / 12.92
    } else {
        ((e + (A - 1.0)) / A).powf(2.4)
    }
}

const PQ_C1: f64 = 3424.0 / 4096.0;
const PQ_C2: f64 = 32.0 * 2413.0 / 4096.0;
const PQ_C3: f64 = 32.0 * 2392.0 / 4096.0;
const PQ_M: f64 = 128.0 * 2523.0 / 4096.0;
const PQ_N: f64 = 0.25 * 2610.0 / 4096.0;

fn trc_smpte_st2084(lc: f64) -> f64 {
    let l = lc / 10000.0;
    let ln = l.powf(PQ_N);
    if 0.0 > lc {
        0.0
    } else {
        ((PQ_C1 + PQ_C2 * ln) / (1.0 + PQ_C3 * ln)).powf(PQ_M)
    }
}

fn trc_smpte_st2084_inv(e: f64) -> f64 {
    let em = e.powf(1.0 / PQ_M);
    if PQ_C1 > em {
        0.0
    } else {
        10000.0 * ((em - PQ_C1) / (PQ_C2 - PQ_C3 * em)).powf(1.0 / PQ_N)
    }
}

fn trc_smpte_st428_1(lc: f64) -> f64 {
    if 0.0 > lc {
        0.0
    } else {
        (48.00 / 52.37 * lc).powf(1.0 / 2.6)
    }
}

fn trc_smpte_st428_1_inv(e: f64) -> f64 {
    if 0.0 > e {
        0.0
    } else {
        52.37 / 48.00 * e.powf(2.6)
    }
}

const HLG_A: f64 = 0.17883277;
const HLG_B: f64 = 0.28466892;
const HLG_C: f64 = 0.55991073;

fn trc_arib_std_b67(lc: f64) -> f64 {
    if 0.0 > lc {
        0.0
    } else if lc <= 1.0 / 12.0 {
        (3.0 * lc).sqrt()
    } else {
        HLG_A * (12.0 * lc - HLG_B).ln() + HLG_C
    }
}

fn trc_arib_std_b67_inv(e: f64) -> f64 {
    if 0.0 > e {
        0.0
    } else if e <= 0.5 {
        e * e / 3.0
    } else {
        (((e - HLG_C) / HLG_A).exp() + HLG_B) / 12.0
    }
}

const VLOG_C1: f64 = 0.01;
const VLOG_C2: f64 = 0.181;
const VLOG_B: f64 = 0.00873;
const VLOG_C: f64 = 0.241514;
const VLOG_D: f64 = 0.598206;

fn trc_v_log(e: f64) -> f64 {
    if e < VLOG_C1 {
        5.6 * e + 0.125
    } else {
        VLOG_C * (e + VLOG_B).log10() + VLOG_D
    }
}

fn trc_v_log_inv(e: f64) -> f64 {
    if e < VLOG_C2 {
        (e - 0.125) / 5.6
    } else {
        10.0f64.powf((e - VLOG_D) / VLOG_C) - VLOG_B
    }
}

/// `av_csp_trc_func_from_id()`.
#[must_use]
pub fn av_csp_trc_func_from_id(trc: i32) -> Option<TrcFunction> {
    match trc {
        AVCOL_TRC_BT709 | AVCOL_TRC_SMPTE170M | AVCOL_TRC_BT2020_10 | AVCOL_TRC_BT2020_12 => {
            Some(trc_bt709)
        }
        AVCOL_TRC_GAMMA22 => Some(trc_gamma22),
        AVCOL_TRC_GAMMA28 => Some(trc_gamma28),
        AVCOL_TRC_SMPTE240M => Some(trc_smpte240m),
        AVCOL_TRC_LINEAR => Some(trc_linear),
        AVCOL_TRC_LOG => Some(trc_log),
        AVCOL_TRC_LOG_SQRT => Some(trc_log_sqrt),
        AVCOL_TRC_IEC61966_2_4 => Some(trc_iec61966_2_4),
        AVCOL_TRC_BT1361_ECG => Some(trc_bt1361),
        AVCOL_TRC_IEC61966_2_1 => Some(trc_iec61966_2_1),
        AVCOL_TRC_SMPTE2084 => Some(trc_smpte_st2084),
        AVCOL_TRC_SMPTE428 => Some(trc_smpte_st428_1),
        AVCOL_TRC_ARIB_STD_B67 => Some(trc_arib_std_b67),
        AVCOL_TRC_V_LOG => Some(trc_v_log),
        _ => None,
    }
}

/// `av_csp_trc_func_inv_from_id()`.
#[must_use]
pub fn av_csp_trc_func_inv_from_id(trc: i32) -> Option<TrcFunction> {
    match trc {
        AVCOL_TRC_BT709 | AVCOL_TRC_SMPTE170M | AVCOL_TRC_BT2020_10 | AVCOL_TRC_BT2020_12 => {
            Some(trc_bt709_inv)
        }
        AVCOL_TRC_GAMMA22 => Some(trc_gamma22_inv),
        AVCOL_TRC_GAMMA28 => Some(trc_gamma28_inv),
        AVCOL_TRC_SMPTE240M => Some(trc_smpte240m_inv),
        AVCOL_TRC_LINEAR => Some(trc_linear),
        AVCOL_TRC_LOG => Some(trc_log_inv),
        AVCOL_TRC_LOG_SQRT => Some(trc_log_sqrt_inv),
        AVCOL_TRC_IEC61966_2_4 => Some(trc_iec61966_2_4_inv),
        AVCOL_TRC_BT1361_ECG => Some(trc_bt1361_inv),
        AVCOL_TRC_IEC61966_2_1 => Some(trc_iec61966_2_1_inv),
        AVCOL_TRC_SMPTE2084 => Some(trc_smpte_st2084_inv),
        AVCOL_TRC_SMPTE428 => Some(trc_smpte_st428_1_inv),
        AVCOL_TRC_ARIB_STD_B67 => Some(trc_arib_std_b67_inv),
        AVCOL_TRC_V_LOG => Some(trc_v_log_inv),
        _ => None,
    }
}

fn eotf_linear(lw: f64, lb: f64, e: [f64; 3]) -> [f64; 3] {
    e.map(|v| (lw - lb) * v + lb)
}

fn eotf_linear_inv(lw: f64, lb: f64, l: [f64; 3]) -> [f64; 3] {
    l.map(|v| (v - lb) / (lw - lb))
}

fn eotf_gamma22(lw: f64, lb: f64, e: [f64; 3]) -> [f64; 3] {
    eotf_linear(lw, lb, e.map(trc_gamma22_inv))
}

fn eotf_gamma22_inv(lw: f64, lb: f64, l: [f64; 3]) -> [f64; 3] {
    eotf_linear_inv(lw, lb, l).map(trc_gamma22)
}

fn eotf_gamma28(lw: f64, lb: f64, e: [f64; 3]) -> [f64; 3] {
    eotf_linear(lw, lb, e.map(trc_gamma28_inv))
}

fn eotf_gamma28_inv(lw: f64, lb: f64, l: [f64; 3]) -> [f64; 3] {
    eotf_linear_inv(lw, lb, l).map(trc_gamma28)
}

fn eotf_iec61966_2_1(lw: f64, lb: f64, e: [f64; 3]) -> [f64; 3] {
    eotf_linear(lw, lb, e.map(trc_iec61966_2_1_inv))
}

fn eotf_iec61966_2_1_inv(lw: f64, lb: f64, l: [f64; 3]) -> [f64; 3] {
    eotf_linear_inv(lw, lb, l).map(trc_iec61966_2_1)
}

fn eotf_smpte_st428_1(lw: f64, lb: f64, e: [f64; 3]) -> [f64; 3] {
    eotf_linear(lw, lb, e.map(trc_smpte_st428_1_inv))
}

fn eotf_smpte_st428_1_inv(lw: f64, lb: f64, l: [f64; 3]) -> [f64; 3] {
    eotf_linear_inv(lw, lb, l).map(trc_smpte_st428_1)
}

fn eotf_bt1886(lw: f64, lb: f64, e: [f64; 3]) -> [f64; 3] {
    let lw_inv = lw.powf(1.0 / 2.4);
    let lb_inv = lb.powf(1.0 / 2.4);
    let a = (lw_inv - lb_inv).powf(2.4);
    let b = lb_inv / (lw_inv - lb_inv);

    e.map(|v| if -b > v { 0.0 } else { a * (v + b).powf(2.4) })
}

fn eotf_bt1886_inv(lw: f64, lb: f64, l: [f64; 3]) -> [f64; 3] {
    let lw_inv = lw.powf(1.0 / 2.4);
    let lb_inv = lb.powf(1.0 / 2.4);
    let a = (lw_inv - lb_inv).powf(2.4);
    let b = lb_inv / (lw_inv - lb_inv);

    l.map(|v| {
        if 0.0 > v {
            0.0
        } else {
            (v / a).powf(1.0 / 2.4) - b
        }
    })
}

fn eotf_smpte_st2084(_lw: f64, _lb: f64, e: [f64; 3]) -> [f64; 3] {
    e.map(trc_smpte_st2084_inv)
}

fn eotf_smpte_st2084_inv(_lw: f64, _lb: f64, l: [f64; 3]) -> [f64; 3] {
    l.map(trc_smpte_st2084)
}

fn eotf_arib_std_b67(lw: f64, lb: f64, e: [f64; 3]) -> [f64; 3] {
    let gamma = (1.2 + 0.42 * (lw / 1000.0).log10()).max(1.0);
    let beta = (3.0 * (lb / lw).powf(1.0 / gamma)).sqrt();
    let e = e.map(|v| trc_arib_std_b67_inv((1.0 - beta) * v + beta));
    let luma = (0.2627 * e[0] + 0.6780 * e[1] + 0.0593 * e[2])
        .max(0.0)
        .powf(gamma - 1.0);
    e.map(|v| v * lw * luma)
}

fn eotf_arib_std_b67_inv(lw: f64, lb: f64, l: [f64; 3]) -> [f64; 3] {
    let gamma = (1.2 + 0.42 * (lw / 1000.0).log10()).max(1.0);
    let beta = (3.0 * (lb / lw).powf(1.0 / gamma)).sqrt();
    let luma = 0.2627 * l[0] + 0.6780 * l[1] + 0.0593 * l[2];
    let l = if luma > 0.0 {
        let scale = (luma / lw).powf((1.0 - gamma) / gamma) / lw;
        l.map(|v| v * scale)
    } else {
        [0.0; 3]
    };

    l.map(|v| (trc_arib_std_b67(v) - beta) / (1.0 - beta))
}

/// `av_csp_itu_eotf()`.
#[must_use]
pub fn av_csp_itu_eotf(trc: i32) -> Option<EotfFunction> {
    match trc {
        AVCOL_TRC_BT709
        | AVCOL_TRC_SMPTE170M
        | AVCOL_TRC_SMPTE240M
        | AVCOL_TRC_IEC61966_2_4
        | AVCOL_TRC_BT1361_ECG
        | AVCOL_TRC_BT2020_10
        | AVCOL_TRC_BT2020_12 => Some(eotf_bt1886),
        AVCOL_TRC_GAMMA22 => Some(eotf_gamma22),
        AVCOL_TRC_GAMMA28 => Some(eotf_gamma28),
        AVCOL_TRC_LINEAR => Some(eotf_linear),
        AVCOL_TRC_IEC61966_2_1 => Some(eotf_iec61966_2_1),
        AVCOL_TRC_SMPTE2084 => Some(eotf_smpte_st2084),
        AVCOL_TRC_SMPTE428 => Some(eotf_smpte_st428_1),
        AVCOL_TRC_ARIB_STD_B67 => Some(eotf_arib_std_b67),
        _ => None,
    }
}

/// `av_csp_itu_eotf_inv()`.
#[must_use]
pub fn av_csp_itu_eotf_inv(trc: i32) -> Option<EotfFunction> {
    match trc {
        AVCOL_TRC_BT709
        | AVCOL_TRC_SMPTE170M
        | AVCOL_TRC_SMPTE240M
        | AVCOL_TRC_IEC61966_2_4
        | AVCOL_TRC_BT1361_ECG
        | AVCOL_TRC_BT2020_10
        | AVCOL_TRC_BT2020_12 => Some(eotf_bt1886_inv),
        AVCOL_TRC_GAMMA22 => Some(eotf_gamma22_inv),
        AVCOL_TRC_GAMMA28 => Some(eotf_gamma28_inv),
        AVCOL_TRC_LINEAR => Some(eotf_linear_inv),
        AVCOL_TRC_IEC61966_2_1 => Some(eotf_iec61966_2_1_inv),
        AVCOL_TRC_SMPTE2084 => Some(eotf_smpte_st2084_inv),
        AVCOL_TRC_SMPTE428 => Some(eotf_smpte_st428_1_inv),
        AVCOL_TRC_ARIB_STD_B67 => Some(eotf_arib_std_b67_inv),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pixfmt::{AVCOL_PRI_BT709, AVCOL_SPC_BT709, AVCOL_SPC_RGB};

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0)
    }

    #[test]
    fn luma_coefficients_and_primaries_match_the_tables() {
        let bt709 = av_csp_luma_coeffs_from_avcsp(AVCOL_SPC_BT709).unwrap();
        assert_eq!(bt709.cr, make_q(21260, 100000));
        assert_eq!(bt709.cg, make_q(71520, 100000));
        assert_eq!(bt709.cb, make_q(7220, 100000));
        assert_eq!(
            av_csp_luma_coeffs_from_avcsp(AVCOL_SPC_RGB).unwrap().cr,
            make_q(100000, 100000)
        );
        assert_eq!(av_csp_luma_coeffs_from_avcsp(AVCOL_SPC_NB), None);
        assert_eq!(av_csp_luma_coeffs_from_avcsp(-1), None);

        let prim = av_csp_primaries_desc_from_id(AVCOL_PRI_BT709).unwrap();
        assert_eq!(prim.wp.x, make_q(31270, 100000));
        assert_eq!(prim.prim.r.x, make_q(64000, 100000));
        assert_eq!(av_csp_primaries_id_from_desc(&prim), AVCOL_PRI_BT709);

        let mut near = prim;
        near.wp.x = make_q(31279, 100000);
        assert_eq!(av_csp_primaries_id_from_desc(&near), AVCOL_PRI_BT709);
        near.wp.x = make_q(31370, 100000);
        assert_eq!(av_csp_primaries_id_from_desc(&near), AVCOL_PRI_UNSPECIFIED);

        let vgamut = av_csp_primaries_desc_from_id(AVCOL_PRI_V_GAMUT).unwrap();
        assert_eq!(vgamut.prim.b.y, make_q(-2999, 100000));
        assert_eq!(
            av_csp_primaries_id_from_desc(&vgamut),
            AVCOL_PRI_UNSPECIFIED
        );
        let garbage = ColorPrimariesDesc {
            wp: CieXy {
                x: make_q(0, 1),
                y: make_q(0, 1),
            },
            prim: PrimaryCoefficients {
                r: xy(0, 0),
                g: xy(0, 0),
                b: xy(0, 0),
            },
        };
        assert_eq!(
            av_csp_primaries_id_from_desc(&garbage),
            AVCOL_PRI_UNSPECIFIED
        );
        assert_eq!(av_csp_primaries_desc_from_id(AVCOL_PRI_NB), None);
    }

    #[test]
    fn gamma_approximations_match_the_tables() {
        assert_eq!(av_csp_approximate_trc_gamma(AVCOL_TRC_BT709), 1.961);
        assert_eq!(av_csp_approximate_trc_gamma(AVCOL_TRC_GAMMA22), 2.2);
        assert_eq!(av_csp_approximate_trc_gamma(AVCOL_TRC_SMPTE428), 2.6);
        assert_eq!(av_csp_approximate_trc_gamma(AVCOL_TRC_V_LOG), 2.2);
        assert_eq!(av_csp_approximate_trc_gamma(AVCOL_TRC_NB), 0.0);
        assert_eq!(av_csp_approximate_eotf_gamma(AVCOL_TRC_BT709), 2.2);
        assert_eq!(av_csp_approximate_eotf_gamma(AVCOL_TRC_GAMMA28), 2.8);
        assert_eq!(av_csp_approximate_eotf_gamma(AVCOL_TRC_NB), 0.0);
    }

    #[test]
    fn transfer_functions_round_trip_and_reject_unknown_ids() {
        for trc in [
            AVCOL_TRC_BT709,
            AVCOL_TRC_GAMMA22,
            AVCOL_TRC_IEC61966_2_1,
            AVCOL_TRC_SMPTE2084,
            AVCOL_TRC_ARIB_STD_B67,
            AVCOL_TRC_V_LOG,
        ] {
            let f = av_csp_trc_func_from_id(trc).unwrap();
            let inv = av_csp_trc_func_inv_from_id(trc).unwrap();
            let encoded = f(0.5);
            assert!(close(inv(encoded), 0.5), "TRC {trc}");
        }

        assert!(av_csp_trc_func_from_id(AVCOL_TRC_NB).is_none());
        assert!(av_csp_trc_func_inv_from_id(-1).is_none());
    }

    #[test]
    fn display_eotfs_round_trip_and_reject_unknown_ids() {
        let eotf = av_csp_itu_eotf(AVCOL_TRC_GAMMA22).unwrap();
        let inv = av_csp_itu_eotf_inv(AVCOL_TRC_GAMMA22).unwrap();
        let input = [0.1, 0.5, 0.9];
        let decoded = eotf(100.0, 0.1, input);
        let back = inv(100.0, 0.1, decoded);
        for (a, b) in back.iter().zip(input) {
            assert!(close(*a, b));
        }

        let pq = av_csp_itu_eotf(AVCOL_TRC_SMPTE2084).unwrap();
        assert!(pq(1000.0, 0.01, [0.5; 3]).iter().all(|v| *v > 0.0));
        assert!(av_csp_itu_eotf(AVCOL_TRC_LOG).is_none());
        assert!(av_csp_itu_eotf_inv(AVCOL_TRC_NB).is_none());
    }
}
