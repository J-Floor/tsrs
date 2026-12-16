//! Port of J-OS `packages/lint-typed/src/position.test.ts`.

use tsrs_lint::jos_runner::position::{LineColumn, Locator};

fn byte_offset_of(text: &str, marker: &str) -> u32 {
    text.find(marker).expect("the marker is in the text") as u32
}

fn at(line: u32, column: u32) -> LineColumn {
    LineColumn { line, column }
}

#[test]
fn ascii_offset() {
    let text = "const a = 1;\nconst b = 2;\n";
    assert_eq!(Locator::new(text).at_byte(byte_offset_of(text, "b = 2")), at(2, 7));
}

#[test]
fn starts_at_line_one_column_one() {
    assert_eq!(Locator::new("abc").at_byte(0), at(1, 1));
}

#[test]
fn two_byte_character_is_one_column() {
    let text = "café = x";
    assert_eq!(byte_offset_of(text, "x"), 8);
    assert_eq!(Locator::new(text).at_byte(8), at(1, 8));
}

#[test]
fn emoji_is_two_columns() {
    let text = "🚀 call()";
    assert_eq!(byte_offset_of(text, "call"), 5);
    assert_eq!(Locator::new(text).at_byte(5), at(1, 4));
}

#[test]
fn lines_after_multibyte_text() {
    let text = "// é🚀\nlet value = 3;\n";
    assert_eq!(Locator::new(text).at_byte(byte_offset_of(text, "value")), at(2, 5));
}

#[test]
fn crlf_is_one_line_break() {
    let text = "a\r\nbc";
    assert_eq!(Locator::new(text).at_byte(byte_offset_of(text, "c")), at(2, 2));
}

#[test]
fn lone_cr_and_unicode_separators_break_lines() {
    let text = "a\rb\u{2028}c\u{2029}d";
    let locator = Locator::new(text);
    assert_eq!(locator.at_byte(byte_offset_of(text, "b")), at(2, 1));
    assert_eq!(locator.at_byte(byte_offset_of(text, "c")), at(3, 1));
    assert_eq!(locator.at_byte(byte_offset_of(text, "d")), at(4, 1));
}

#[test]
fn one_locator_for_many_offsets() {
    let text = "é\nfoo\nbar";
    let locator = Locator::new(text);
    assert_eq!(locator.at_byte(byte_offset_of(text, "foo")), at(2, 1));
    assert_eq!(locator.at_byte(byte_offset_of(text, "bar")), at(3, 1));
}

#[test]
fn offset_inside_a_character_and_past_the_end() {
    let text = "é!";
    let locator = Locator::new(text);
    assert_eq!(locator.at_byte(1), at(1, 1));
    assert_eq!(locator.at_byte(99), at(1, 3));
}
