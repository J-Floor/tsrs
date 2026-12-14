//! Unit/integration tests for `sonar_rules::shared` core helpers.

use tsrs_lint::sonar_rules::shared::{
    COLLECTION_CONSTRUCTOR, WRITING_METHODS, byte_offset_to_utf16_index, expand_message,
    is_exactly_representable_as_binary_fraction, is_exactly_representable_integer_division, last,
    remove_node_prefix_if_exists, utf16_index_to_byte_offset, utf16_length,
};

#[test]
fn test_utf16_offset_helpers() {
    assert_eq!(utf16_length("abc"), 3);
    assert_eq!(utf16_length("a😀b"), 4); // 😀 is 2 UTF-16 code units, 4 UTF-8 bytes
    assert_eq!(utf16_index_to_byte_offset("a😀b", 0), 0);
    assert_eq!(utf16_index_to_byte_offset("a😀b", 1), 1);
    assert_eq!(utf16_index_to_byte_offset("a😀b", 2), 1); // inside surrogate pair -> start of rune
    assert_eq!(utf16_index_to_byte_offset("a😀b", 3), 5);
    assert_eq!(utf16_index_to_byte_offset("a😀b", 4), 6);
    assert_eq!(utf16_index_to_byte_offset("a😀b", 99), 6);
    assert_eq!(byte_offset_to_utf16_index("a😀b", 0), 0);
    assert_eq!(byte_offset_to_utf16_index("a😀b", 1), 1);
    assert_eq!(byte_offset_to_utf16_index("a😀b", 5), 3);
    assert_eq!(byte_offset_to_utf16_index("a😀b", 6), 4);
}

#[test]
fn test_numbers_binary_fraction_and_division() {
    assert!(is_exactly_representable_as_binary_fraction("0"));
    assert!(is_exactly_representable_as_binary_fraction("0.5"));
    assert!(is_exactly_representable_as_binary_fraction("0.25"));
    assert!(is_exactly_representable_as_binary_fraction("0.125"));
    assert!(is_exactly_representable_as_binary_fraction("1.5e2"));
    assert!(is_exactly_representable_as_binary_fraction("25e-2"));
    assert!(!is_exactly_representable_as_binary_fraction("0.1"));
    assert!(!is_exactly_representable_as_binary_fraction("0.3"));
    assert!(!is_exactly_representable_as_binary_fraction("0x10"));
    assert!(!is_exactly_representable_as_binary_fraction("1E2")); // uppercase E rejected
    assert!(!is_exactly_representable_as_binary_fraction("1e-999999999"));

    assert!(is_exactly_representable_integer_division(1.0, 2.0));
    assert!(is_exactly_representable_integer_division(3.0, 4.0));
    assert!(is_exactly_representable_integer_division(6.0, 3.0));
    assert!(!is_exactly_representable_integer_division(1.0, 3.0));
    assert!(!is_exactly_representable_integer_division(1.0, 0.0));
    assert!(!is_exactly_representable_integer_division(1.5, 2.0));
}

#[test]
fn test_collection_and_misc_helpers() {
    assert_eq!(last(&[1, 2, 3]), Some(&3));
    assert_eq!(last::<i32>(&[]), None);
    assert!(COLLECTION_CONSTRUCTOR.contains(&"Array"));
    assert!(COLLECTION_CONSTRUCTOR.contains(&"Map"));
    assert!(WRITING_METHODS.contains(&"push"));
    assert!(WRITING_METHODS.contains(&"add"));

    assert_eq!(remove_node_prefix_if_exists("node:fs.readFile"), "fs.readFile");
    assert_eq!(remove_node_prefix_if_exists("fs.readFile"), "fs.readFile");

    assert_eq!(
        expand_message("Hello {{name}}, {{x}}!", &[("name", "world"), ("x", "42")]),
        "Hello world, 42!"
    );
}
