//! Host CPU features, core count and CPU-cap parsing.
//!
//! Rust counterpart of `libavutil/cpu.c` and `libavutil/cpu.h`.
//!
//! Ported: every `AV_CPU_FLAG_*` value, `av_get_cpu_flags()` with its cache,
//! `av_force_cpu_flags()`, `av_parse_cpu_caps()`, `av_cpu_count()` /
//! `av_cpu_force_count()` and `av_cpu_max_align()`.
//!
//! Three behaviors are not reproduced, and are noted where they live:
//! - the `av_log()` diagnostics (this workspace has no logging subsystem yet);
//! - `av_parse_cpu_caps()` uses the token parser here instead of routing each
//!   `+`/`-` operand through `eval::av_expr_parse_and_eval()` as
//!   `av_opt_eval_flags()` does: flag names and numeric literals work, but
//!   operand expressions such as `"sse2*2"` do not. `eval.c` is now ported;
//!   wiring it up belongs with `opt.c`'s `set_string_number()`;
//! - `av_cpu_count()`'s OS-specific affinity query: the standard library's
//!   logical parallelism is used instead, which can differ when the process
//!   affinity mask is restricted.

use core::ffi::{c_int, c_uint};
use core::sync::atomic::{AtomicI32, Ordering};

/// `AV_CPU_FLAG_FORCE`: deprecated, still defined because
/// `FF_API_CPU_FLAG_FORCE` is enabled for libavutil major version 61.
pub const AV_CPU_FLAG_FORCE: c_int = -0x8000_0000;

// AV_CPU_FLAG_* from `libavutil/cpu.h`, x86 values.
pub const AV_CPU_FLAG_MMX: c_int = 0x0001;
pub const AV_CPU_FLAG_MMXEXT: c_int = 0x0002;
pub const AV_CPU_FLAG_MMX2: c_int = AV_CPU_FLAG_MMXEXT;
pub const AV_CPU_FLAG_3DNOW: c_int = 0x0004;
pub const AV_CPU_FLAG_SSE: c_int = 0x0008;
pub const AV_CPU_FLAG_SSE2: c_int = 0x0010;
pub const AV_CPU_FLAG_3DNOWEXT: c_int = 0x0020;
pub const AV_CPU_FLAG_SSE3: c_int = 0x0040;
pub const AV_CPU_FLAG_SSSE3: c_int = 0x0080;
pub const AV_CPU_FLAG_SSE4: c_int = 0x0100;
pub const AV_CPU_FLAG_SSE42: c_int = 0x0200;
pub const AV_CPU_FLAG_XOP: c_int = 0x0400;
pub const AV_CPU_FLAG_FMA4: c_int = 0x0800;
pub const AV_CPU_FLAG_CMOV: c_int = 0x1000;
pub const AV_CPU_FLAG_AVX: c_int = 0x4000;
pub const AV_CPU_FLAG_AVX2: c_int = 0x8000;
pub const AV_CPU_FLAG_FMA3: c_int = 0x1_0000;
pub const AV_CPU_FLAG_BMI1: c_int = 0x2_0000;
pub const AV_CPU_FLAG_BMI2: c_int = 0x4_0000;
pub const AV_CPU_FLAG_AESNI: c_int = 0x8_0000;
pub const AV_CPU_FLAG_AVX512: c_int = 0x10_0000;
pub const AV_CPU_FLAG_AVX512ICL: c_int = 0x20_0000;
pub const AV_CPU_FLAG_CLMUL: c_int = 0x40_0000;
pub const AV_CPU_FLAG_AVXVNNI: c_int = 0x80_0000;
pub const AV_CPU_FLAG_SLOW_GATHER: c_int = 0x200_0000;
pub const AV_CPU_FLAG_SSSE3SLOW: c_int = 0x400_0000;
pub const AV_CPU_FLAG_AVXSLOW: c_int = 0x800_0000;
pub const AV_CPU_FLAG_ATOM: c_int = 0x1000_0000;
pub const AV_CPU_FLAG_SSE3SLOW: c_int = 0x2000_0000;
pub const AV_CPU_FLAG_SSE2SLOW: c_int = 0x4000_0000;

