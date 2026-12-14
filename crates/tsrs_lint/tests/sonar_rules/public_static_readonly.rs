use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_public_static_readonly() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "public-static-readonly",
        &[
            ValidCase::ts("class C { static readonly x = 1; }"),
            ValidCase::ts("class C { private static x = 1; protected static y = 2; }"),
            ValidCase::ts("class C { x = 1; }"),
            ValidCase::new("class C { static x = 1; }", "file.js"),
        ],
        &[
            InvalidCase::ts(
                "class C {\n  static x = 1;\n}",
                vec![ExpectedError::at("message", 2, 10).with_suggestions(vec!["fix"])],
            ),
            InvalidCase::ts(
                "class C {\n  public static y = 2;\n}",
                vec![ExpectedError::at("message", 2, 17).with_suggestions(vec!["fix"])],
            ),
            InvalidCase::ts(
                "class C {\n  static #z = 3;\n}",
                vec![ExpectedError::at("message", 2, 10).with_suggestions(vec!["fix"])],
            ),
        ],
    );
}
