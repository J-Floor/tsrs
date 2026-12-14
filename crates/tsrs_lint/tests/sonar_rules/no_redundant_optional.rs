use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_no_redundant_optional() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "no-redundant-optional",
        &[
            ValidCase::ts("interface A { x?: string; y: string | undefined; }"),
            ValidCase::ts("interface A { x?: undefined; }"),
            ValidCase::ts("class C { x?: number; y: number | undefined; }"),
            ValidCase::ts("interface A { x?: Map<string, number | undefined>; }"),
        ],
        &[
            InvalidCase::ts(
                "interface A {\n  x?: string | undefined;\n}",
                vec![
                    ExpectedError::at("redundantUndefinedType", 2, 4)
                        .with_suggestions(vec!["removeUndefined"]),
                ],
            ),
            InvalidCase::ts(
                "interface A {\n  x?: (number | undefined);\n}",
                vec![
                    ExpectedError::at("redundantUndefinedType", 2, 4)
                        .with_suggestions(vec!["removeUndefined"]),
                ],
            ),
            InvalidCase::ts(
                "interface A {\n  x?: string | number | undefined;\n}",
                vec![
                    ExpectedError::at("redundantUndefinedType", 2, 4)
                        .with_suggestions(vec!["removeUndefined"]),
                ],
            ),
            InvalidCase::ts(
                "type MaybeStr = string | undefined;\ninterface A {\n  x?: MaybeStr;\n}",
                vec![ExpectedError::at("undefinedInAnnotation", 3, 4)],
            ),
            InvalidCase::ts(
                "class C {\n  x?: boolean | undefined;\n}",
                vec![
                    ExpectedError::at("redundantUndefinedType", 2, 4)
                        .with_suggestions(vec!["removeUndefined"]),
                ],
            ),
        ],
    );
}
