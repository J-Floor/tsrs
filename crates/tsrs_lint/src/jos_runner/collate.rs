//! The order JavaScript's `a.localeCompare(b)` gives, which the J-OS runner sorted its files and rules with.
//!
//! That is the ICU root collation. ASCII follows it exactly: control characters are ignored, then strings compare by their primary
//! weights (whitespace, punctuation and symbols, digits, then letters with case folded), then by case (lowercase
//! first). Other characters sort after ASCII by code point, which the root collation does not do; J-OS paths and rule
//! names are ASCII.

use std::cmp::Ordering;

/// ASCII 0x20..0x7F in ICU root primary order. Letters appear once each, lowercase first.
const PRIMARY_ORDER: &str = " _-,;:!?.'\"()[]{}@*/\\&#%`^+<=>|~$0123456789aAbBcCdDeEfFgGhHiIjJkKlLmMnNoOpPqQrRsStTuUvVwWxXyYzZ";

/// A character's primary weight and whether it is uppercase, or `None` when the collation ignores it.
fn weight(c: char) -> Option<(u32, bool)> {
    if c.is_ascii_control() {
        return None;
    }
    if c.is_ascii() {
        let folded = c.to_ascii_lowercase();
        let rank = PRIMARY_ORDER.find(folded).expect("every printable ASCII character has a rank");
        return Some((rank as u32, c.is_ascii_uppercase()));
    }
    Some((0x100 + u32::from(c), false))
}

/// `left.localeCompare(right)`: `Equal` only when the collation sees no difference.
pub fn locale_compare(left: &str, right: &str) -> Ordering {
    let weights = |text: &str| text.chars().filter_map(weight).collect::<Vec<_>>();
    // Fast path for the usual case: the first differing primary weight decides.
    let primary = left
        .chars()
        .filter_map(weight)
        .map(|w| w.0)
        .cmp(right.chars().filter_map(weight).map(|w| w.0));
    if primary != Ordering::Equal {
        return primary;
    }
    let (left, right) = (weights(left), weights(right));
    left.iter().map(|w| w.1).cmp(right.iter().map(|w| w.1))
}

/// Sorts as JavaScript's stable `sort((a, b) => a.localeCompare(b))` does.
pub fn sort_locale(values: &mut [String]) {
    values.sort_by(|left, right| locale_compare(left, right));
}
