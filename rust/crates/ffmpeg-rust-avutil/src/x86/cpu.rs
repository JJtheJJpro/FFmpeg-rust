//! x86 CPU feature detection.
//!
//! Rust counterpart of `libavutil/x86/cpu.c`.
//!
//! The `HAVE_*` gates are properties of the recorded configure run: `build.rs`
//! fails the build if `rust/asm/config/<format>.asm` stops enabling them, so
//! the detection reports exactly what the recorded build enabled.

use core::ffi::c_int;

use super::CpuidRegisters;
use crate::cpu::{
    AV_CPU_FLAG_3DNOW, AV_CPU_FLAG_3DNOWEXT, AV_CPU_FLAG_AESNI, AV_CPU_FLAG_ATOM, AV_CPU_FLAG_AVX,
    AV_CPU_FLAG_AVX2, AV_CPU_FLAG_AVX512, AV_CPU_FLAG_AVX512ICL, AV_CPU_FLAG_AVXSLOW,
    AV_CPU_FLAG_AVXVNNI, AV_CPU_FLAG_BMI1, AV_CPU_FLAG_BMI2, AV_CPU_FLAG_CLMUL, AV_CPU_FLAG_CMOV,
    AV_CPU_FLAG_FMA3, AV_CPU_FLAG_FMA4, AV_CPU_FLAG_MMX, AV_CPU_FLAG_MMXEXT,
    AV_CPU_FLAG_SLOW_GATHER, AV_CPU_FLAG_SSE, AV_CPU_FLAG_SSE2, AV_CPU_FLAG_SSE2SLOW,
    AV_CPU_FLAG_SSE3, AV_CPU_FLAG_SSE3SLOW, AV_CPU_FLAG_SSE4, AV_CPU_FLAG_SSE42, AV_CPU_FLAG_SSSE3,
    AV_CPU_FLAG_SSSE3SLOW, AV_CPU_FLAG_XOP,
};

#[cfg(ffmpeg_rust_asm)]
fn cpuid_raw(leaf: u32, subleaf: u32) -> CpuidRegisters {
    super::cpuid(leaf, subleaf)
}

#[cfg(all(not(ffmpeg_rust_asm), target_arch = "x86_64"))]
fn cpuid_raw(leaf: u32, subleaf: u32) -> CpuidRegisters {
    let registers = core::arch::x86_64::__cpuid_count(leaf, subleaf);
    CpuidRegisters {
        eax: registers.eax,
        ebx: registers.ebx,
        ecx: registers.ecx,
        edx: registers.edx,
    }
}

#[cfg(all(not(ffmpeg_rust_asm), target_arch = "x86"))]
fn cpuid_raw(leaf: u32, subleaf: u32) -> CpuidRegisters {
    let registers = core::arch::x86::__cpuid_count(leaf, subleaf);
    CpuidRegisters {
        eax: registers.eax,
        ebx: registers.ebx,
        ecx: registers.ecx,
        edx: registers.edx,
    }
}

/// Read XCR0, which describes the extended state the OS has enabled.
fn xcr0_low() -> u32 {
    #[cfg(ffmpeg_rust_asm)]
    {
        // SAFETY: only called after CPUID reports OSXSAVE and AVX support, the
        // condition `libavutil/x86/cpu.c` uses before XGETBV.
        unsafe { super::xgetbv(0).0 }
    }
    #[cfg(all(not(ffmpeg_rust_asm), target_arch = "x86_64"))]
    {
        // SAFETY: as above; the CPUID check in `get_cpu_flags_x86` precedes it.
        unsafe { core::arch::x86_64::_xgetbv(0) as u32 }
    }
    #[cfg(all(not(ffmpeg_rust_asm), target_arch = "x86"))]
    {
        // SAFETY: as above; the CPUID check in `get_cpu_flags_x86` precedes it.
        unsafe { core::arch::x86::_xgetbv(0) as u32 }
    }
}

#[cfg(target_arch = "x86_64")]
const fn cpuid_supported() -> bool {
    true
}

#[cfg(all(target_arch = "x86", ffmpeg_rust_asm))]
unsafe extern "C" {
    fn ff_cpu_cpuid_test() -> c_int;
}

#[cfg(target_arch = "x86")]
fn cpuid_supported() -> bool {
    #[cfg(ffmpeg_rust_asm)]
    {
        // SAFETY: the assembly only toggles the EFLAGS ID bit and has no memory
        // effects.
        unsafe { ff_cpu_cpuid_test() != 0 }
    }
    #[cfg(not(ffmpeg_rust_asm))]
    {
        // Without the retained probe every target the Rust build supports is a
        // CPUID-capable i586 or newer.
        true
    }
}