// AV_CPU_FLAG_* for the other architectures. They share bit values across
// architectures, so they are only meaningful for their own CPU.
pub const AV_CPU_FLAG_ALTIVEC: c_int = 0x0001;
pub const AV_CPU_FLAG_VSX: c_int = 0x0002;
pub const AV_CPU_FLAG_POWER8: c_int = 0x0004;

pub const AV_CPU_FLAG_ARMV5TE: c_int = 1 << 0;
pub const AV_CPU_FLAG_ARMV6: c_int = 1 << 1;
pub const AV_CPU_FLAG_ARMV6T2: c_int = 1 << 2;
pub const AV_CPU_FLAG_VFP: c_int = 1 << 3;
pub const AV_CPU_FLAG_VFPV3: c_int = 1 << 4;
pub const AV_CPU_FLAG_NEON: c_int = 1 << 5;
pub const AV_CPU_FLAG_ARMV8: c_int = 1 << 6;
pub const AV_CPU_FLAG_VFP_VM: c_int = 1 << 7;
pub const AV_CPU_FLAG_DOTPROD: c_int = 1 << 8;
pub const AV_CPU_FLAG_I8MM: c_int = 1 << 9;
pub const AV_CPU_FLAG_SVE: c_int = 1 << 10;
pub const AV_CPU_FLAG_SVE2: c_int = 1 << 11;
pub const AV_CPU_FLAG_SME: c_int = 1 << 12;
pub const AV_CPU_FLAG_ARM_CRC: c_int = 1 << 13;
pub const AV_CPU_FLAG_SME2: c_int = 1 << 14;
pub const AV_CPU_FLAG_SME_I16I64: c_int = 1 << 15;
pub const AV_CPU_FLAG_SETEND: c_int = 1 << 16;
pub const AV_CPU_FLAG_PMULL: c_int = 1 << 17;
pub const AV_CPU_FLAG_EOR3: c_int = 1 << 18;
pub const AV_CPU_FLAG_ARM_AES: c_int = 1 << 19;

pub const AV_CPU_FLAG_MMI: c_int = 1 << 0;
pub const AV_CPU_FLAG_MSA: c_int = 1 << 1;

pub const AV_CPU_FLAG_LSX: c_int = 1 << 0;
pub const AV_CPU_FLAG_LASX: c_int = 1 << 1;

pub const AV_CPU_FLAG_RVI: c_int = 1 << 0;
pub const AV_CPU_FLAG_RVV_I32: c_int = 1 << 3;
pub const AV_CPU_FLAG_RVV_F32: c_int = 1 << 4;
pub const AV_CPU_FLAG_RVV_I64: c_int = 1 << 5;
pub const AV_CPU_FLAG_RVV_F64: c_int = 1 << 6;
pub const AV_CPU_FLAG_RVB_BASIC: c_int = 1 << 7;
pub const AV_CPU_FLAG_RV_ZVBB: c_int = 1 << 9;
pub const AV_CPU_FLAG_RV_MISALIGNED: c_int = 1 << 10;
pub const AV_CPU_FLAG_RVB: c_int = 1 << 11;

pub const AV_CPU_FLAG_SIMD128: c_int = 1 << 0;

/// `-1` means "not detected yet"; `av_force_cpu_flags(-1)` restores that.
static CPU_FLAGS: AtomicI32 = AtomicI32::new(-1);
/// Overridden core count, `-1` (or anything below 1) for detection.
static CPU_COUNT: AtomicI32 = AtomicI32::new(-1);

#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
fn detect_cpu_flags() -> c_int {
    crate::x86::cpu::get_cpu_flags_x86()
}

#[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
fn detect_cpu_flags() -> c_int {
    0
}

/// `av_get_cpu_flags()`: the flags detected for this CPU, or the forced ones.
pub fn get_cpu_flags() -> c_int {
    let flags = CPU_FLAGS.load(Ordering::Relaxed);
    if flags != -1 {
        return flags;
    }

    let detected = detect_cpu_flags();
    CPU_FLAGS.store(detected, Ordering::Relaxed);
    detected
}

