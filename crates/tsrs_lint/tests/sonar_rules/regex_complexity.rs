use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_regex_complexity() {
    let dir = minimal_fixture_dir();
    let t0 = r#"{"threshold": 0}"#;
    let t1 = r#"{"threshold": 1}"#;
    run_rule_tester(
        &dir,
        "regex-complexity",
        &[
            ValidCase::ts(
                r"
declare function isString(x: unknown): x is string;
let regex: unknown;
if (isString(regex)) {
  regex = new RegExp('^' + regex + '$');
}
",
            ),
            ValidCase::ts(r"/ /").with_options(t0),
            ValidCase::ts(r"/abc/").with_options(t0),
            ValidCase::ts(r"/^abc$/").with_options(t0),
            ValidCase::ts(r"/(?:abc)/").with_options(t0),
            ValidCase::ts(r"/(abc)/").with_options(t0),
            ValidCase::ts(r"/\w.u/").with_options(t0),
            ValidCase::ts(r"RegExp('abc')").with_options(t0),
            ValidCase::ts(r"new RegExp('abc')").with_options(t0),
            ValidCase::ts("RegExp(`abc`)").with_options(t0),
            ValidCase::ts(r"RegExp('[malformed')").with_options(t0),
            ValidCase::ts(r"RegExp(123 as any)").with_options(t0),
            ValidCase::ts(r"declare const unknownVar: string; RegExp(unknownVar)").with_options(t0),
            ValidCase::ts(r"let uninitialized: any; RegExp(uninitialized)").with_options(t0),
        ],
        &[
            InvalidCase::ts(r"/(?<=abc)/", vec![ExpectedError::at("message", 1, 1)])
                .with_options(t0),
            InvalidCase::ts(r"/[a-z0-9]/", vec![ExpectedError::at("message", 1, 1)])
                .with_options(t0),
            InvalidCase::ts(r"/x*/", vec![ExpectedError::at("message", 1, 1)]).with_options(t0),
            InvalidCase::ts(r"/x{1,2}/", vec![ExpectedError::at("message", 1, 1)])
                .with_options(t0),
            InvalidCase::ts(r"/(?:abc)*/", vec![ExpectedError::id("message")]).with_options(t0),
            InvalidCase::ts(r"/((?:abc)*)?/", vec![ExpectedError::id("message")]).with_options(t0),
            InvalidCase::ts(r"/a|b/", vec![ExpectedError::at("message", 1, 1)]).with_options(t0),
            InvalidCase::ts(r"/a|b|c/", vec![ExpectedError::at("message", 1, 1)]).with_options(t0),
            InvalidCase::ts(r"/(?:a|b|c)*/", vec![ExpectedError::at("message", 1, 1)])
                .with_options(t0),
            InvalidCase::ts(r"/(foo)\1/", vec![ExpectedError::at("message", 1, 1)])
                .with_options(t0),
            InvalidCase::ts(r"RegExp('x*')", vec![ExpectedError::at("message", 1, 8)])
                .with_options(t0),
            InvalidCase::ts(r"new RegExp('x*')", vec![ExpectedError::at("message", 1, 12)])
                .with_options(t0),
            InvalidCase::ts("RegExp(`x*`)", vec![ExpectedError::id("message")]).with_options(t0),
            InvalidCase::ts(r"RegExp('x*' + 'y*')", vec![ExpectedError::id("message")])
                .with_options(t1),
            InvalidCase::ts(
                "\n        const part1 = 'x*' + 'y*';\n        const part2 = 'a*' + 'b*';\n        RegExp(part1 + part2);\n      ",
                vec![ExpectedError::at("message", 2, 23), ExpectedError::at("message", 3, 23)],
            )
            .with_options(t1),
            InvalidCase::ts(r"'str'.search('x*')", vec![ExpectedError::at("message", 1, 14)])
                .with_options(t0),
            InvalidCase::ts(
                r"/^(?:(?:31(\/|-|\.)(?:0?[13578]|1[02]))\1|(?:(?:29|30)(\/|-|\.)(?:0?[13-9]|1[0-2])\2))(?:(?:1[6-9]|[2-9]\d)?\d{2})$|^(?:29(\/|-|.)0?2\3(?:(?:(?:1[6-9]|[2-9]\d)?(?:0[48]|[2468][048]|[13579][26])|(?:(?:16|[2468][048]|[3579][26])00))))$|^(?:0?[1-9]|1\d|2[0-8])(\/|-|\.)(?:(?:0?[1-9])|(?:1[0-2]))\4(?:(?:1[6-9]|[2-9]\d)?\d{2})$/",
                vec![ExpectedError::id("message")],
            ),
        ],
    );
}