/// CPUID leaf 0's vendor string: EBX, EDX, ECX in that order.
fn vendor_string(leaf0: CpuidRegisters) -> [u8; 12] {
    let mut vendor = [0u8; 12];
    vendor[..4].copy_from_slice(&leaf0.ebx.to_le_bytes());
    vendor[4..8].copy_from_slice(&leaf0.edx.to_le_bytes());
    vendor[8..].copy_from_slice(&leaf0.ecx.to_le_bytes());
    vendor
}

/// `ff_get_cpu_flags_x86()`: the `AV_CPU_FLAG_*` bits this CPU supports.
pub fn get_cpu_flags_x86() -> c_int {
    let mut rval: c_int = 0;

    if !cpuid_supported() {
        return 0;
    }

    let leaf0 = cpuid_raw(0, 0);
    let max_std_level = leaf0.eax;
    let vendor = vendor_string(leaf0);

    let mut family: u32 = 0;
    let mut model: u32 = 0;
    let mut xcr0_lo: u32 = 0;

    if max_std_level >= 1 {
        let leaf1 = cpuid_raw(1, 0);
        let std_caps = leaf1.edx;
        let ecx = leaf1.ecx;

        family = ((leaf1.eax >> 8) & 0xf) + ((leaf1.eax >> 20) & 0xff);
        model = ((leaf1.eax >> 4) & 0xf) + ((leaf1.eax >> 12) & 0xf0);

        if std_caps & (1 << 15) != 0 {
            rval |= AV_CPU_FLAG_CMOV;
        }
        if std_caps & (1 << 23) != 0 {
            rval |= AV_CPU_FLAG_MMX;
        }
        if std_caps & (1 << 25) != 0 {
            rval |= AV_CPU_FLAG_MMXEXT;
            rval |= AV_CPU_FLAG_SSE;
        }
        if std_caps & (1 << 26) != 0 {
            rval |= AV_CPU_FLAG_SSE2;
        }
        if ecx & 0x1 != 0 {
            rval |= AV_CPU_FLAG_SSE3;
        }
        if ecx & 0x2 != 0 {
            rval |= AV_CPU_FLAG_CLMUL;
        }
        if ecx & 0x200 != 0 {
            rval |= AV_CPU_FLAG_SSSE3;
        }
        if ecx & 0x0008_0000 != 0 {
            rval |= AV_CPU_FLAG_SSE4;
        }
        if ecx & 0x0010_0000 != 0 {
            rval |= AV_CPU_FLAG_SSE42;
        }
        if ecx & 0x0200_0000 != 0 {
            rval |= AV_CPU_FLAG_AESNI;
        }
        // OSXSAVE and AVX are both reported; only then may XCR0 be read.
        if ecx & 0x1800_0000 == 0x1800_0000 {
            xcr0_lo = xcr0_low();
            if xcr0_lo & 0x6 == 0x6 {
                rval |= AV_CPU_FLAG_AVX;
                if ecx & 0x0000_1000 != 0 {
                    rval |= AV_CPU_FLAG_FMA3;
                }
            }
        }
    }

    if max_std_level >= 7 {
        let leaf7 = cpuid_raw(7, 0);
        let ebx = leaf7.ebx;
        let ecx = leaf7.ecx;

        if rval & AV_CPU_FLAG_AVX != 0 && ebx & 0x0000_0020 != 0 {
            rval |= AV_CPU_FLAG_AVX2;

            // OPMASK/ZMM state must be enabled by the OS as well.
            if xcr0_lo & 0xe0 == 0xe0 && ebx & 0xd003_0000 == 0xd003_0000 {
                rval |= AV_CPU_FLAG_AVX512;
                if ebx & 0xd020_0000 == 0xd020_0000 && ecx & 0x5f42 == 0x5f42 {
                    rval |= AV_CPU_FLAG_AVX512ICL;
                }
            }
        }

        // BMI1/BMI2 need no OS support.
        if ebx & 0x0000_0008 != 0 {
            rval |= AV_CPU_FLAG_BMI1;
            if ebx & 0x0000_0100 != 0 {
                rval |= AV_CPU_FLAG_BMI2;
            }
        }

        // AVX-VNNI is VEX coded and needs the same YMM state as AVX2. Leaf 7,
        // subleaf 0 reports the highest valid subleaf in EAX.
        if rval & AV_CPU_FLAG_AVX != 0 && leaf7.eax >= 1 && cpuid_raw(7, 1).eax & 0x10 != 0 {
            rval |= AV_CPU_FLAG_AVXVNNI;
        }
    }

    let ext0 = cpuid_raw(0x8000_0000, 0);
    let max_ext_level = ext0.eax;
    let mut extended_ecx = None;

    if max_ext_level >= 0x8000_0001 {
        let ext = cpuid_raw(0x8000_0001, 0);
        let ecx = ext.ecx;
        let ext_caps = ext.edx;

        if ext_caps & (1u32 << 31) != 0 {
            rval |= AV_CPU_FLAG_3DNOW;
        }
        if ext_caps & (1 << 30) != 0 {
            rval |= AV_CPU_FLAG_3DNOWEXT;
        }
        if ext_caps & (1 << 23) != 0 {
            rval |= AV_CPU_FLAG_MMX;
        }
        if ext_caps & (1 << 22) != 0 {
            rval |= AV_CPU_FLAG_MMXEXT;
        }

        // XOP and FMA4 use the AVX coding scheme, so they need OS AVX support.
        if rval & AV_CPU_FLAG_AVX != 0 {
            if ecx & 0x0800 != 0 {
                rval |= AV_CPU_FLAG_XOP;
            }
            if ecx & 0x1_0000 != 0 {
                rval |= AV_CPU_FLAG_FMA4;
            }
        }

        extended_ecx = Some(ecx);
    }

    apply_vendor_rules(rval, &vendor, family, model, extended_ecx)
}

