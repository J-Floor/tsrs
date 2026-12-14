use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_single_character_alternation() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "single-character-alternation",
        &[
            ValidCase::ts(r"const str = 'abc123';"),
            ValidCase::ts(r"const str = /[abc]/;"),
            ValidCase::ts(r"const re = /ab|cd/;"),
            ValidCase::ts(r"const re = /a|\b|c/;"),
            ValidCase::ts(r"const re = /^|$/;"),
            ValidCase::ts(r"const re = /|/;"),
            ValidCase::ts(r"/(s)*/"),
        ],
        &[
            InvalidCase::ts(
                "\n          const re = /a|b|c/;\n        ",
                vec![ExpectedError::at("message", 2, 23)],
            ),
            InvalidCase::ts(r"const re = /a|(b|c)/;", vec![ExpectedError::at("message", 1, 15)]),
            InvalidCase::ts(r"const re = /abcd|(e|f)gh/;", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"const re = /(a|b|c)*/;", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"const re = /(?:a|b)/;", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"const re = /a(?=b|c)/;", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"const re = /a(?!b|c)/;", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"const re = /(?<=a|b)c/;", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"const re = /(?<!a|b)c/;", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"const re = /d|x/;", vec![ExpectedError::id("message")]),
            InvalidCase::ts("const re = /ሴ|𒍅/u;", vec![ExpectedError::id("message")]),
        ],
    );
}
