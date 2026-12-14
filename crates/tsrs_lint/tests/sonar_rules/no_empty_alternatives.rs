use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_no_empty_alternatives() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "no-empty-alternatives",
        &[
            ValidCase::ts(r"/a/"),
            ValidCase::ts(r"/()/"),
            ValidCase::ts(r"/(?:)/"),
            ValidCase::ts(r"/a|b/"),
            ValidCase::ts(r"/a|b|c/"),
            ValidCase::ts(r"/(a|)/,/(?:a|)/"),
        ],
        &[
            InvalidCase::ts(
                r"/|/",
                vec![ExpectedError::at("message", 1, 2), ExpectedError::at("message", 1, 2)],
            ),
            InvalidCase::ts(r"/a|/", vec![ExpectedError::at("message", 1, 3)]),
            InvalidCase::ts(r"/|a/", vec![ExpectedError::at("message", 1, 2)]),
            InvalidCase::ts(r"/a|b|/", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"/a||b/", vec![ExpectedError::id("message")]),
            InvalidCase::ts(
                r"/||/",
                vec![
                    ExpectedError::id("message"),
                    ExpectedError::id("message"),
                    ExpectedError::id("message"),
                ],
            ),
            InvalidCase::ts(r"/(|)/", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"/(?:|)/;", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"/(a|)?/", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"/(a|)*/", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"/(a|){1,3}/", vec![ExpectedError::id("message")]),
            InvalidCase::ts(
                r"new RegExp('|')",
                vec![ExpectedError::at("message", 1, 13), ExpectedError::at("message", 1, 13)],
            ),
            InvalidCase::ts(r"new RegExp('a\n(|)')", vec![ExpectedError::at("message", 1, 18)]),
        ],
    );
}
