//! Linear least squares model.
//!
//! Rust counterpart of `libavutil/lls.c` and `libavutil/lls.h`.
//!
//! The original files are licensed under the GNU Lesser General Public License;
//! see `libavutil/lls.c` in the original tree for the full notice.

use core::ffi::c_int;

/// Number of independent variables an [`LlsModel`] can hold, `MAX_VARS`.
pub const MAX_VARS: usize = 32;

/// Padded covariance row length, `FFALIGN(MAX_VARS + 1, 4)`.
pub const MAX_VARS_ALIGN: usize = 36;

/// `update_lls` callback: add the outer product of `var` to the covariance.
pub type UpdateLls = unsafe extern "C" fn(*mut LlsModel, *const f64);

/// `evaluate_lls` callback: inner product of `var` and one row of `coeff`.
pub type EvaluateLls = unsafe extern "C" fn(*mut LlsModel, *const f64, c_int) -> f64;

/// Layout counterpart of `LLSModel` in `libavutil/lls.h`.
///
/// The assembly uses the C field layout, so the order, the padded covariance
/// row stride, and the 32-byte alignment are all fixed; the offset assertions
/// below the type check them at compile time. `indep_count` must not exceed
/// [`MAX_VARS`].
#[repr(C, align(32))]
pub struct LlsModel {
    pub covariance: [[f64; MAX_VARS_ALIGN]; MAX_VARS_ALIGN],
    pub coeff: [[f64; MAX_VARS]; MAX_VARS],
    pub variance: [f64; MAX_VARS],
    pub indep_count: c_int,
    pub update_lls: Option<UpdateLls>,
    pub evaluate_lls: Option<EvaluateLls>,
}

impl LlsModel {
    /// An all-zero model, the state `avpriv_init_lls()` starts from.
    #[must_use]
    pub fn zeroed() -> Self {
        Self {
            covariance: [[0.0; MAX_VARS_ALIGN]; MAX_VARS_ALIGN],
            coeff: [[0.0; MAX_VARS]; MAX_VARS],
            variance: [0.0; MAX_VARS],
            indep_count: 0,
            update_lls: None,
            evaluate_lls: None,
        }
    }
}

/// `avpriv_init_lls()`: zero the model, then install the kernels for this CPU.
///
/// The scalar kernels are the ones `libavutil/lls.c` defines; on x86 targets
/// with retained assembly the x86 initializer may replace them.
pub fn init_lls(m: &mut LlsModel, indep_count: c_int) {
    assert!(
        (0..=MAX_VARS as c_int).contains(&indep_count),
        "indep_count must be between 0 and {MAX_VARS}"
    );
    *m = LlsModel::zeroed();
    m.indep_count = indep_count;
    m.update_lls = Some(update_lls_scalar);
    m.evaluate_lls = Some(evaluate_lls_scalar);

    #[cfg(ffmpeg_rust_asm)]
    crate::x86::init_lls(m);
}

/// `avpriv_solve_lls()`: solve the model for orders `min_order..indep_count`.
///
/// The covariance matrix is overwritten with its Cholesky factor, and
/// `coeff` and `variance` receive the least-squares coefficients and residual
/// variances. `threshold` replaces a pivot smaller than itself with 1.0.
///
/// The C version reaches `covariance[1][0]` and `covariance[1][1]` through
/// casts to `MAX_VARS_ALIGN`-wide rows; indexing the array directly below is
/// the same memory without the casts.
pub fn solve_lls(m: &mut LlsModel, threshold: f64, min_order: u16) {
    let Ok(count) = usize::try_from(m.indep_count) else {
        return;
    };
    if count > MAX_VARS {
        return;
    }

    for i in 0..count {
        for j in i..count {
            let mut sum = m.covariance[1 + i][1 + j];

            for k in 0..i {
                sum -= m.covariance[1 + i][k] * m.covariance[1 + j][k];
            }

            if i == j {
                if sum < threshold {
                    sum = 1.0;
                }
                m.covariance[1 + i][i] = sum.sqrt();
            } else {
                m.covariance[1 + j][i] = sum / m.covariance[1 + i][i];
            }
        }
    }

    for i in 0..count {
        let mut sum = m.covariance[0][i + 1];

        for k in 0..i {
            sum -= m.covariance[1 + i][k] * m.coeff[0][k];
        }

        m.coeff[0][i] = sum / m.covariance[1 + i][i];
    }

    for j in (usize::from(min_order)..count).rev() {
        for i in (0..=j).rev() {
            let mut sum = m.coeff[0][i];

            for k in i + 1..=j {
                sum -= m.covariance[1 + k][i] * m.coeff[j][k];
            }

            m.coeff[j][i] = sum / m.covariance[1 + i][i];
        }

        m.variance[j] = m.covariance[0][0];

        for i in 0..=j {
            let mut sum = m.coeff[j][i] * m.covariance[1 + i][1 + i] - 2.0 * m.covariance[0][i + 1];

            for k in 0..i {
                sum += 2.0 * m.coeff[j][k] * m.covariance[1 + k][1 + i];
            }

            m.variance[j] += m.coeff[j][i] * sum;
        }
    }
}