/// `av_force_cpu_flags()`: replace detection with `flags`; `-1` re-enables it.
pub fn force_cpu_flags(flags: c_int) {
    let mut flags = flags;

    // x86 keeps the historical "MMX implied by specified flags" adjustment.
    if cfg!(any(target_arch = "x86", target_arch = "x86_64"))
        && flags
            & (AV_CPU_FLAG_3DNOW
                | AV_CPU_FLAG_3DNOWEXT
                | AV_CPU_FLAG_MMXEXT
                | AV_CPU_FLAG_SSE
                | AV_CPU_FLAG_SSE2
                | AV_CPU_FLAG_SSE2SLOW
                | AV_CPU_FLAG_SSE3
                | AV_CPU_FLAG_SSE3SLOW
                | AV_CPU_FLAG_SSSE3
                | AV_CPU_FLAG_SSE4
                | AV_CPU_FLAG_SSE42
                | AV_CPU_FLAG_AVX
                | AV_CPU_FLAG_AVXSLOW
                | AV_CPU_FLAG_XOP
                | AV_CPU_FLAG_FMA3
                | AV_CPU_FLAG_FMA4
                | AV_CPU_FLAG_AVX2
                | AV_CPU_FLAG_AVX512)
            != 0
        && flags & AV_CPU_FLAG_MMX == 0
    {
        flags |= AV_CPU_FLAG_MMX;
    }

    CPU_FLAGS.store(flags, Ordering::Relaxed);
}

// The x86 presets from `cpuflags_opts`, which name several bits at once.
const CPU_FLAG_P2: c_int = AV_CPU_FLAG_CMOV | AV_CPU_FLAG_MMX;
const CPU_FLAG_P3: c_int = CPU_FLAG_P2 | AV_CPU_FLAG_MMX2 | AV_CPU_FLAG_SSE;
const CPU_FLAG_P4: c_int = CPU_FLAG_P3 | AV_CPU_FLAG_SSE2;
const CPU_FLAG_K62: c_int = AV_CPU_FLAG_MMX | AV_CPU_FLAG_3DNOW;
const CPU_FLAG_ATHLON: c_int =
    CPU_FLAG_K62 | AV_CPU_FLAG_CMOV | AV_CPU_FLAG_3DNOWEXT | AV_CPU_FLAG_MMX2;
const CPU_FLAG_ATHLONXP: c_int = CPU_FLAG_ATHLON | AV_CPU_FLAG_SSE;
const CPU_FLAG_K8: c_int = CPU_FLAG_ATHLONXP | AV_CPU_FLAG_SSE2;

/// The x86 entries of `cpuflags_opts` in `av_parse_cpu_caps()`: every name the
/// original accepts, with the value its `AV_OPT_TYPE_CONST` entry holds.
const CPUFLAGS_OPTS: &[(&str, i64)] = &[
    ("mmx", AV_CPU_FLAG_MMX as i64),
    ("mmx2", AV_CPU_FLAG_MMX2 as i64),
    ("mmxext", AV_CPU_FLAG_MMX2 as i64),
    ("sse", AV_CPU_FLAG_SSE as i64),
    ("sse2", AV_CPU_FLAG_SSE2 as i64),
    ("sse2slow", AV_CPU_FLAG_SSE2SLOW as i64),
    ("sse3", AV_CPU_FLAG_SSE3 as i64),
    ("sse3slow", AV_CPU_FLAG_SSE3SLOW as i64),
    ("ssse3", AV_CPU_FLAG_SSSE3 as i64),
    ("atom", AV_CPU_FLAG_ATOM as i64),
    ("sse4.1", AV_CPU_FLAG_SSE4 as i64),
    ("sse4.2", AV_CPU_FLAG_SSE42 as i64),
    ("avx", AV_CPU_FLAG_AVX as i64),
    ("avxslow", AV_CPU_FLAG_AVXSLOW as i64),
    ("xop", AV_CPU_FLAG_XOP as i64),
    ("fma3", AV_CPU_FLAG_FMA3 as i64),
    ("fma4", AV_CPU_FLAG_FMA4 as i64),
    ("avx2", AV_CPU_FLAG_AVX2 as i64),
    ("bmi1", AV_CPU_FLAG_BMI1 as i64),
    ("bmi2", AV_CPU_FLAG_BMI2 as i64),
    ("3dnow", AV_CPU_FLAG_3DNOW as i64),
    ("3dnowext", AV_CPU_FLAG_3DNOWEXT as i64),
    ("cmov", AV_CPU_FLAG_CMOV as i64),
    ("aesni", AV_CPU_FLAG_AESNI as i64),
    ("clmul", AV_CPU_FLAG_CLMUL as i64),
    ("avx512", AV_CPU_FLAG_AVX512 as i64),
    ("avx512icl", AV_CPU_FLAG_AVX512ICL as i64),
    ("avxvnni", AV_CPU_FLAG_AVXVNNI as i64),
    ("slowgather", AV_CPU_FLAG_SLOW_GATHER as i64),
    ("pentium2", CPU_FLAG_P2 as i64),
    ("pentium3", CPU_FLAG_P3 as i64),
    ("pentium4", CPU_FLAG_P4 as i64),
    ("k6", AV_CPU_FLAG_MMX as i64),
    ("k62", CPU_FLAG_K62 as i64),
    ("athlon", CPU_FLAG_ATHLON as i64),
    ("athlonxp", CPU_FLAG_ATHLONXP as i64),
    ("k8", CPU_FLAG_K8 as i64),
];

