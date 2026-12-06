//! Simple key/value dictionaries.
//!
//! Rust counterpart of `libavutil/dict.c` and `libavutil/dict.h`.
//!
//! The original files are licensed under the GNU Lesser General Public License;
//! see `libavutil/dict.c` in the original tree for the full notice.
//!
//! The C `AVDictionary` is a NULL pointer until the first entry and stores
//! `char *` keys and values; the port owns a `Vec<AVDictionaryEntry>` with byte
//! vectors, so a NULL dictionary corresponds to an empty one and the
//! `AV_DICT_DONT_STRDUP_*` flags have no effect (the port always copies). The
//! C entry pointer used as a cursor is an index here, like `av_strtok`'s save
//! pointer, and `av_dict_get()` returns the entry with its index.
//!
//! Overwriting reproduces the original's swap-with-last removal followed by an
//! append, so entry order changes exactly as callers observe it. The
//! `duplicate_keys` bookkeeping that `av_dict_copy()` relies on is kept.

use crate::avstring::{AV_ESCAPE_MODE_BACKSLASH, av_get_token, av_toupper, cstr};
use crate::bprint::{
    AV_BPRINT_SIZE_UNLIMITED, av_bprint_append_data, av_bprint_escape, av_bprint_finalize,
    av_bprint_init,
};
use crate::error::AVERROR_EINVAL;

/// `AV_DICT_MATCH_CASE`: only get an entry with an exact-case key.
pub const AV_DICT_MATCH_CASE: i32 = 1;
/// `AV_DICT_IGNORE_SUFFIX`: accept an entry whose key starts with the search key.
pub const AV_DICT_IGNORE_SUFFIX: i32 = 2;
/// `AV_DICT_DONT_STRDUP_KEY`: accepted for compatibility; the port copies.
pub const AV_DICT_DONT_STRDUP_KEY: i32 = 4;
/// `AV_DICT_DONT_STRDUP_VAL`: accepted for compatibility; the port copies.
pub const AV_DICT_DONT_STRDUP_VAL: i32 = 8;
/// `AV_DICT_DONT_OVERWRITE`: leave an existing entry unchanged.
pub const AV_DICT_DONT_OVERWRITE: i32 = 16;
/// `AV_DICT_APPEND`: concatenate onto an existing value, without a delimiter.
pub const AV_DICT_APPEND: i32 = 32;
/// `AV_DICT_MULTIKEY`: store several entries with the same key.
pub const AV_DICT_MULTIKEY: i32 = 64;
/// `AV_DICT_DEDUP`: with `AV_DICT_MULTIKEY`, skip an identical value.
pub const AV_DICT_DEDUP: i32 = 128;

/// One dictionary entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AVDictionaryEntry {
    pub key: Vec<u8>,
    pub value: Vec<u8>,
}

/// A collection of key/value entries.
#[derive(Clone, Debug, Default)]
pub struct AVDictionary {
    entries: Vec<AVDictionaryEntry>,
    duplicate_keys: bool,
}

impl AVDictionary {
    /// The number of entries (`av_dict_count()`).
    #[must_use]
    pub fn count(&self) -> i32 {
        self.entries.len() as i32
    }

    /// The entries in iteration order.
    #[must_use]
    pub fn entries(&self) -> &[AVDictionaryEntry] {
        &self.entries
    }

    /// Whether the dictionary has no entries.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// `av_dict_count()`: the number of entries.
#[must_use]
pub fn av_dict_count(m: &AVDictionary) -> i32 {
    m.count()
}

/// `av_dict_iterate()`: the entry after `prev`, with its index.
#[must_use]
pub fn av_dict_iterate(
    m: &AVDictionary,
    prev: Option<usize>,
) -> Option<(usize, &AVDictionaryEntry)> {
    let index = match prev {
        Some(prev) => prev.checked_add(1)?,
        None => 0,
    };
    m.entries.get(index).map(|entry| (index, entry))
}

/// Whether `entry`'s key matches `key` under the matching flags.
fn dict_key_matches(entry: &[u8], key: &[u8], flags: i32) -> bool {
    let match_case = flags & AV_DICT_MATCH_CASE != 0;
    let mut i = 0;
    while i < key.len()
        && i < entry.len()
        && (if match_case {
            entry[i] == key[i]
        } else {
            av_toupper(i32::from(entry[i])) == av_toupper(i32::from(key[i]))
        })
    {
        i += 1;
    }
    i == key.len() && (i == entry.len() || flags & AV_DICT_IGNORE_SUFFIX != 0)
}

/// `av_dict_get()`: the first entry matching `key` after `prev`.
///
/// The original returns an entry pointer; the port returns that entry and its
/// index so the index can be passed back as `prev`. A C NULL `key` is not
/// representable; an empty slice is the empty key.
#[must_use]
pub fn av_dict_get<'a>(
    m: &'a AVDictionary,
    key: &[u8],
    prev: Option<usize>,
    flags: i32,
) -> Option<(usize, &'a AVDictionaryEntry)> {
    let key = cstr(key);
    let mut cursor = prev;
    while let Some((index, entry)) = av_dict_iterate(m, cursor) {
        if dict_key_matches(&entry.key, key, flags) {
            return Some((index, entry));
        }
        cursor = Some(index);
    }
    None
}

