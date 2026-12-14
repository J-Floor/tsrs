use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_single_char_in_character_classes() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "single-char-in-character-classes",
        &[
            ValidCase::ts(r"/a[bc]d/"),
            ValidCase::ts(r"/[0-1]/"),
            ValidCase::ts(r"/[^abc]/"),
            ValidCase::ts(r"/[^a]/"),
            ValidCase::ts(r"/[[]/"),
            ValidCase::ts(r"/[{]/"),
            ValidCase::ts(r"/[(]/"),
            ValidCase::ts(r"/[.]/"),
            ValidCase::ts(r"/[?]/"),
            ValidCase::ts(r"/[+]/"),
            ValidCase::ts(r"/[*]/"),
            ValidCase::ts(r"/[$]/"),
            ValidCase::ts(r"/[^]/"),
            ValidCase::ts(r"/[\\]/"),
            ValidCase::ts(r"/[$\w]/"),
            ValidCase::ts(r"/[1-2[3]4-5]/"),
        ],
        &[
            InvalidCase::ts(r"/a[b]d/", vec![ExpectedError::at("issue", 1, 3)]),
            InvalidCase::ts(r"/[0]/", vec![ExpectedError::at("issue", 1, 2)]),
            InvalidCase::ts(r"/[\w]/", vec![ExpectedError::at("issue", 1, 2)]),
            InvalidCase::ts(r"/[\u2028]/", vec![ExpectedError::at("issue", 1, 2)]),
            InvalidCase::ts(r"/[\^]/", vec![ExpectedError::at("issue", 1, 2)]),
        ],
    );
}