/// `AVERROR(EINVAL)`: what the original returns for a name it cannot parse.
const AVERROR_EINVAL: c_int = -22;
/// `AVERROR(ERANGE)`: what the original returns for a value that is not a valid
/// set of 32-bit flags.
const AVERROR_ERANGE: c_int = -34;

/// `constant()` in `set_string_number()`: a name from the option table, or one
/// of the extra values it exposes to the numeric fallback.
fn constant(name: &str) -> Option<f64> {
    if let Some((_, value)) = CPUFLAGS_OPTS.iter().find(|(option, _)| *option == name) {
        return Some(*value as f64);
    }
    match name {
        "default" | "none" => Some(0.0),
        "min" => Some(i64::MIN as f64),
        "max" => Some(i64::MAX as f64),
        "all" => Some(-1.0),
        _ => None,
    }
}

/// The subset of `av_strtod()`'s numeric forms the port accepts: decimal (with
/// an optional exponent) or `0x` hexadecimal, without its suffix forms.
fn parse_number(token: &str) -> Option<f64> {
    let hex = token
        .strip_prefix("0x")
        .or_else(|| token.strip_prefix("0X"));
    match hex {
        // `from_str_radix()` accepts a leading '+' in the digits; `strtod()`
        // does not accept one after the `0x` prefix.
        Some(digits) if digits.bytes().all(|byte| byte.is_ascii_hexdigit()) => {
            u64::from_str_radix(digits, 16)
                .ok()
                .map(|value| value as f64)
        }
        Some(_) => None,
        None => token.parse().ok(),
    }
}

/// `write_number()` for `AV_OPT_TYPE_FLAGS`: the value must be `-1` through
/// `0xFFFFFFFF` and carry no fractional part (the original's
/// `llrint(d * 256) & 255` check), and is then stored as 32 bits.
fn flag_bits(value: f64) -> Result<c_uint, c_int> {
    if value < -1.5 || value > c_uint::MAX as f64 + 0.5 {
        return Err(AVERROR_ERANGE);
    }
    if (value * 256.0).round_ties_even() as i64 & 255 != 0 {
        return Err(AVERROR_ERANGE);
    }
    Ok(value.round_ties_even() as i64 as c_uint)
}

/// `av_parse_cpu_caps()`: apply a `-cpuflags`-style string to `flags`.
///
/// The original hands the string to `av_opt_eval_flags()` with the
/// `AV_OPT_TYPE_FLAGS` option `flags` (unit `"flags"`), which ends up in
/// `set_string_number()`: a `+name` or `-name` token sets or clears that name's
/// bits, a bare token replaces the value, and a numeric token parses as a flag
/// value. `none`, `default`, `all`, `min` and `max` are the extra names the
/// option exposes. The names are the `#if ARCH_X86` entries of the original
/// table, the architecture of the recorded build.
///
/// Returns 0, `AVERROR(EINVAL)` for an unknown token or `AVERROR(ERANGE)` for a
/// value outside `-1 ..= 0xFFFFFFFF` or with a fractional part. As in the
/// original, tokens parsed before a failing token stay applied.
pub fn parse_cpu_caps(flags: &mut c_uint, s: &str) -> c_int {
    let mut rest = s;

    loop {
        let (cmd, after) = match rest.as_bytes().first() {
            Some(b'+') => (Some(b'+'), &rest[1..]),
            Some(b'-') => (Some(b'-'), &rest[1..]),
            _ => (None, rest),
        };
        // `set_string_number()` splits at the next '+' or '-'. When that leaves
        // an empty token it looks the whole remainder up instead (`i ? buf : val`).
        let end = after.find(['+', '-']).unwrap_or(after.len());
        let token = if end > 0 { &after[..end] } else { after };

        let value = match constant(token).or_else(|| parse_number(token)) {
            Some(value) => value,
            None => return AVERROR_EINVAL,
        };
        let bits = match flag_bits(value) {
            Ok(bits) => bits,
            Err(error) => return error,
        };

        match cmd {
            Some(b'+') => *flags |= bits,
            Some(b'-') => *flags &= !bits,
            _ => *flags = bits,
        }

        rest = &after[end..];
        if end == 0 || rest.is_empty() {
            return 0;
        }
    }
}