/// `av_dict_set()`: set, overwrite, append to, or delete an entry.
///
/// A `None` value deletes the first matching entry, as the original's NULL
/// value does; with `AV_DICT_MULTIKEY` it does nothing. Returns 0 on success
/// (the C `AVERROR(EINVAL)` for a NULL key is not representable).
pub fn av_dict_set(m: &mut AVDictionary, key: &[u8], value: Option<&[u8]>, flags: i32) -> i32 {
    let key = cstr(key);
    let value = value.map(cstr);
    let mut tag = None;
    if flags & AV_DICT_MULTIKEY == 0 {
        tag = av_dict_get(m, key, None, flags).map(|(index, _)| index);
    } else if flags & AV_DICT_DEDUP != 0 {
        let mut cursor = None;
        while let Some((index, entry)) = av_dict_get(m, key, cursor, flags) {
            if value == Some(entry.value.as_slice()) {
                return 0;
            }
            cursor = Some(index);
        }
    }

    let value = if let Some(index) = tag {
        if flags & AV_DICT_DONT_OVERWRITE != 0 {
            return 0;
        }
        let Some(value) = value else {
            // Deleting: the original frees the dictionary when it becomes empty.
            m.entries.swap_remove(index);
            if m.entries.is_empty() {
                m.duplicate_keys = false;
            }
            return 0;
        };
        let value = if flags & AV_DICT_APPEND != 0 {
            let mut merged = m.entries[index].value.clone();
            merged.extend_from_slice(value);
            merged
        } else {
            value.to_vec()
        };
        m.entries.swap_remove(index);
        value
    } else {
        let Some(value) = value else {
            return 0;
        };
        value.to_vec()
    };
    m.entries.push(AVDictionaryEntry {
        key: key.to_vec(),
        value,
    });
    if flags & (AV_DICT_MATCH_CASE | AV_DICT_IGNORE_SUFFIX | AV_DICT_MULTIKEY) != 0 {
        m.duplicate_keys = true;
    }
    0
}

/// `av_dict_set_int()`: format the value in decimal and set it.
pub fn av_dict_set_int(m: &mut AVDictionary, key: &[u8], value: i64, flags: i32) -> i32 {
    av_dict_set(m, key, Some(value.to_string().as_bytes()), flags)
}

/// One `key<sep>value` pair from [`av_dict_parse_string()`].
fn parse_key_value_pair(
    m: &mut AVDictionary,
    buf: &mut &[u8],
    key_val_sep: &[u8],
    pairs_sep: &[u8],
    flags: i32,
) -> i32 {
    let key = av_get_token(buf, key_val_sep);
    let mut value = Vec::new();
    if !key.is_empty() && buf.first().is_some_and(|byte| key_val_sep.contains(byte)) {
        *buf = &buf[1..];
        value = av_get_token(buf, pairs_sep);
    }

    if !key.is_empty() && !value.is_empty() {
        av_dict_set(m, &key, Some(&value), flags)
    } else {
        AVERROR_EINVAL
    }
}