/// The vendor and model adjustments of `ff_get_cpu_flags_x86()`.
///
/// The original applies the AMD half inside the extended-leaf block and the
/// Intel half after it. Both only read flags that are already set, so calling
/// one function after the extended leaf is equivalent. `extended_ecx` is the
/// ECX of leaf `0x80000001`, or `None` when that leaf does not exist, which is
/// also when the original skips its whole AMD block.
fn apply_vendor_rules(
    mut rval: c_int,
    vendor: &[u8; 12],
    family: u32,
    model: u32,
    extended_ecx: Option<u32>,
) -> c_int {
    if vendor == b"AuthenticAMD"
        && let Some(ecx) = extended_ecx
    {
        // SSE2 is present but usually not faster than MMX/SSE except on CPUs
        // with SSE4a.
        if rval & AV_CPU_FLAG_SSE2 != 0 && ecx & 0x40 == 0 {
            rval |= AV_CPU_FLAG_SSE2SLOW;
        }

        // Bulldozer and Jaguar lack 256-bit execution units.
        if (family == 0x15 || family == 0x16) && rval & AV_CPU_FLAG_AVX != 0 {
            rval |= AV_CPU_FLAG_AVXSLOW;
        }

        // Zen 3 and earlier have slow gathers.
        if family <= 0x19 && rval & AV_CPU_FLAG_AVX2 != 0 {
            rval |= AV_CPU_FLAG_SLOW_GATHER;
        }
    }

    if vendor == b"GenuineIntel" {
        // Banias, Dothan and Yonah support SSE2/SSE3 but are usually faster
        // with MMX, so only the SLOW variants are advertised.
        if family == 6 && (model == 9 || model == 13 || model == 14) {
            if rval & AV_CPU_FLAG_SSE2 != 0 {
                rval ^= AV_CPU_FLAG_SSE2SLOW | AV_CPU_FLAG_SSE2;
            }
            if rval & AV_CPU_FLAG_SSE3 != 0 {
                rval ^= AV_CPU_FLAG_SSE3SLOW | AV_CPU_FLAG_SSE3;
            }
        }

        if family == 6 && model == 28 {
            rval |= AV_CPU_FLAG_ATOM;
        }

        // Conroe has a slow shuffle unit; low-end Penryns and Nehalems lack
        // SSE4 and are excluded by the model check.
        if rval & AV_CPU_FLAG_SSSE3 != 0
            && rval & AV_CPU_FLAG_SSE4 == 0
            && family == 6
            && model < 23
        {
            rval |= AV_CPU_FLAG_SSSE3SLOW;
        }

        // Ice Lake and earlier have slow gathers because of the Gather Data
        // Sampling mitigation.
        if rval & AV_CPU_FLAG_AVX2 != 0 && family == 6 && model < 143 {
            rval |= AV_CPU_FLAG_SLOW_GATHER;
        }
    }

    rval
}

/// `ff_get_cpu_max_align_x86()`: alignment implied by the enabled flags.
pub fn get_cpu_max_align_x86() -> usize {
    let flags = crate::cpu::get_cpu_flags();

    if flags & AV_CPU_FLAG_AVX512 != 0 {
        return 64;
    }
    if flags
        & (AV_CPU_FLAG_AVX2
            | AV_CPU_FLAG_AVX
            | AV_CPU_FLAG_XOP
            | AV_CPU_FLAG_FMA4
            | AV_CPU_FLAG_FMA3
            | AV_CPU_FLAG_AVXSLOW)
        != 0
    {
        return 32;
    }
    if flags
        & (AV_CPU_FLAG_AESNI
            | AV_CPU_FLAG_SSE42
            | AV_CPU_FLAG_SSE4
            | AV_CPU_FLAG_SSSE3
            | AV_CPU_FLAG_SSE3
            | AV_CPU_FLAG_SSE2
            | AV_CPU_FLAG_SSE
            | AV_CPU_FLAG_ATOM
            | AV_CPU_FLAG_SSSE3SLOW
            | AV_CPU_FLAG_SSE3SLOW
            | AV_CPU_FLAG_SSE2SLOW)
        != 0
    {
        return 16;
    }

    8
}

