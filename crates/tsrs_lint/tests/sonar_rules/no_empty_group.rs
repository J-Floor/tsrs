use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_no_empty_group() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "no-empty-group",
        &[
            ValidCase::ts(r"/\(\)/"),
            ValidCase::ts(r"/(a)/"),
            ValidCase::ts(r"/(a|)/"),
            ValidCase::ts(r"/(a|b)/"),
            ValidCase::ts(r"/(d+)/"),
        ],
        &[
            InvalidCase::ts(r"/()/", vec![ExpectedError::at("message", 1, 2)]),
            InvalidCase::ts(
                r#"new RegExp("\u{000000000061}()")"#,
                vec![ExpectedError::at("message", 1, 29)],
            ),
            InvalidCase::ts(r"/(|)/", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"/(?:)/", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"new RegExp('')", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"new RegExp('\u0009(|)')", vec![ExpectedError::at("message", 1, 19)]),
            InvalidCase::ts(r"new RegExp('\t(|)')", vec![ExpectedError::at("message", 1, 15)]),
            InvalidCase::ts(r"new RegExp('\n(|)')", vec![ExpectedError::at("message", 1, 16)]),
        ],
    );
}
