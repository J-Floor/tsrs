//! Unicode 15.0.0 property and case-folding table lookups for `refa`,
//! ported from `internal/sonar/scslre/refa/unicode_tables.go`.

use std::sync::LazyLock;

use rustc_hash::FxHashMap;

use super::charset::{Char, CharRange, CharSet, MAXIMUM_UNICODE, MAXIMUM_UTF16, ScslreError};
use super::unicode_data_gen::{
    ALIAS_BINARY_PROPERTY, ALIAS_BINARY_PROPERTY_OF_STRING, ALIAS_GENERAL_CATEGORY,
    ALIAS_NON_BINARY_PROPERTY, ALIAS_SCRIPT_AND_SCRIPT_EXTENSIONS, BINARY_PROPERTY_DATA,
    GENERAL_CATEGORY_DATA, SCRIPT_DATA, SCRIPT_EXTENSIONS_DATA, UNICODE_CASE_FOLDING_CLASSES,
    UTF16_CASE_FOLDING_CLASSES,
};

fn lookup_str<'a>(table: &'a [(&'a str, &'a str)], key: &str) -> Option<&'a str> {
    table.binary_search_by_key(&key, |&(k, _)| k).ok().map(|idx| table[idx].1)
}

fn lookup_ranges(table: &[(&str, &[i32])], key: &str) -> Option<Vec<CharRange>> {
    table
        .binary_search_by_key(&key, |&(k, _)| k)
        .ok()
        .map(|idx| flat_ranges(table[idx].1))
}

fn flat_ranges(flat: &[i32]) -> Vec<CharRange> {
    let mut out = Vec::with_capacity(flat.len() / 2);
    let mut i = 0usize;
    while i + 1 < flat.len() {
        out.push(CharRange { min: flat[i], max: flat[i + 1] });
        i += 2;
    }
    out
}

pub(super) fn property_ranges(
    key: &str,
    value: Option<&str>,
) -> Result<Vec<CharRange>, ScslreError> {
    let Some(value) = value else {
        if let Some(name) = lookup_str(ALIAS_BINARY_PROPERTY, key)
            && let Some(ranges) = lookup_ranges(BINARY_PROPERTY_DATA, name)
        {
            return Ok(ranges);
        }
        if let Some(name) = lookup_str(ALIAS_GENERAL_CATEGORY, key)
            && let Some(ranges) = lookup_ranges(GENERAL_CATEGORY_DATA, name)
        {
            return Ok(ranges);
        }
        return Err(ScslreError::new(format!("Unknown lone Unicode property name or value {key}.")));
    };

    let Some(key_name) = lookup_str(ALIAS_NON_BINARY_PROPERTY, key) else {
        return Err(ScslreError::new(format!("Unknown Unicode property name {key}.")));
    };
    match key_name {
        "General_Category" => {
            let Some(value_name) = lookup_str(ALIAS_GENERAL_CATEGORY, value) else {
                return Err(ScslreError::new(format!(
                    "Unknown Unicode property value {value} for the name {key}."
                )));
            };
            lookup_ranges(GENERAL_CATEGORY_DATA, value_name).ok_or_else(|| {
                ScslreError::new(format!(
                    "Unknown Unicode property value {value} for the name {key}."
                ))
            })
        }
        "Script" | "Script_Extensions" => {
            let Some(value_name) = lookup_str(ALIAS_SCRIPT_AND_SCRIPT_EXTENSIONS, value) else {
                return Err(ScslreError::new(format!(
                    "Unknown Unicode property value {value} for the name {key}."
                )));
            };
            let table = if key_name == "Script" { SCRIPT_DATA } else { SCRIPT_EXTENSIONS_DATA };
            lookup_ranges(table, value_name).ok_or_else(|| {
                ScslreError::new(format!(
                    "Unknown Unicode property value {value} for the name {key}."
                ))
            })
        }
        _ => Err(ScslreError::new(format!("Unknown Unicode property name {key}."))),
    }
}

pub(super) fn is_property_of_strings(key: &str) -> bool {
    ALIAS_BINARY_PROPERTY_OF_STRING.binary_search(&key).is_ok()
}

pub(super) struct CaseFolding {
    classes: FxHashMap<Char, &'static [i32]>,
    pub varying: CharSet,
}

impl CaseFolding {
    pub fn fold(&self, c: Char) -> Option<&'static [i32]> {
        self.classes.get(&c).copied()
    }
}

fn build_case_folding(maximum: Char, classes: &'static [&'static [i32]]) -> CaseFolding {
    let mut map = FxHashMap::default();
    let mut chars = Vec::new();
    for &cls in classes {
        for &c in cls {
            map.insert(c, cls);
            chars.push(c);
        }
    }
    chars.sort_unstable();
    let varying = CharSet::from_characters(maximum, &chars).expect("valid case folding table");
    CaseFolding { classes: map, varying }
}

static UNICODE_CASE_FOLDING: LazyLock<CaseFolding> =
    LazyLock::new(|| build_case_folding(MAXIMUM_UNICODE, UNICODE_CASE_FOLDING_CLASSES));
static UTF16_CASE_FOLDING: LazyLock<CaseFolding> =
    LazyLock::new(|| build_case_folding(MAXIMUM_UTF16, UTF16_CASE_FOLDING_CLASSES));

pub(super) fn unicode_case_folding() -> &'static CaseFolding {
    &UNICODE_CASE_FOLDING
}

pub(super) fn utf16_case_folding() -> &'static CaseFolding {
    &UTF16_CASE_FOLDING
}
