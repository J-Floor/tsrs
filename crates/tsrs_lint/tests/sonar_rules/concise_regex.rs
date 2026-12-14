use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_concise_regex() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "concise-regex",
        &[
            ValidCase::ts(r"/[x]/"),
            ValidCase::ts(r"/[12]/"),
            ValidCase::ts(r"/[1234]/"),
            ValidCase::ts(r"/[1-9abc]/"),
            ValidCase::ts(r"/[1-9a-bAB]/"),
            ValidCase::ts(r"/[1-9a-bA-Z!]/"),
            ValidCase::ts(r"/x?/"),
            ValidCase::ts(r"/x*/"),
            ValidCase::ts(r"/x+/"),
            ValidCase::ts(r"/x{2}/"),
            ValidCase::ts(r"/[\s\S]/"),
        ],
        &[
            InvalidCase::ts(r"/[\s\S]/s", vec![ExpectedError::at("message", 1, 2)]),
            InvalidCase::ts(r"/[\d\D]/", vec![ExpectedError::at("message", 1, 2)]),
            InvalidCase::ts(r"/[\w\W]/", vec![ExpectedError::at("message", 1, 2)]),
            InvalidCase::ts(r"/[0-9]/", vec![ExpectedError::at("message", 1, 2)]),
            InvalidCase::ts(r"/[^0-9]/", vec![ExpectedError::at("message", 1, 2)]),
            InvalidCase::ts(r"/[A-Za-z0-9_]/", vec![ExpectedError::at("message", 1, 2)]),
            InvalidCase::ts(r"/[0-9_A-Za-z]/", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"/[^A-Za-z0-9_]/", vec![ExpectedError::at("message", 1, 2)]),
            InvalidCase::ts(r"/[^0-9_A-Za-z]/", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"/x{0,1}/", vec![ExpectedError::at("message", 1, 2)]),
            InvalidCase::ts(r"/x{0,1}?/", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"/x{0,}/", vec![ExpectedError::at("message", 1, 2)]),
            InvalidCase::ts(r"/(x\w+){0}/", vec![ExpectedError::at("message", 1, 2)]),
            InvalidCase::ts(r"/x{0,0}/", vec![ExpectedError::at("message", 1, 2)]),
            InvalidCase::ts(r"/(x\w+){1}/", vec![ExpectedError::at("message", 1, 2)]),
            InvalidCase::ts(r"/x{1,1}/", vec![ExpectedError::at("message", 1, 2)]),
            InvalidCase::ts(r"/x{0,}?/", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"/x{1,}/", vec![ExpectedError::at("message", 1, 2)]),
            InvalidCase::ts(r"/x{1,}?/", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"/x{2,2}/", vec![ExpectedError::at("message", 1, 2)]),
            InvalidCase::ts(r"/x{2,2}?/", vec![ExpectedError::id("message")]),
        ],
    );
}