/// `av_cpu_count()`: logical cores the process may run on.
pub fn cpu_count() -> c_int {
    let mut count = std::thread::available_parallelism()
        .map(|count| count.get() as c_int)
        .unwrap_or(1);

    let forced = CPU_COUNT.load(Ordering::Relaxed);
    if forced > 0 {
        count = forced;
    }

    count
}

/// `av_cpu_force_count()`: override the count; a value below 1 re-enables
/// detection.
pub fn force_cpu_count(count: c_int) {
    CPU_COUNT.store(count, Ordering::Relaxed);
}

/// `av_cpu_max_align()`: the largest alignment the enabled code may require.
#[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
pub fn cpu_max_align() -> usize {
    crate::x86::cpu::get_cpu_max_align_x86()
}

#[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
pub fn cpu_max_align() -> usize {
    8
}

#[cfg(test)]
pub(crate) static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(all(test, any(target_arch = "x86", target_arch = "x86_64")))]
mod tests {
    use super::*;

    fn lock() -> std::sync::MutexGuard<'static, ()> {
        TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    #[test]
    fn detected_flags_agree_with_the_standard_library() {
        let _guard = lock();
        let flags = get_cpu_flags();

        let expected = [
            (
                "mmx",
                AV_CPU_FLAG_MMX,
                std::arch::is_x86_feature_detected!("mmx"),
            ),
            (
                "sse",
                AV_CPU_FLAG_SSE,
                std::arch::is_x86_feature_detected!("sse"),
            ),
            (
                "sse2",
                AV_CPU_FLAG_SSE2,
                std::arch::is_x86_feature_detected!("sse2"),
            ),
            (
                "sse3",
                AV_CPU_FLAG_SSE3,
                std::arch::is_x86_feature_detected!("sse3"),
            ),
            (
                "ssse3",
                AV_CPU_FLAG_SSSE3,
                std::arch::is_x86_feature_detected!("ssse3"),
            ),
            (
                "sse4.1",
                AV_CPU_FLAG_SSE4,
                std::arch::is_x86_feature_detected!("sse4.1"),
            ),
            (
                "sse4.2",
                AV_CPU_FLAG_SSE42,
                std::arch::is_x86_feature_detected!("sse4.2"),
            ),
            (
                "avx",
                AV_CPU_FLAG_AVX,
                std::arch::is_x86_feature_detected!("avx"),
            ),
            (
                "avx2",
                AV_CPU_FLAG_AVX2,
                std::arch::is_x86_feature_detected!("avx2"),
            ),
            (
                "fma",
                AV_CPU_FLAG_FMA3,
                std::arch::is_x86_feature_detected!("fma"),
            ),
            (
                "aes",
                AV_CPU_FLAG_AESNI,
                std::arch::is_x86_feature_detected!("aes"),
            ),
            (
                "bmi1",
                AV_CPU_FLAG_BMI1,
                std::arch::is_x86_feature_detected!("bmi1"),
            ),
            (
                "bmi2",
                AV_CPU_FLAG_BMI2,
                std::arch::is_x86_feature_detected!("bmi2"),
            ),
        ];
        for (name, flag, supported) in expected {
            assert_eq!(flags & flag != 0, supported, "{name}");
        }

        // CMOV has no `is_x86_feature_detected!` name; read the bit directly.
        #[cfg(target_arch = "x86_64")]
        let leaf1_edx = core::arch::x86_64::__cpuid(1).edx;
        #[cfg(target_arch = "x86")]
        let leaf1_edx = core::arch::x86::__cpuid(1).edx;
        assert_eq!(flags & AV_CPU_FLAG_CMOV != 0, leaf1_edx & (1 << 15) != 0);
    }

