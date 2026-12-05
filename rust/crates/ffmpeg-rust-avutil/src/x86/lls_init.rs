//! x86 initializer for the linear least squares model.
//!
//! Rust counterpart of `libavutil/x86/lls_init.c`.

use core::ffi::c_int;

use super::cpu::{external_avx_fast, external_fma3_fast, external_sse2};
use super::{ff_evaluate_lls_sse2, ff_update_lls_avx, ff_update_lls_fma3, ff_update_lls_sse2};
use crate::cpu::get_cpu_flags;
use crate::lls::{EvaluateLls, LlsModel, UpdateLls};

/// The kernels `ff_init_lls_x86()` chooses for `flags`.
///
/// The decisions go through the same `EXTERNAL_*` predicates as the original,
/// which include the configure-time gates: `EXTERNAL_SSE2()` needs the SSE2
/// bit, while `EXTERNAL_AVX_FAST()` and `EXTERNAL_FMA3_FAST()` also reject a
/// slow AVX implementation. Later tiers override earlier ones, and the
/// evaluate kernel is only worth the SSE2 dispatch when there are at least
/// four independent variables, exactly as in the original.
fn select(flags: c_int, indep_count: c_int) -> (Option<UpdateLls>, Option<EvaluateLls>) {
    let mut update: Option<UpdateLls> = None;
    let mut evaluate: Option<EvaluateLls> = None;

    if external_sse2(flags) {
        update = Some(ff_update_lls_sse2);
        if indep_count >= 4 {
            evaluate = Some(ff_evaluate_lls_sse2);
        }
    }
    if external_avx_fast(flags) {
        update = Some(ff_update_lls_avx);
    }
    if external_fma3_fast(flags) {
        update = Some(ff_update_lls_fma3);
    }

    (update, evaluate)
}

/// `ff_init_lls_x86()`: install the assembled kernels this CPU can run.
///
/// Kernels that are not selected are left alone, so the scalar defaults
/// `avpriv_init_lls()` installed stay in place.
pub fn init_lls(m: &mut LlsModel) {
    let (update, evaluate) = select(get_cpu_flags(), m.indep_count);

    if let Some(update) = update {
        m.update_lls = Some(update);
    }
    if let Some(evaluate) = evaluate {
        m.evaluate_lls = Some(evaluate);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cpu::{
        AV_CPU_FLAG_AVX, AV_CPU_FLAG_AVXSLOW, AV_CPU_FLAG_FMA3, AV_CPU_FLAG_SSE2, TEST_LOCK,
    };

    /// Function pointers have no `Debug`, so comparisons use their addresses.
    fn update_addr(kernel: Option<UpdateLls>) -> usize {
        kernel.map_or(0, |kernel| kernel as usize)
    }

    fn evaluate_addr(kernel: Option<EvaluateLls>) -> usize {
        kernel.map_or(0, |kernel| kernel as usize)
    }

    #[test]
    fn selection_follows_the_cpu_flags() {
        let cases: [(c_int, c_int, Option<UpdateLls>, Option<EvaluateLls>); 9] = [
            (0, 8, None, None),
            (
                AV_CPU_FLAG_SSE2,
                8,
                Some(ff_update_lls_sse2),
                Some(ff_evaluate_lls_sse2),
            ),
            // The evaluate kernel needs at least four independent variables.
            (AV_CPU_FLAG_SSE2, 3, Some(ff_update_lls_sse2), None),
            // AVX replaces the update kernel but keeps the SSE2 evaluate kernel.
            (
                AV_CPU_FLAG_SSE2 | AV_CPU_FLAG_AVX,
                8,
                Some(ff_update_lls_avx),
                Some(ff_evaluate_lls_sse2),
            ),
            // AVXSLOW keeps the SSE2 update kernel.
            (
                AV_CPU_FLAG_SSE2 | AV_CPU_FLAG_AVX | AV_CPU_FLAG_AVXSLOW,
                8,
                Some(ff_update_lls_sse2),
                Some(ff_evaluate_lls_sse2),
            ),
            // FMA3 wins last, with or without the AVX bit.
            (
                AV_CPU_FLAG_SSE2 | AV_CPU_FLAG_AVX | AV_CPU_FLAG_FMA3,
                8,
                Some(ff_update_lls_fma3),
                Some(ff_evaluate_lls_sse2),
            ),
            (
                AV_CPU_FLAG_SSE2 | AV_CPU_FLAG_FMA3,
                8,
                Some(ff_update_lls_fma3),
                Some(ff_evaluate_lls_sse2),
            ),
            // FMA3 without SSE2 still selects the FMA3 update kernel and no
            // evaluate kernel.
            (AV_CPU_FLAG_FMA3, 8, Some(ff_update_lls_fma3), None),
            (
                AV_CPU_FLAG_SSE2 | AV_CPU_FLAG_AVX | AV_CPU_FLAG_FMA3 | AV_CPU_FLAG_AVXSLOW,
                8,
                Some(ff_update_lls_sse2),
                Some(ff_evaluate_lls_sse2),
            ),
        ];

        for (flags, indep_count, update, evaluate) in cases {
            let (got_update, got_evaluate) = select(flags, indep_count);
            assert_eq!(
                update_addr(got_update),
                update_addr(update),
                "flags {flags:#x}, indep_count {indep_count}: update kernel"
            );
            assert_eq!(
                evaluate_addr(got_evaluate),
                evaluate_addr(evaluate),
                "flags {flags:#x}, indep_count {indep_count}: evaluate kernel"
            );
        }
    }

    #[test]
    fn init_installs_exactly_the_selected_kernels() {
        let _guard = TEST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());

        let mut model = LlsModel::zeroed();
        model.indep_count = 4;
        init_lls(&mut model);

        let (update, evaluate) = select(get_cpu_flags(), 4);
        assert_eq!(update_addr(model.update_lls), update_addr(update));
        assert_eq!(evaluate_addr(model.evaluate_lls), evaluate_addr(evaluate));
    }
}
