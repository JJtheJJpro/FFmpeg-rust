//! Differential smoke tests for the retained libavutil x86 assembly.
//!
//! Each test compares an assembled function against an independent reference:
//! the Rust standard library's CPUID, the scalar C loops from `libavutil/lls.c`,
//! a plain Rust dot product, or the kernels `avpriv_init_lls()` selects. They
//! prove the assembly is linked and correct, not merely assembled.

#![cfg(ffmpeg_rust_asm)]

use ffmpeg_rust_avutil::cpu::{
    AV_CPU_FLAG_AVX, AV_CPU_FLAG_FMA3, AV_CPU_FLAG_SSE2, force_cpu_flags,
};
use ffmpeg_rust_avutil::lls::{self, LlsModel, MAX_VARS_ALIGN};
use ffmpeg_rust_avutil::x86;

// The retained kernels this test drives directly. The library installs these
// same symbols through `lls::init_lls()`, so the test declares them itself
// instead of widening the library's public API for it.
unsafe extern "C" {
    fn ff_emms_asm();
    fn ff_update_lls_sse2(model: *mut LlsModel, var: *const f64);
    fn ff_evaluate_lls_sse2(model: *mut LlsModel, var: *const f64, order: i32) -> f64;
}

#[test]
fn cpuid_leaf_zero_matches_std() {
    let assembled = x86::cpuid(0, 0);
    let reference = core::arch::x86_64::__cpuid_count(0, 0);

    assert_eq!(assembled.eax, reference.eax, "highest basic leaf");
    assert_eq!(assembled.ebx, reference.ebx, "vendor string, part 1");
    assert_eq!(assembled.ecx, reference.ecx, "vendor string, part 3");
    assert_eq!(assembled.edx, reference.edx, "vendor string, part 2");
}

#[test]
fn cpuid_extended_leaf_matches_std() {
    let assembled = x86::cpuid(0x8000_0000, 0);
    let reference = core::arch::x86_64::__cpuid_count(0x8000_0000, 0);

    assert_eq!(assembled.eax, reference.eax, "highest extended leaf");
}

#[test]
fn emms_runs() {
    // SAFETY: `emms` exists on every x86_64 CPU and touches no memory.
    unsafe { ff_emms_asm() };
}

/// 32-byte aligned sample buffer, as `libavutil/lls.h` requires.
#[repr(align(32))]
struct AlignedDoubles([f64; MAX_VARS_ALIGN]);

#[test]
fn update_lls_sse2_matches_scalar_reference() {
    // libavutil/lls.c: update_lls()
    const INDEP_COUNT: usize = 4;
    let mut model = LlsModel::zeroed();
    model.indep_count = INDEP_COUNT as i32;
    let mut var = AlignedDoubles([0.0; MAX_VARS_ALIGN]);
    for (i, value) in var.0[..=INDEP_COUNT].iter_mut().enumerate() {
        *value = (i as f64) * 1.5 - 2.0;
    }

    // SAFETY: the model is live, the buffer is 32-byte aligned and holds
    // indep_count + 1 initialized values.
    unsafe {
        ff_update_lls_sse2(&mut model, var.0.as_ptr());
    }

    // libavutil/lls.c fills the upper triangle (i <= j), which is the region
    // avpriv_solve_lls reads. The SSE2 kernel works in 4x4 blocks and also
    // touches some lower-triangle entries, so only the upper triangle is
    // compared here.
    for i in 0..=INDEP_COUNT {
        for j in i..=INDEP_COUNT {
            let expected = var.0[i] * var.0[j];
            assert_eq!(
                model.covariance[i][j], expected,
                "covariance[{i}][{j}] must be var[{i}] * var[{j}]"
            );
        }
    }
}

#[test]
fn evaluate_lls_sse2_matches_dot_product() {
    const ORDER: usize = 4;
    let mut model = LlsModel::zeroed();
    model.indep_count = ORDER as i32;
    for (i, value) in model.coeff[ORDER][..=ORDER].iter_mut().enumerate() {
        *value = i as f64 + 0.5;
    }
    let mut var = AlignedDoubles([0.0; MAX_VARS_ALIGN]);
    for (i, value) in var.0[..=ORDER].iter_mut().enumerate() {
        *value = 2.0 - i as f64;
    }

    let expected: f64 = (0..=ORDER).map(|i| model.coeff[ORDER][i] * var.0[i]).sum();

    // SAFETY: the model is live, var holds order + 1 values, order < MAX_VARS.
    let actual = unsafe { ff_evaluate_lls_sse2(&mut model, var.0.as_ptr(), ORDER as i32) };

    assert_eq!(actual, expected);
}

#[test]
fn init_selects_the_kernels_the_flags_ask_for() {
    // Forcing flags selects kernels but does not make the CPU able to run them,
    // so only the tiers this host actually supports are exercised.
    let mut masks = vec![AV_CPU_FLAG_SSE2];
    if std::arch::is_x86_feature_detected!("avx") {
        masks.push(AV_CPU_FLAG_SSE2 | AV_CPU_FLAG_AVX);
    }
    if std::arch::is_x86_feature_detected!("fma") {
        masks.push(AV_CPU_FLAG_SSE2 | AV_CPU_FLAG_AVX | AV_CPU_FLAG_FMA3);
    }

    for flags in masks {
        force_cpu_flags(flags);

        // Dyadic values keep every product and every partial sum exactly
        // representable, so the blocked, FMA and scalar kernels agree bit for
        // bit and `assert_eq` is meaningful.
        let mut model = LlsModel::zeroed();
        lls::init_lls(&mut model, 4);
        let update = model.update_lls.expect("SSE2 installs update_lls");
        let evaluate = model.evaluate_lls.expect("SSE2 installs evaluate_lls");

        let mut var = AlignedDoubles([0.0; MAX_VARS_ALIGN]);
        for (i, value) in var.0[..=4].iter_mut().enumerate() {
            *value = (i as f64) * 0.5 - 1.0;
        }

        // SAFETY: the model is live and the buffer is aligned and initialized.
        unsafe { update(&mut model, var.0.as_ptr()) };

        for i in 0..=4 {
            for j in i..=4 {
                assert_eq!(
                    model.covariance[i][j],
                    var.0[i] * var.0[j],
                    "flags {flags:#x}: covariance[{i}][{j}]"
                );
            }
        }

        for (i, value) in model.coeff[4][..=4].iter_mut().enumerate() {
            *value = 1.0 + i as f64 * 0.25;
        }
        let expected: f64 = (0..=4).map(|i| model.coeff[4][i] * var.0[i]).sum();

        // SAFETY: the model is live, var holds order + 1 values, order < MAX_VARS.
        let actual = unsafe { evaluate(&mut model, var.0.as_ptr(), 4) };

        assert_eq!(actual, expected, "flags {flags:#x}: evaluate_lls");
    }

    force_cpu_flags(-1);
}
