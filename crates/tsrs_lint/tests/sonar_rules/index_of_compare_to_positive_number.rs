use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_index_of_compare_to_positive_number() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "index-of-compare-to-positive-number",
        &[
            ValidCase::ts(r#"declare const a: string[]; a.indexOf("str", 1) > 0;"#),
            ValidCase::ts(r#"declare const a: string[]; a.indexOf("str") > -1;"#),
            ValidCase::ts(r#""str".indexOf("str") > 0;"#),
            ValidCase::ts(r"[].indexOf(1) >= 0;"),
            ValidCase::ts(
                r#"declare const xsOpt: string[] | undefined; xsOpt?.indexOf("str") > 0;"#,
            ),
        ],
        &[
            InvalidCase::ts(
                r#"[].indexOf("str") > 0;"#,
                vec![ExpectedError::at("considerIncludes", 1, 1)],
            ),
            InvalidCase::ts(
                r"(new Array()).indexOf(1) > 0;",
                vec![ExpectedError::at("considerIncludes", 1, 1)],
            ),
            InvalidCase::ts(
                r#"const xs = ["a"]; (xs.indexOf("a")) > (0x0);"#,
                vec![ExpectedError::at("considerIncludes", 1, 19)],
            ),
        ],
    );
}
