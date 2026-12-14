use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_empty_string_repetition() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "empty-string-repetition",
        &[
            ValidCase::ts(r"/x*|/"),
            ValidCase::ts(r"/x*/"),
            ValidCase::ts(r"/x?/"),
            ValidCase::ts(r"/(?:x|y)*/"),
            ValidCase::ts(r"/(?:x+)+/"),
            ValidCase::ts(r"/(?:x+)*/"),
            ValidCase::ts(r"/(?:x+)?/"),
            ValidCase::ts(r"/((x+))*/"),
        ],
        &[
            InvalidCase::ts(r"/(?:)*/", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"/(?:)?/", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"/(?:)+/", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"/()*/", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"/()?/", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"/()+/", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"/xyz|(?:)*/", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"/(?:|x)*/", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"/(?:x|)*/", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r#"/(?:x|y*)*"/"#, vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"/(?:x*|y*)*/", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"/(?:x?|y*)*/", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"/(?:x*)*/", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"/(?:x?)*/", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"/(?:x*)?/", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"/(?:x?)?/", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"/(?:x*)+/", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"/(?:x?)+/", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"/(x*)*/", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"/((x*))*/", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"/(?:x*y*)*/", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r#"/(?:())*"/"#, vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"/(?:(?:))*/", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"/(())*/", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"/(()x*)*/", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"/(()|x)*/", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"/($)*/", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"/(\b)*/", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"/((?!x))*/", vec![ExpectedError::id("message")]),
        ],
    );
}
