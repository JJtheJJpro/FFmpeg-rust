//! In-place sorting helpers.
//!
//! Rust counterpart of `libavutil/qsort.h`.
//!
//! The original file is licensed under the GNU Lesser General Public License;
//! see `libavutil/qsort.h` in the original tree for the full notice.
//!
//! The header defines two macros over arrays. Here they are generic slice
//! functions: [`av_qsort`] is unstable and [`av_msort`] is stable. The caller's
//! temporary merge buffer is no longer needed; the standard library owns it.

/// `AV_QSORT`: sort `items` in place. The order of equal elements is not
/// guaranteed.
///
/// `cmp` follows the original: a negative, zero or positive result orders the
/// first item before, equal to or after the second.
pub fn av_qsort<T>(items: &mut [T], mut cmp: impl FnMut(&T, &T) -> i32) {
    items.sort_unstable_by(|a, b| cmp(a, b).cmp(&0));
}

/// `AV_MSORT`: stable sort with an internal temporary buffer.
///
/// Equal elements keep their input order, like the original merge sort. `cmp`
/// uses the same sign convention as [`av_qsort`].
pub fn av_msort<T>(items: &mut [T], mut cmp: impl FnMut(&T, &T) -> i32) {
    items.sort_by(|a, b| cmp(a, b).cmp(&0));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, PartialEq, Eq)]
    struct Item {
        key: i32,
        tag: i32,
    }

    #[test]
    fn sorts_in_place_and_keeps_equal_keys_stable() {
        let mut values = [5, -3, 9, 0, 2];
        av_qsort(&mut values, |a, b| (a > b) as i32 - (a < b) as i32);
        assert_eq!(values, [-3, 0, 2, 5, 9]);

        let mut items = [
            Item { key: 2, tag: 1 },
            Item { key: 1, tag: 2 },
            Item { key: 2, tag: 3 },
            Item { key: 1, tag: 4 },
        ];
        av_msort(&mut items, |a, b| {
            (a.key > b.key) as i32 - (a.key < b.key) as i32
        });
        assert_eq!(items.map(|item| item.tag), [2, 4, 1, 3]);
    }
}
