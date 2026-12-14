use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_prefer_while() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "prefer-while",
        &[
            ValidCase::ts("for (let i = 0; i < 10; i++) {}"),
            ValidCase::ts("for (; ; ) { break; }"),
            ValidCase::ts("let i = 0; for (i = 0; i < 10; ) { i++; }"),
            ValidCase::ts("let i = 0; for (; i < 10; i++) {}"),
        ],
        &[
            InvalidCase::ts(
                "let cond = true;\nfor (; cond; ) { break; }",
                vec![ExpectedError::at("replaceForWithWhileLoop", 2, 1)],
            ),
            InvalidCase::ts(
                "let cond = true;\nfor (; (cond); ) { break; }",
                vec![ExpectedError::at("replaceForWithWhileLoop", 2, 1)],
            ),
        ],
    );
}