/// Configure-time `HAVE_*` values from the recorded assembler config, written
/// by `build.rs`. The original `CPUEXT` macros test these gates before any
/// runtime flag, so a build without a particular kernel never advertises it.
mod have {
    include!(concat!(env!("OUT_DIR"), "/have.rs"));
}

/// `CPUEXT_SUFFIX`: the feature flag is set and the recorded build enabled it.
fn ext(flags: c_int, have: bool, flag: c_int) -> bool {
    have && flags & flag != 0
}

/// `CPUEXT_SUFFIX_FAST2`: the feature flag is set and its slow bit is clear.
fn ext_fast(flags: c_int, have: bool, flag: c_int, slow_bit: c_int) -> bool {
    have && flags & flag != 0 && flags & slow_bit == 0
}

/// `CPUEXT_SUFFIX_SLOW`: the original tests `flags & (flag | slow_bit)`, so
/// either bit alone satisfies it.
fn ext_slow(flags: c_int, have: bool, flag: c_int, slow_bit: c_int) -> bool {
    have && flags & (flag | slow_bit) != 0
}

/// `CPUEXT_SUFFIX_SLOW2`: the feature flag is set and either the slow base or
/// its slow bit is set (`AVX | AVXSLOW` for the FMA3 and AVX2 variants).
fn ext_slow2(flags: c_int, have: bool, flag: c_int, slow_base: c_int, slow_bit: c_int) -> bool {
    have && flags & flag != 0 && flags & (slow_base | slow_bit) != 0
}

// Every predicate of `libavutil/x86/cpu.h`, in header order. Each generated
// function's doc comment names the original macro, so the two can be compared
// line by line.
macro_rules! cpu_ext_predicates {
    ($($name:ident = $macro_name:literal, $rule:ident($have:ident $(, $flag:path)+);)*) => {
        $(
            #[doc = concat!("`", $macro_name, "(flags)` from `libavutil/x86/cpu.h`.")]
            #[must_use]
            pub fn $name(flags: c_int) -> bool {
                $rule(flags, have::$have $(, $flag)+)
            }
        )*
    };
}

