//! `localeCompare` order, as Bun printed it for the same inputs.

use tsrs_lint::jos_runner::collate::sort_locale;

#[test]
fn printable_ascii_in_root_collation_order() {
    let mut chars: Vec<String> = (0x20u8..0x7f).map(|c| (c as char).to_string()).collect();
    sort_locale(&mut chars);
    assert_eq!(
        chars.concat(),
        " _-,;:!?.'\"()[]{}@*/\\&#%`^+<=>|~$0123456789aAbBcCdDeEfFgGhHiIjJkKlLmMnNoOpPqQrRsStTuUvVwWxXyYzZ"
    );
}

#[test]
fn paths_and_case() {
    let mut values: Vec<String> =
        ["a/b", "a-b", "a_b", "a.b", "ab", "aB", "Ab", "a b", "a1", "a10", "a2", "A", "a"]
            .map(String::from)
            .into();
    sort_locale(&mut values);
    assert_eq!(
        values,
        ["a", "A", "a b", "a_b", "a-b", "a.b", "a/b", "a1", "a10", "a2", "ab", "aB", "Ab"]
    );
}
