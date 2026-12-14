use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_no_in_misuse() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "no-in-misuse",
        &[
            ValidCase::ts(r#"const dict = { a: 1 }; "a" in dict;"#),
            ValidCase::ts(r"const x = 'indexOf' in Array.prototype;"),
            ValidCase::ts(
                r"
const a = [1, 2];
for (let i = 0; i < a.length; i++) {
  if (i in a) {}
}
",
            ),
        ],
        &[
            InvalidCase::ts(
                r#""car" in Object.keys({ "car": 1 });"#,
                vec![
                    ExpectedError::at("inMisuse", 1, 1)
                        .with_suggestions(vec!["suggestIndexOf", "suggestIncludes"]),
                ],
            ),
            InvalidCase::ts(
                r#"let arr = ["a", "b", "c"];
"1" in arr;
1 in arr;
"b" in arr;"#,
                vec![
                    ExpectedError::line("inMisuse", 2)
                        .with_suggestions(vec!["suggestIndexOf", "suggestIncludes"]),
                    ExpectedError::line("inMisuse", 4)
                        .with_suggestions(vec!["suggestIndexOf", "suggestIncludes"]),
                ],
            ),
            InvalidCase::ts(
                r#"if ("bar" in ["foo", "bar", "baz"]) {}"#,
                vec![
                    ExpectedError::at("inMisuse", 1, 5)
                        .with_suggestions(vec!["suggestIndexOf", "suggestIncludes"]),
                ],
            ),
        ],
    );
}
