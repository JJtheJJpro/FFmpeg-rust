//! Bindings to the retained x86 assembly under `rust/asm/libavutil/x86/`.
//!
//! The build script assembles those sources unchanged and links them in; this
//! module declares the symbols and adds the safe wrappers the Rust port calls.
//!
//! The module exists on x86 targets. Targets whose nasm format has a selection
//! file also get the assembly bindings and the x86 CPU/initializer modules,
//! which the build script reports as `cfg(ffmpeg_rust_asm)`. See "Assembly and
//! ISA-specific code policy" in `RUST.md`.

/// x86 CPU feature detection.
pub mod cpu;

#[cfg(ffmpeg_rust_asm)]
pub mod lls_init;
#[cfg(ffmpeg_rust_asm)]
pub use lls_init::init_lls;

/// Registers returned by [`cpuid`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CpuidRegisters {
    pub eax: u32,
    pub ebx: u32,
    pub ecx: u32,
    pub edx: u32,
}

#[cfg(ffmpeg_rust_asm)]
use core::ffi::c_int;

#[cfg(ffmpeg_rust_asm)]
unsafe extern "C" {
    fn ff_cpu_cpuid(
        index: c_int,
        subleaf: c_int,
        eax: *mut c_int,
        ebx: *mut c_int,
        ecx: *mut c_int,
        edx: *mut c_int,
    );
    fn ff_cpu_xgetbv(op: c_int, eax: *mut c_int, edx: *mut c_int);
    pub(crate) fn ff_update_lls_sse2(model: *mut crate::lls::LlsModel, var: *const f64);
    pub(crate) fn ff_evaluate_lls_sse2(
        model: *mut crate::lls::LlsModel,
        var: *const f64,
        order: c_int,
    ) -> f64;
    pub(crate) fn ff_update_lls_avx(model: *mut crate::lls::LlsModel, var: *const f64);
    pub(crate) fn ff_update_lls_fma3(model: *mut crate::lls::LlsModel, var: *const f64);
}

/// `ff_cpu_cpuid`: the CPUID leaf and subleaf requested.
#[cfg(ffmpeg_rust_asm)]
#[must_use]
pub fn cpuid(leaf: u32, subleaf: u32) -> CpuidRegisters {
    let mut eax: c_int = 0;
    let mut ebx: c_int = 0;
    let mut ecx: c_int = 0;
    let mut edx: c_int = 0;
    // SAFETY: CPUID exists on every x86_64 CPU and the pointers are valid.
    unsafe {
        ff_cpu_cpuid(
            leaf as c_int,
            subleaf as c_int,
            &mut eax,
            &mut ebx,
            &mut ecx,
            &mut edx,
        );
    }
    CpuidRegisters {
        eax: eax as u32,
        ebx: ebx as u32,
        ecx: ecx as u32,
        edx: edx as u32,
    }
}

/// `ff_cpu_xgetbv`: read the extended control register selected by `op`.
///
/// # Safety
///
/// `op` must name an XCR the CPU supports, and the caller must have checked
/// OSXSAVE first; otherwise the instruction faults.
#[cfg(ffmpeg_rust_asm)]
#[must_use]
pub unsafe fn xgetbv(op: u32) -> (u32, u32) {
    let mut eax: c_int = 0;
    let mut edx: c_int = 0;
    // SAFETY: the caller guarantees the XCR is valid.
    unsafe {
        ff_cpu_xgetbv(op as c_int, &mut eax, &mut edx);
    }
    (eax as u32, edx as u32)
}