/// `update_lls()`: the portable kernel `avpriv_init_lls()` installs.
///
/// # Safety
///
/// `m` must point to a live model and `var` to at least `indep_count + 1`
/// readable doubles, as `libavutil/lls.h` documents.
unsafe extern "C" fn update_lls_scalar(m: *mut LlsModel, var: *const f64) {
    // SAFETY: the caller guarantees both pointers, per the contract above.
    let m = unsafe { &mut *m };
    let Ok(last) = usize::try_from(m.indep_count) else {
        return;
    };

    // SAFETY: the caller guarantees indep_count + 1 readable doubles.
    let values = unsafe { core::slice::from_raw_parts(var, last + 1) };
    for (i, (row, &vi)) in m.covariance.iter_mut().zip(values).enumerate() {
        for (cell, &vj) in row[i..=last].iter_mut().zip(&values[i..=last]) {
            *cell += vi * vj;
        }
    }
}

/// `evaluate_lls()`: the portable kernel, `ff_scalarproduct_double_c()`.
///
/// # Safety
///
/// `m` must point to a live model, `var` to at least `order + 1` readable
/// doubles, and `order` must be below [`MAX_VARS`].
unsafe extern "C" fn evaluate_lls_scalar(m: *mut LlsModel, var: *const f64, order: c_int) -> f64 {
    // SAFETY: the caller guarantees the model pointer, per the contract above.
    let m = unsafe { &*m };
    let order = order.max(0) as usize;

    // SAFETY: the caller guarantees order + 1 readable doubles.
    let values = unsafe { core::slice::from_raw_parts(var, order + 1) };
    let mut sum = 0.0;
    for (&coeff, &value) in m.coeff[order][..=order].iter().zip(values) {
        sum += coeff * value;
    }
    sum
}

const _: () = {
    // Offsets from `libavutil/lls.h`: the padded covariance, then coeff,
    // variance and the count; the two function pointers follow 4 bytes of
    // padding, and the struct is rounded up to its 32-byte alignment.
    assert!(core::mem::offset_of!(LlsModel, coeff) == MAX_VARS_ALIGN * MAX_VARS_ALIGN * 8);
    assert!(
        core::mem::offset_of!(LlsModel, variance)
            == MAX_VARS_ALIGN * MAX_VARS_ALIGN * 8 + MAX_VARS * MAX_VARS * 8
    );
    assert!(
        core::mem::offset_of!(LlsModel, indep_count)
            == MAX_VARS_ALIGN * MAX_VARS_ALIGN * 8 + MAX_VARS * MAX_VARS * 8 + MAX_VARS * 8
    );
    assert!(core::mem::offset_of!(LlsModel, update_lls) == 18_824);
    assert!(core::mem::size_of::<LlsModel>() == 18_848);
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scalar_update_adds_the_outer_product() {
        let mut model = LlsModel::zeroed();
        model.indep_count = 3;
        let var = [1.0, -2.0, 0.5, 4.0, 0.0];

        // SAFETY: the model is live and var holds indep_count + 1 values.
        unsafe { update_lls_scalar(&mut model, var.as_ptr()) };

        for i in 0..=3 {
            for j in i..=3 {
                assert_eq!(
                    model.covariance[i][j],
                    var[i] * var[j],
                    "covariance[{i}][{j}]"
                );
            }
        }
    }

    #[test]
    fn scalar_evaluate_is_the_dot_product() {
        let mut model = LlsModel::zeroed();
        model.indep_count = 4;
        for (i, value) in model.coeff[2][..=2].iter_mut().enumerate() {
            *value = i as f64 + 0.5;
        }
        let var = [1.5, -0.25, 3.0];

        // SAFETY: order is below MAX_VARS and var holds order + 1 values.
        let got = unsafe { evaluate_lls_scalar(&mut model, var.as_ptr(), 2) };

        let want: f64 = (0..=2).map(|i| model.coeff[2][i] * var[i]).sum();
        assert_eq!(got, want);
    }

    #[test]
    fn init_sets_the_count_and_kernels() {
        let mut model = LlsModel::zeroed();
        init_lls(&mut model, 4);

        assert_eq!(model.indep_count, 4);
        assert!(model.update_lls.is_some());
        assert!(model.evaluate_lls.is_some());
    }

    #[test]
    fn init_rejects_out_of_range_variable_counts() {
        let mut model = LlsModel::zeroed();
        assert!(
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                init_lls(&mut model, -1);
            }))
            .is_err()
        );
        assert!(
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                init_lls(&mut model, 33);
            }))
            .is_err()
        );
    }

    #[test]
    fn solve_fits_an_exact_line() {
        // Order j predicts with the first j + 1 independent variables, so a
        // line fit needs x_0 = 1 as the constant term. y = 1 + 3x then gives
        // coeff[1] = [1, 3] and a zero residual.
        let mut model = LlsModel::zeroed();
        model.indep_count = 2;
        for x in [0.0, 1.0, 2.0, 3.0] {
            let var = [1.0 + 3.0 * x, 1.0, x];
            // SAFETY: the model is live and var holds indep_count + 1 values.
            unsafe { update_lls_scalar(&mut model, var.as_ptr()) };
        }

        solve_lls(&mut model, 0.0, 0);

        assert!((model.coeff[1][0] - 1.0).abs() < 1e-12, "intercept");
        assert!((model.coeff[1][1] - 3.0).abs() < 1e-12, "slope");
        assert!(model.variance[1].abs() < 1e-12, "residual variance");
    }
}