/// `av_dict_parse_string()`: add every `key<sep>value` pair in `text`.
///
/// Parse failures keep the entries added so far, as in the original.
pub fn av_dict_parse_string(
    m: &mut AVDictionary,
    text: &[u8],
    key_val_sep: &[u8],
    pairs_sep: &[u8],
    flags: i32,
) -> i32 {
    let mut text = cstr(text);
    let key_val_sep = cstr(key_val_sep);
    let pairs_sep = cstr(pairs_sep);
    let flags = flags & !(AV_DICT_DONT_STRDUP_KEY | AV_DICT_DONT_STRDUP_VAL);

    while !text.is_empty() {
        let result = parse_key_value_pair(m, &mut text, key_val_sep, pairs_sep, flags);
        if result < 0 {
            return result;
        }
        if !text.is_empty() {
            text = &text[1..];
        }
    }
    0
}

/// `av_dict_copy()`: add every entry of `src` to `dst`.
///
/// The original copies directly when `dst` is empty and `src` has no duplicate
/// keys; otherwise it goes through `av_dict_set()`, which can merge or reorder
/// entries.
pub fn av_dict_copy(dst: &mut AVDictionary, src: &AVDictionary, flags: i32) -> i32 {
    if dst.entries.is_empty()
        && !src.entries.is_empty()
        && !src.duplicate_keys
        && flags & AV_DICT_IGNORE_SUFFIX == 0
    {
        dst.entries = src.entries.clone();
        dst.duplicate_keys = false;
        return 0;
    }

    for entry in &src.entries {
        av_dict_set(dst, &entry.key, Some(&entry.value), flags);
    }
    0
}

/// `av_dict_free()`: remove every entry.
///
/// The C function also sets the pointer to NULL; the port leaves an empty
/// dictionary behind.
pub fn av_dict_free(m: &mut AVDictionary) {
    m.entries.clear();
    m.duplicate_keys = false;
}