cpu_ext_predicates! {
    // X86_*: gated by HAVE_<feature>.
    x86_mmx = "X86_MMX", ext(HAVE_MMX, AV_CPU_FLAG_MMX);
    x86_mmxext = "X86_MMXEXT", ext(HAVE_MMXEXT, AV_CPU_FLAG_MMXEXT);
    x86_sse = "X86_SSE", ext(HAVE_SSE, AV_CPU_FLAG_SSE);
    x86_sse2 = "X86_SSE2", ext(HAVE_SSE2, AV_CPU_FLAG_SSE2);
    x86_sse2_fast = "X86_SSE2_FAST", ext_fast(HAVE_SSE2, AV_CPU_FLAG_SSE2, AV_CPU_FLAG_SSE2SLOW);
    x86_sse2_slow = "X86_SSE2_SLOW", ext_slow(HAVE_SSE2, AV_CPU_FLAG_SSE2, AV_CPU_FLAG_SSE2SLOW);
    x86_sse3 = "X86_SSE3", ext(HAVE_SSE3, AV_CPU_FLAG_SSE3);
    x86_sse3_fast = "X86_SSE3_FAST", ext_fast(HAVE_SSE3, AV_CPU_FLAG_SSE3, AV_CPU_FLAG_SSE3SLOW);
    x86_sse3_slow = "X86_SSE3_SLOW", ext_slow(HAVE_SSE3, AV_CPU_FLAG_SSE3, AV_CPU_FLAG_SSE3SLOW);
    x86_ssse3 = "X86_SSSE3", ext(HAVE_SSSE3, AV_CPU_FLAG_SSSE3);
    x86_ssse3_fast = "X86_SSSE3_FAST", ext_fast(HAVE_SSSE3, AV_CPU_FLAG_SSSE3, AV_CPU_FLAG_SSSE3SLOW);
    x86_ssse3_slow = "X86_SSSE3_SLOW", ext_slow(HAVE_SSSE3, AV_CPU_FLAG_SSSE3, AV_CPU_FLAG_SSSE3SLOW);
    x86_sse4 = "X86_SSE4", ext(HAVE_SSE4, AV_CPU_FLAG_SSE4);
    x86_sse42 = "X86_SSE42", ext(HAVE_SSE42, AV_CPU_FLAG_SSE42);
    x86_avx = "X86_AVX", ext(HAVE_AVX, AV_CPU_FLAG_AVX);
    x86_avx_fast = "X86_AVX_FAST", ext_fast(HAVE_AVX, AV_CPU_FLAG_AVX, AV_CPU_FLAG_AVXSLOW);
    x86_avx_slow = "X86_AVX_SLOW", ext_slow(HAVE_AVX, AV_CPU_FLAG_AVX, AV_CPU_FLAG_AVXSLOW);
    x86_xop = "X86_XOP", ext(HAVE_XOP, AV_CPU_FLAG_XOP);
    x86_fma3 = "X86_FMA3", ext(HAVE_FMA3, AV_CPU_FLAG_FMA3);
    x86_fma4 = "X86_FMA4", ext(HAVE_FMA4, AV_CPU_FLAG_FMA4);
    x86_avx2 = "X86_AVX2", ext(HAVE_AVX2, AV_CPU_FLAG_AVX2);
    x86_aesni = "X86_AESNI", ext(HAVE_AESNI, AV_CPU_FLAG_AESNI);
    x86_clmul = "X86_CLMUL", ext(HAVE_CLMUL, AV_CPU_FLAG_CLMUL);
    x86_avx512 = "X86_AVX512", ext(HAVE_AVX512, AV_CPU_FLAG_AVX512);
    x86_avxvnni = "X86_AVXVNNI", ext(HAVE_AVXVNNI, AV_CPU_FLAG_AVXVNNI);

    // EXTERNAL_*: gated by HAVE_<feature>_EXTERNAL; the FMA3/AVX2 FAST and
    // SLOW variants compare against AVX/AVXSLOW, not AVX2SLOW (which does not
    // exist).
    external_mmx = "EXTERNAL_MMX", ext(HAVE_MMX_EXTERNAL, AV_CPU_FLAG_MMX);
    external_mmxext = "EXTERNAL_MMXEXT", ext(HAVE_MMXEXT_EXTERNAL, AV_CPU_FLAG_MMXEXT);
    external_sse = "EXTERNAL_SSE", ext(HAVE_SSE_EXTERNAL, AV_CPU_FLAG_SSE);
    external_sse2 = "EXTERNAL_SSE2", ext(HAVE_SSE2_EXTERNAL, AV_CPU_FLAG_SSE2);
    external_sse2_fast = "EXTERNAL_SSE2_FAST", ext_fast(HAVE_SSE2_EXTERNAL, AV_CPU_FLAG_SSE2, AV_CPU_FLAG_SSE2SLOW);
    external_sse2_slow = "EXTERNAL_SSE2_SLOW", ext_slow(HAVE_SSE2_EXTERNAL, AV_CPU_FLAG_SSE2, AV_CPU_FLAG_SSE2SLOW);
    external_sse3 = "EXTERNAL_SSE3", ext(HAVE_SSE3_EXTERNAL, AV_CPU_FLAG_SSE3);
    external_sse3_fast = "EXTERNAL_SSE3_FAST", ext_fast(HAVE_SSE3_EXTERNAL, AV_CPU_FLAG_SSE3, AV_CPU_FLAG_SSE3SLOW);
    external_sse3_slow = "EXTERNAL_SSE3_SLOW", ext_slow(HAVE_SSE3_EXTERNAL, AV_CPU_FLAG_SSE3, AV_CPU_FLAG_SSE3SLOW);
    external_ssse3 = "EXTERNAL_SSSE3", ext(HAVE_SSSE3_EXTERNAL, AV_CPU_FLAG_SSSE3);
    external_ssse3_fast = "EXTERNAL_SSSE3_FAST", ext_fast(HAVE_SSSE3_EXTERNAL, AV_CPU_FLAG_SSSE3, AV_CPU_FLAG_SSSE3SLOW);
    external_ssse3_slow = "EXTERNAL_SSSE3_SLOW", ext_slow(HAVE_SSSE3_EXTERNAL, AV_CPU_FLAG_SSSE3, AV_CPU_FLAG_SSSE3SLOW);
    external_sse4 = "EXTERNAL_SSE4", ext(HAVE_SSE4_EXTERNAL, AV_CPU_FLAG_SSE4);
    external_sse42 = "EXTERNAL_SSE42", ext(HAVE_SSE42_EXTERNAL, AV_CPU_FLAG_SSE42);
    external_avx = "EXTERNAL_AVX", ext(HAVE_AVX_EXTERNAL, AV_CPU_FLAG_AVX);
    external_avx_fast = "EXTERNAL_AVX_FAST", ext_fast(HAVE_AVX_EXTERNAL, AV_CPU_FLAG_AVX, AV_CPU_FLAG_AVXSLOW);
    external_avx_slow = "EXTERNAL_AVX_SLOW", ext_slow(HAVE_AVX_EXTERNAL, AV_CPU_FLAG_AVX, AV_CPU_FLAG_AVXSLOW);
    external_xop = "EXTERNAL_XOP", ext(HAVE_XOP_EXTERNAL, AV_CPU_FLAG_XOP);
    external_fma3 = "EXTERNAL_FMA3", ext(HAVE_FMA3_EXTERNAL, AV_CPU_FLAG_FMA3);
    external_fma3_fast = "EXTERNAL_FMA3_FAST", ext_fast(HAVE_FMA3_EXTERNAL, AV_CPU_FLAG_FMA3, AV_CPU_FLAG_AVXSLOW);
    external_fma3_slow = "EXTERNAL_FMA3_SLOW", ext_slow2(HAVE_FMA3_EXTERNAL, AV_CPU_FLAG_FMA3, AV_CPU_FLAG_AVX, AV_CPU_FLAG_AVXSLOW);
    external_fma4 = "EXTERNAL_FMA4", ext(HAVE_FMA4_EXTERNAL, AV_CPU_FLAG_FMA4);
    external_avx2 = "EXTERNAL_AVX2", ext(HAVE_AVX2_EXTERNAL, AV_CPU_FLAG_AVX2);
    external_avx2_fast = "EXTERNAL_AVX2_FAST", ext_fast(HAVE_AVX2_EXTERNAL, AV_CPU_FLAG_AVX2, AV_CPU_FLAG_AVXSLOW);
    external_avx2_slow = "EXTERNAL_AVX2_SLOW", ext_slow2(HAVE_AVX2_EXTERNAL, AV_CPU_FLAG_AVX2, AV_CPU_FLAG_AVX, AV_CPU_FLAG_AVXSLOW);
    external_aesni = "EXTERNAL_AESNI", ext(HAVE_AESNI_EXTERNAL, AV_CPU_FLAG_AESNI);
    external_clmul = "EXTERNAL_CLMUL", ext(HAVE_CLMUL_EXTERNAL, AV_CPU_FLAG_CLMUL);
    external_avx512 = "EXTERNAL_AVX512", ext(HAVE_AVX512_EXTERNAL, AV_CPU_FLAG_AVX512);
    external_avx512icl = "EXTERNAL_AVX512ICL", ext(HAVE_AVX512ICL_EXTERNAL, AV_CPU_FLAG_AVX512ICL);
    external_avxvnni = "EXTERNAL_AVXVNNI", ext(HAVE_AVXVNNI_EXTERNAL, AV_CPU_FLAG_AVXVNNI);

    // INLINE_*: gated by HAVE_<feature>_INLINE.
    inline_mmx = "INLINE_MMX", ext(HAVE_MMX_INLINE, AV_CPU_FLAG_MMX);
    inline_mmxext = "INLINE_MMXEXT", ext(HAVE_MMXEXT_INLINE, AV_CPU_FLAG_MMXEXT);
    inline_sse = "INLINE_SSE", ext(HAVE_SSE_INLINE, AV_CPU_FLAG_SSE);
    inline_sse2 = "INLINE_SSE2", ext(HAVE_SSE2_INLINE, AV_CPU_FLAG_SSE2);
    inline_sse2_fast = "INLINE_SSE2_FAST", ext_fast(HAVE_SSE2_INLINE, AV_CPU_FLAG_SSE2, AV_CPU_FLAG_SSE2SLOW);
    inline_sse2_slow = "INLINE_SSE2_SLOW", ext_slow(HAVE_SSE2_INLINE, AV_CPU_FLAG_SSE2, AV_CPU_FLAG_SSE2SLOW);
    inline_sse3 = "INLINE_SSE3", ext(HAVE_SSE3_INLINE, AV_CPU_FLAG_SSE3);
    inline_sse3_fast = "INLINE_SSE3_FAST", ext_fast(HAVE_SSE3_INLINE, AV_CPU_FLAG_SSE3, AV_CPU_FLAG_SSE3SLOW);
    inline_sse3_slow = "INLINE_SSE3_SLOW", ext_slow(HAVE_SSE3_INLINE, AV_CPU_FLAG_SSE3, AV_CPU_FLAG_SSE3SLOW);
    inline_ssse3 = "INLINE_SSSE3", ext(HAVE_SSSE3_INLINE, AV_CPU_FLAG_SSSE3);
    inline_ssse3_fast = "INLINE_SSSE3_FAST", ext_fast(HAVE_SSSE3_INLINE, AV_CPU_FLAG_SSSE3, AV_CPU_FLAG_SSSE3SLOW);
    inline_ssse3_slow = "INLINE_SSSE3_SLOW", ext_slow(HAVE_SSSE3_INLINE, AV_CPU_FLAG_SSSE3, AV_CPU_FLAG_SSSE3SLOW);
    inline_sse4 = "INLINE_SSE4", ext(HAVE_SSE4_INLINE, AV_CPU_FLAG_SSE4);
    inline_sse42 = "INLINE_SSE42", ext(HAVE_SSE42_INLINE, AV_CPU_FLAG_SSE42);
    inline_avx = "INLINE_AVX", ext(HAVE_AVX_INLINE, AV_CPU_FLAG_AVX);
    inline_avx_fast = "INLINE_AVX_FAST", ext_fast(HAVE_AVX_INLINE, AV_CPU_FLAG_AVX, AV_CPU_FLAG_AVXSLOW);
    inline_avx_slow = "INLINE_AVX_SLOW", ext_slow(HAVE_AVX_INLINE, AV_CPU_FLAG_AVX, AV_CPU_FLAG_AVXSLOW);
    inline_xop = "INLINE_XOP", ext(HAVE_XOP_INLINE, AV_CPU_FLAG_XOP);
    inline_fma3 = "INLINE_FMA3", ext(HAVE_FMA3_INLINE, AV_CPU_FLAG_FMA3);
    inline_fma4 = "INLINE_FMA4", ext(HAVE_FMA4_INLINE, AV_CPU_FLAG_FMA4);
    inline_avx2 = "INLINE_AVX2", ext(HAVE_AVX2_INLINE, AV_CPU_FLAG_AVX2);
    inline_aesni = "INLINE_AESNI", ext(HAVE_AESNI_INLINE, AV_CPU_FLAG_AESNI);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detection_is_deterministic_and_has_the_baseline_features() {
        let first = get_cpu_flags_x86();
        assert_eq!(first, get_cpu_flags_x86());
        assert!(
            first & AV_CPU_FLAG_SSE2 != 0,
            "x86_64 always has SSE2: {first:#x}"
        );
    }

    const INTEL: &[u8; 12] = b"GenuineIntel";
    const AMD: &[u8; 12] = b"AuthenticAMD";
    const OTHER: &[u8; 12] = b"CentaurHauls";

    #[test]
    fn amd_rules_follow_the_family_and_the_extended_leaf() {
        // SSE4a (extended leaf 1, ECX bit 6) keeps SSE2 fast on AMD.
        let sse2 = AV_CPU_FLAG_SSE2;
        assert_eq!(apply_vendor_rules(sse2, AMD, 6, 0, Some(0x40)), sse2);
        assert_eq!(
            apply_vendor_rules(sse2, AMD, 6, 0, Some(0)),
            sse2 | AV_CPU_FLAG_SSE2SLOW
        );
        // Without the extended leaf the original skips the whole AMD block.
        assert_eq!(apply_vendor_rules(sse2, AMD, 0x15, 0, None), sse2);

        // Bulldozer (0x15) and Jaguar (0x16) lack 256-bit execution units.
        for family in [0x15, 0x16] {
            assert_eq!(
                apply_vendor_rules(AV_CPU_FLAG_AVX, AMD, family, 0, Some(0)),
                AV_CPU_FLAG_AVX | AV_CPU_FLAG_AVXSLOW
            );
        }
        assert_eq!(
            apply_vendor_rules(AV_CPU_FLAG_AVX, AMD, 0x17, 0, Some(0)),
            AV_CPU_FLAG_AVX
        );
        // AVXSLOW needs AVX.
        assert_eq!(apply_vendor_rules(0, AMD, 0x15, 0, Some(0)), 0);

        // Zen 3 and earlier (family <= 0x19) have slow gathers.
        for family in [0x17, 0x19] {
            assert_eq!(
                apply_vendor_rules(AV_CPU_FLAG_AVX2, AMD, family, 0, Some(0)),
                AV_CPU_FLAG_AVX2 | AV_CPU_FLAG_SLOW_GATHER
            );
        }
        assert_eq!(
            apply_vendor_rules(AV_CPU_FLAG_AVX2, AMD, 0x1A, 0, Some(0)),
            AV_CPU_FLAG_AVX2
        );
        // SLOW_GATHER needs AVX2.
        assert_eq!(apply_vendor_rules(0, AMD, 0x19, 0, Some(0)), 0);
    }

    #[test]
    fn intel_rules_follow_the_model_table() {
        let (sse2, sse3) = (AV_CPU_FLAG_SSE2, AV_CPU_FLAG_SSE3);

        // Banias (9), Dothan (13) and Yonah (14): SSE2/SSE3 become slow.
        for model in [9, 13, 14] {
            assert_eq!(
                apply_vendor_rules(sse2 | sse3, INTEL, 6, model, None),
                AV_CPU_FLAG_SSE2SLOW | AV_CPU_FLAG_SSE3SLOW
            );
        }
        // Only the bits that are present are rewritten.
        assert_eq!(
            apply_vendor_rules(sse2, INTEL, 6, 9, None),
            AV_CPU_FLAG_SSE2SLOW
        );
        assert_eq!(
            apply_vendor_rules(sse3, INTEL, 6, 14, None),
            AV_CPU_FLAG_SSE3SLOW
        );
        // The rule is limited to family 6 and models 9, 13 and 14.
        assert_eq!(
            apply_vendor_rules(sse2 | sse3, INTEL, 6, 15, None),
            sse2 | sse3
        );
        assert_eq!(
            apply_vendor_rules(sse2 | sse3, INTEL, 5, 9, None),
            sse2 | sse3
        );

        // Atom is family 6 model 28.
        assert_eq!(
            apply_vendor_rules(sse2, INTEL, 6, 28, None),
            sse2 | AV_CPU_FLAG_ATOM
        );
        assert_eq!(apply_vendor_rules(sse2, INTEL, 6, 27, None), sse2);

        // Conroe's slow shuffle unit: SSSE3 without SSE4 below model 23.
        let ssse3 = AV_CPU_FLAG_SSSE3;
        assert_eq!(
            apply_vendor_rules(ssse3, INTEL, 6, 15, None),
            ssse3 | AV_CPU_FLAG_SSSE3SLOW
        );
        assert_eq!(apply_vendor_rules(ssse3, INTEL, 6, 23, None), ssse3);
        assert_eq!(
            apply_vendor_rules(ssse3 | AV_CPU_FLAG_SSE4, INTEL, 6, 15, None),
            ssse3 | AV_CPU_FLAG_SSE4
        );
        assert_eq!(apply_vendor_rules(ssse3, INTEL, 15, 15, None), ssse3);

        // Slow gather up to Ice Lake (model 142); 143 is the boundary.
        assert_eq!(
            apply_vendor_rules(AV_CPU_FLAG_AVX2, INTEL, 6, 142, None),
            AV_CPU_FLAG_AVX2 | AV_CPU_FLAG_SLOW_GATHER
        );
        assert_eq!(
            apply_vendor_rules(AV_CPU_FLAG_AVX2, INTEL, 6, 143, None),
            AV_CPU_FLAG_AVX2
        );
        assert_eq!(
            apply_vendor_rules(AV_CPU_FLAG_AVX2, INTEL, 15, 142, None),
            AV_CPU_FLAG_AVX2
        );
        assert_eq!(apply_vendor_rules(0, INTEL, 6, 142, None), 0);
    }

    #[test]
    fn other_vendors_get_no_vendor_rules() {
        let flags = AV_CPU_FLAG_SSE2 | AV_CPU_FLAG_AVX | AV_CPU_FLAG_AVX2;
        assert_eq!(apply_vendor_rules(flags, OTHER, 6, 9, Some(0)), flags);
        assert_eq!(apply_vendor_rules(flags, OTHER, 0x15, 0, Some(0)), flags);
        // The Intel table does not run for an AMD vendor string.
        assert_eq!(
            apply_vendor_rules(AV_CPU_FLAG_SSE2, AMD, 6, 9, Some(0x40)),
            AV_CPU_FLAG_SSE2
        );
    }

    #[test]
    fn cpu_ext_rules_keep_the_original_truth_tables() {
        // CPUEXT_SUFFIX_SLOW tests `flags & (flag | flagSLOW)`: either bit.
        let (sse2, sse2_slow) = (AV_CPU_FLAG_SSE2, AV_CPU_FLAG_SSE2SLOW);
        assert!(ext_slow(sse2, true, sse2, sse2_slow));
        assert!(ext_slow(sse2_slow, true, sse2, sse2_slow));
        assert!(!ext_slow(0, true, sse2, sse2_slow));
        // A disabled HAVE_* gate suppresses the predicate entirely.
        assert!(!ext(sse2, false, sse2));
        assert!(!ext_slow(sse2, false, sse2, sse2_slow));
        // FAST needs the flag and rejects the SLOW bit.
        assert!(ext_fast(sse2, true, sse2, sse2_slow));
        assert!(!ext_fast(sse2 | sse2_slow, true, sse2, sse2_slow));
        assert!(!ext_fast(0, true, sse2, sse2_slow));
        // SLOW2 (FMA3/AVX2) accepts AVX or AVXSLOW but needs the feature bit.
        let (fma3, avx, avx_slow) = (AV_CPU_FLAG_FMA3, AV_CPU_FLAG_AVX, AV_CPU_FLAG_AVXSLOW);
        assert!(ext_slow2(fma3 | avx, true, fma3, avx, avx_slow));
        assert!(ext_slow2(fma3 | avx_slow, true, fma3, avx, avx_slow));
        assert!(!ext_slow2(fma3, true, fma3, avx, avx_slow));
        assert!(!ext_slow2(avx | avx_slow, true, fma3, avx, avx_slow));
    }

    #[test]
    fn vendor_string_is_the_cpuid_leaf() {
        let leaf0 = cpuid_raw(0, 0);
        let vendor = vendor_string(leaf0);

        assert_eq!(&vendor[..4], &leaf0.ebx.to_le_bytes());
        assert_eq!(&vendor[4..8], &leaf0.edx.to_le_bytes());
        assert_eq!(&vendor[8..], &leaf0.ecx.to_le_bytes());
    }
}
