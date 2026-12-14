use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_no_inverted_boolean_check() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "no-inverted-boolean-check",
        &[
            ValidCase::ts("if (a != b) {}"),
            ValidCase::ts("if (!(a && b)) {}"),
            ValidCase::ts("if (!a) {}"),
            ValidCase::ts("if (!(a in b)) {}"),
        ],
        &[
            InvalidCase::ts(
                "if (!(a === b)) {}",
                vec![
                    ExpectedError::at("useOppositeOperator", 1, 5)
                        .with_description("Use the opposite operator (!==) instead.")
                        .with_suggestions(vec!["suggestOperationInversion"]),
                ],
            ),
            InvalidCase::ts(
                "if (!(a < b)) {}",
                vec![
                    ExpectedError::at("useOppositeOperator", 1, 5)
                        .with_description("Use the opposite operator (>=) instead.")
                        .with_suggestions(vec!["suggestOperationInversion"]),
                ],
            ),
            InvalidCase::ts(
                "const x = !!(a != b);",
                vec![
                    ExpectedError::at("useOppositeOperator", 1, 12)
                        .with_description("Use the opposite operator (==) instead.")
                        .with_suggestions(vec!["suggestOperationInversion"]),
                ],
            ),
        ],
    );
}