/// `av_dict_get_string()`: serialize the entries, escaping separators.
///
/// Returns `AVERROR(EINVAL)` for the separators the original rejects: NUL,
/// backslash, or the same character for both.
pub fn av_dict_get_string(
    m: &AVDictionary,
    key_val_sep: u8,
    pairs_sep: u8,
) -> Result<Vec<u8>, i32> {
    if pairs_sep == 0
        || key_val_sep == 0
        || pairs_sep == key_val_sep
        || pairs_sep == b'\\'
        || key_val_sep == b'\\'
    {
        return Err(AVERROR_EINVAL);
    }
    if m.entries.is_empty() {
        return Ok(Vec::new());
    }

    let special = [pairs_sep, key_val_sep];
    let mut bprint = av_bprint_init(64, AV_BPRINT_SIZE_UNLIMITED);
    for (index, entry) in m.entries.iter().enumerate() {
        if index > 0 {
            av_bprint_append_data(&mut bprint, &[pairs_sep]);
        }
        av_bprint_escape(
            &mut bprint,
            &entry.key,
            Some(&special),
            AV_ESCAPE_MODE_BACKSLASH,
            0,
        );
        av_bprint_append_data(&mut bprint, &[key_val_sep]);
        av_bprint_escape(
            &mut bprint,
            &entry.value,
            Some(&special),
            AV_ESCAPE_MODE_BACKSLASH,
            0,
        );
    }
    Ok(av_bprint_finalize(&mut bprint))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(key: &[u8], value: &[u8]) -> AVDictionaryEntry {
        AVDictionaryEntry {
            key: key.to_vec(),
            value: value.to_vec(),
        }
    }

    #[test]
    fn overwriting_swaps_the_last_entry_into_place_then_appends() {
        let mut dict = AVDictionary::default();
        av_dict_set(&mut dict, b"a", Some(b"1"), 0);
        av_dict_set(&mut dict, b"b", Some(b"2"), 0);
        av_dict_set(&mut dict, b"c", Some(b"3"), 0);
        av_dict_set(&mut dict, b"b", Some(b"9"), 0);
        assert_eq!(
            dict.entries(),
            &[entry(b"a", b"1"), entry(b"c", b"3"), entry(b"b", b"9")]
        );
    }

    #[test]
    fn append_concatenates_and_dont_overwrite_keeps_the_old_value() {
        let mut dict = AVDictionary::default();
        av_dict_set(&mut dict, b"a", Some(b"1"), 0);
        av_dict_set(&mut dict, b"b", Some(b"2"), 0);
        av_dict_set(&mut dict, b"a", Some(b"3"), AV_DICT_APPEND);
        assert_eq!(dict.entries(), &[entry(b"b", b"2"), entry(b"a", b"13")]);

        av_dict_set(&mut dict, b"a", Some(b"x"), AV_DICT_DONT_OVERWRITE);
        assert_eq!(dict.entries()[1], entry(b"a", b"13"));
    }

    #[test]
    fn multikey_stores_duplicates_and_dedup_skips_equal_values() {
        let mut dict = AVDictionary::default();
        av_dict_set(&mut dict, b"a", Some(b"1"), 0);
        av_dict_set(&mut dict, b"a", Some(b"2"), AV_DICT_MULTIKEY);
        av_dict_set(
            &mut dict,
            b"a",
            Some(b"2"),
            AV_DICT_MULTIKEY | AV_DICT_DEDUP,
        );
        av_dict_set(
            &mut dict,
            b"a",
            Some(b"3"),
            AV_DICT_MULTIKEY | AV_DICT_DEDUP,
        );
        assert_eq!(
            dict.entries(),
            &[entry(b"a", b"1"), entry(b"a", b"2"), entry(b"a", b"3")]
        );

        // A NULL value with MULTIKEY does not delete anything.
        av_dict_set(&mut dict, b"a", None, AV_DICT_MULTIKEY);
        assert_eq!(dict.count(), 3);
    }

    #[test]
    fn deleting_uses_swap_removal_and_empties_the_dictionary() {
        let mut dict = AVDictionary::default();
        av_dict_set(&mut dict, b"a", Some(b"1"), 0);
        av_dict_set(&mut dict, b"b", Some(b"2"), 0);
        av_dict_set(&mut dict, b"c", Some(b"3"), 0);
        av_dict_set(&mut dict, b"b", None, 0);
        assert_eq!(dict.entries(), &[entry(b"a", b"1"), entry(b"c", b"3")]);
        av_dict_set(&mut dict, b"a", None, 0);
        av_dict_set(&mut dict, b"c", None, 0);
        assert!(dict.is_empty());
    }

    #[test]
    fn lookups_honor_case_and_suffix_flags() {
        let mut dict = AVDictionary::default();
        av_dict_set(&mut dict, b"Foo", Some(b"1"), 0);
        av_dict_set(&mut dict, b"foo:bar", Some(b"2"), 0);
        av_dict_set(&mut dict, b"FOO2", Some(b"3"), 0);

        let found = |key: &[u8], flags: i32| {
            av_dict_get(&dict, key, None, flags)
                .map(|(_, entry)| (entry.key.clone(), entry.value.clone()))
        };
        assert_eq!(found(b"foo", 0), Some((b"Foo".to_vec(), b"1".to_vec())));
        assert_eq!(found(b"FOO", AV_DICT_MATCH_CASE), None);
        assert_eq!(
            found(b"foo:", AV_DICT_IGNORE_SUFFIX),
            Some((b"foo:bar".to_vec(), b"2".to_vec()))
        );
        assert_eq!(
            found(b"", AV_DICT_IGNORE_SUFFIX),
            Some((b"Foo".to_vec(), b"1".to_vec()))
        );

        let mut cursor = None;
        let mut all = Vec::new();
        while let Some((index, entry)) = av_dict_get(&dict, b"", cursor, AV_DICT_IGNORE_SUFFIX) {
            all.push(entry.key.clone());
            cursor = Some(index);
        }
        assert_eq!(
            all,
            [b"Foo".to_vec(), b"foo:bar".to_vec(), b"FOO2".to_vec()]
        );
    }

    #[test]
    fn empty_keys_are_valid_and_distinct_from_missing_keys() {
        let mut dict = AVDictionary::default();
        av_dict_set(&mut dict, b"", Some(b"v"), 0);
        assert_eq!(dict.count(), 1);
        assert_eq!(
            av_dict_get(&dict, b"", None, 0).map(|(_, entry)| entry.value.clone()),
            Some(b"v".to_vec())
        );
    }

    #[test]
    fn set_int_formats_decimal() {
        let mut dict = AVDictionary::default();
        av_dict_set_int(&mut dict, b"x", -42, 0);
        assert_eq!(dict.entries(), &[entry(b"x", b"-42")]);
        av_dict_set_int(&mut dict, b"x", i64::MIN, 0);
        assert_eq!(dict.entries()[0].value, i64::MIN.to_string().into_bytes());
    }

    #[test]
    fn parsing_handles_escapes_and_keeps_partial_entries() {
        let mut dict = AVDictionary::default();
        assert_eq!(
            av_dict_parse_string(&mut dict, b"a=1,b=2", b"=", b",", 0),
            0
        );
        assert_eq!(dict.entries(), &[entry(b"a", b"1"), entry(b"b", b"2")]);

        let mut dict = AVDictionary::default();
        assert_eq!(
            av_dict_parse_string(&mut dict, b"a\\,b=c\\,d,x=' y '", b"=", b",", 0),
            0
        );
        assert_eq!(
            dict.entries(),
            &[entry(b"a,b", b"c,d"), entry(b"x", b" y ")]
        );

        let mut dict = AVDictionary::default();
        assert_eq!(
            av_dict_parse_string(&mut dict, b"a=1,b", b"=", b",", 0),
            AVERROR_EINVAL
        );
        assert_eq!(dict.entries(), &[entry(b"a", b"1")]);
    }

    #[test]
    fn serialization_escapes_separators_and_rejects_bad_ones() {
        let mut dict = AVDictionary::default();
        av_dict_set(&mut dict, b"a", Some(b"1"), 0);
        av_dict_set(&mut dict, b"b", Some(b"2"), 0);
        assert_eq!(av_dict_get_string(&dict, b':', b',').unwrap(), b"a:1,b:2");

        let mut dict = AVDictionary::default();
        av_dict_set(&mut dict, b"a,b", Some(b"c:d"), 0);
        av_dict_set(&mut dict, b"e\\f", Some(b" g "), 0);
        assert_eq!(
            av_dict_get_string(&dict, b':', b',').unwrap(),
            b"a\\,b:c\\:d,e\\\\f:\\ g\\ "
        );

        let empty = AVDictionary::default();
        assert_eq!(av_dict_get_string(&empty, b':', b',').unwrap(), b"");
        assert_eq!(av_dict_get_string(&empty, b':', b':'), Err(AVERROR_EINVAL));
        assert_eq!(av_dict_get_string(&empty, b'\\', b','), Err(AVERROR_EINVAL));
        assert_eq!(av_dict_get_string(&empty, 0, b','), Err(AVERROR_EINVAL));
    }

    #[test]
    fn copy_clones_plain_dictionaries_but_replays_duplicate_keys() {
        let mut src = AVDictionary::default();
        av_dict_set(&mut src, b"a", Some(b"1"), 0);
        av_dict_set(&mut src, b"b", Some(b"2"), 0);
        let mut dst = AVDictionary::default();
        av_dict_copy(&mut dst, &src, 0);
        assert_eq!(dst.entries(), &[entry(b"a", b"1"), entry(b"b", b"2")]);

        let mut src = AVDictionary::default();
        av_dict_set(&mut src, b"A", Some(b"1"), AV_DICT_MATCH_CASE);
        av_dict_set(&mut src, b"a", Some(b"2"), AV_DICT_MATCH_CASE);
        let mut dst = AVDictionary::default();
        av_dict_copy(&mut dst, &src, 0);
        assert_eq!(dst.entries(), &[entry(b"a", b"2")]);
    }

    #[test]
    fn copy_with_ignore_suffix_merges_prefixed_keys() {
        let mut src = AVDictionary::default();
        av_dict_set(&mut src, b"a:b", Some(b"2"), 0);
        av_dict_set(&mut src, b"a", Some(b"1"), 0);
        let mut dst = AVDictionary::default();
        av_dict_copy(&mut dst, &src, AV_DICT_IGNORE_SUFFIX);
        assert_eq!(dst.entries(), &[entry(b"a", b"1")]);
    }

    #[test]
    fn free_empties_the_dictionary_and_iterate_walks_in_order() {
        let mut dict = AVDictionary::default();
        av_dict_set(&mut dict, b"a", Some(b"1"), 0);
        av_dict_set(&mut dict, b"b", Some(b"2"), 0);
        let mut cursor = None;
        let mut keys = Vec::new();
        while let Some((index, entry)) = av_dict_iterate(&dict, cursor) {
            keys.push(entry.key.clone());
            cursor = Some(index);
        }
        assert_eq!(keys, [b"a".to_vec(), b"b".to_vec()]);
        av_dict_free(&mut dict);
        assert!(dict.is_empty());
        assert_eq!(av_dict_iterate(&dict, None), None);
    }
}
