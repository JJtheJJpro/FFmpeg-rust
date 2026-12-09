//! Display transformation matrices.
//!
//! Rust counterpart of `libavutil/display.c` and `libavutil/display.h`.
//!
//! The original files are licensed under the GNU Lesser General Public License;
//! see `libavutil/display.c` in the original tree for the full notice.
//!
//! Matrices use the same 16.16 fixed-point layout as the original. The first
//! eight entries are 16.16 values; entry eight is 2.30 fixed-point. The safe
//! API uses a fixed nine-element array, so a caller cannot pass a short matrix.

use std::f64::consts::PI;

/// A 3x3 display transformation matrix in the original fixed-point layout.
pub type DisplayMatrix = [i32; 9];

const FIXED_SCALE: i32 = 1 << 16;

fn fixed_to_double(value: i32) -> f64 {
    f64::from(value) / f64::from(FIXED_SCALE)
}

/// The C cast is undefined for NaN and infinity; Rust's cast gives zero.
fn double_to_fixed(value: f64) -> i32 {
    (value * f64::from(FIXED_SCALE)) as i32
}

/// `av_display_rotation_get()`.
///
/// Returns the counterclockwise angle in degrees. The result is `NaN` when the
/// matrix is singular.
#[must_use]
pub fn av_display_rotation_get(matrix: &DisplayMatrix) -> f64 {
    let m0 = fixed_to_double(matrix[0]);
    let m1 = fixed_to_double(matrix[1]);
    let m3 = fixed_to_double(matrix[3]);
    let m4 = fixed_to_double(matrix[4]);
    let scale_x = m0.hypot(m3);
    let scale_y = m1.hypot(m4);

    if scale_x == 0.0 || scale_y == 0.0 {
        return f64::NAN;
    }

    let rotation = (m1 / scale_y).atan2(m0 / scale_x) * 180.0 / PI;

    -rotation
}

/// `av_display_rotation_set()`.
pub fn av_display_rotation_set(matrix: &mut DisplayMatrix, angle: f64) {
    let radians = -angle * PI / 180.0;
    let cos = radians.cos();
    let sin = radians.sin();

    *matrix = [0; 9];
    matrix[0] = double_to_fixed(cos);
    matrix[1] = double_to_fixed(-sin);
    matrix[3] = double_to_fixed(sin);
    matrix[4] = double_to_fixed(cos);
    matrix[8] = 1 << 30;
}

/// `av_display_matrix_flip()`.
pub fn av_display_matrix_flip(matrix: &mut DisplayMatrix, horizontal: bool, vertical: bool) {
    let flip = [
        if horizontal { -1 } else { 1 },
        if vertical { -1 } else { 1 },
        1,
    ];
    for (index, value) in matrix.iter_mut().enumerate() {
        *value = value.wrapping_mul(flip[index % 3]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() <= 1e-9
    }

    #[test]
    fn rotation_set_and_get_round_trip() {
        for angle in [-90.0, -45.0, 0.0, 45.0, 90.0] {
            let mut matrix = [0; 9];
            av_display_rotation_set(&mut matrix, angle);
            assert_eq!(matrix[8], 1 << 30);
            assert!(
                close(av_display_rotation_get(&matrix), -angle),
                "angle {angle}"
            );
        }
    }

    #[test]
    fn singular_matrix_returns_nan() {
        assert!(av_display_rotation_get(&[0; 9]).is_nan());
        let mut matrix = [0; 9];
        matrix[0] = FIXED_SCALE;
        matrix[3] = FIXED_SCALE;
        assert!(av_display_rotation_get(&matrix).is_nan());
    }

    #[test]
    fn horizontal_and_vertical_flips_change_the_expected_columns() {
        let mut matrix = [1, 2, 3, 4, 5, 6, 7, 8, 9];
        av_display_matrix_flip(&mut matrix, true, false);
        assert_eq!(matrix, [-1, 2, 3, -4, 5, 6, -7, 8, 9]);

        av_display_matrix_flip(&mut matrix, false, true);
        assert_eq!(matrix, [-1, -2, 3, -4, -5, 6, -7, -8, 9]);

        av_display_matrix_flip(&mut matrix, false, false);
        assert_eq!(matrix, [-1, -2, 3, -4, -5, 6, -7, -8, 9]);
    }
}