    #[test]
    fn forcing_replaces_detection_and_mmx_is_implied() {
        let _guard = lock();
        let detected = get_cpu_flags();

        force_cpu_flags(AV_CPU_FLAG_SSE);
        assert_eq!(get_cpu_flags(), AV_CPU_FLAG_SSE | AV_CPU_FLAG_MMX);

        force_cpu_flags(AV_CPU_FLAG_CMOV);
        assert_eq!(get_cpu_flags(), AV_CPU_FLAG_CMOV);

        force_cpu_flags(AV_CPU_FLAG_MMX | AV_CPU_FLAG_AVX | AV_CPU_FLAG_AVXSLOW);
        assert_eq!(
            get_cpu_flags(),
            AV_CPU_FLAG_MMX | AV_CPU_FLAG_AVX | AV_CPU_FLAG_AVXSLOW
        );

        force_cpu_flags(-1);
        assert_eq!(get_cpu_flags(), detected);
    }

    #[test]
    fn parsing_accepts_names_updates_and_numbers() {
        let mut flags: c_uint = 0;
        assert_eq!(parse_cpu_caps(&mut flags, "mmx"), 0);
        assert_eq!(flags, AV_CPU_FLAG_MMX as c_uint);

        flags = 0;
        assert_eq!(parse_cpu_caps(&mut flags, "mmx+avx2-sse2"), 0);
        assert_eq!(
            flags,
            AV_CPU_FLAG_MMX as c_uint | AV_CPU_FLAG_AVX2 as c_uint
        );

        flags = 0;
        assert_eq!(parse_cpu_caps(&mut flags, "all"), 0);
        assert_eq!(flags, c_uint::MAX);

        flags = 0;
        assert_eq!(parse_cpu_caps(&mut flags, "0x10"), 0);
        assert_eq!(flags, 0x10);

        flags = 0;
        assert_eq!(parse_cpu_caps(&mut flags, "16+1"), 0);
        assert_eq!(flags, 17);
    }

    #[test]
    fn parsing_reports_the_original_errors() {
        let mut flags: c_uint = 0;
        assert_eq!(parse_cpu_caps(&mut flags, "bogus"), AVERROR_EINVAL);
        assert_eq!(flags, 0, "a rejected token leaves the value alone");

        flags = 0;
        assert_eq!(parse_cpu_caps(&mut flags, "sse2+bogus"), AVERROR_EINVAL);
        assert_eq!(
            flags, AV_CPU_FLAG_SSE2 as c_uint,
            "tokens before the failing one stay applied"
        );

        flags = 0;
        assert_eq!(parse_cpu_caps(&mut flags, "1.5"), AVERROR_ERANGE);
        assert_eq!(parse_cpu_caps(&mut flags, "4294967296"), AVERROR_ERANGE);
        assert_eq!(parse_cpu_caps(&mut flags, ""), AVERROR_EINVAL);
    }

    #[test]
    fn forced_cpu_count_overrides_detection() {
        let _guard = lock();
        let detected = cpu_count();
        assert!(detected >= 1, "a host always has one usable core");

        force_cpu_count(3);
        assert_eq!(cpu_count(), 3);

        force_cpu_count(0);
        assert_eq!(cpu_count(), detected);
    }

    #[test]
    fn max_align_grows_with_the_simd_flags() {
        let _guard = lock();
        let flags = get_cpu_flags();
        let align = cpu_max_align();

        assert!(matches!(align, 8 | 16 | 32 | 64), "align {align}");
        if flags & AV_CPU_FLAG_SSE2 != 0 {
            assert!(align >= 16, "SSE2 requires 16-byte alignment");
        }
        if flags & AV_CPU_FLAG_AVX != 0 {
            assert!(align >= 32, "AVX requires 32-byte alignment");
        }
        if flags & AV_CPU_FLAG_AVX512 != 0 {
            assert_eq!(align, 64);
        }
    }
}
