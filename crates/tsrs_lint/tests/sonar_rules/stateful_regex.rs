use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_stateful_regex() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "stateful-regex",
        &[
            ValidCase::ts(r"/none/;"),
            ValidCase::ts(r"/unicode/u;"),
            ValidCase::ts(r"/global/g;"),
            ValidCase::ts(r"RegExp('none');"),
            ValidCase::ts(r"RegExp('global', 'g');"),
            ValidCase::ts(r"new RegExp('global', 'g');"),
            ValidCase::ts(r"/sticky/y;"),
            ValidCase::ts(r"RegExp('sticky', 'y');"),
            ValidCase::ts(r"new RegExp('sticky', 'y');"),
            ValidCase::ts(
                r"declare const condition: boolean, input: string; while (condition) {/foo/g.exec(input);}",
            ),
            ValidCase::ts(r"declare const input: string; while (() => /foo/g.exec(input)) {}"),
            ValidCase::ts(
                r"declare const input: string; const re = /foo/g; while (re.exec(input)) {}",
            ),
            ValidCase::ts(r"declare const input: string; while (/foo/u.exec(input)) {}"),
            ValidCase::ts(r"declare const input: string; while (RegExp('foo').exec(input)) {}"),
            ValidCase::ts("const re = /foo/;\nre.test('foo');\nre.test('bar');"),
            ValidCase::ts("const re = /foo/;\nre.exec('foo');\nre.exec('bar');"),
            ValidCase::ts("const re = /foo/g;\nre.test('foo');"),
            ValidCase::ts(
                "declare const input: string;\nconst re = /foo/g;\nre.test(input);\nre.test(input);",
            ),
            ValidCase::ts(
                "declare const input1: string, input2: string;\nconst re = /foo/g;\nre.test(input1);\nre.lastIndex = 0;\nre.test(input2);",
            ),
            ValidCase::ts(
                "const re = /foo/g;\nre.test('foo');\nre.test('');\nre.test('bar');\nconst re2 = /foo/g;\nre2.test('foo');\nre2.test(\"\");\nre2.test('bar');",
            ),
            ValidCase::ts(
                r"declare const input: string; while ((RegExp?.('foo', 'g')).exec(input)) {}",
            ),
        ],
        &[
            InvalidCase::ts(r"/globalsticky/gy;", vec![ExpectedError::at("globalShadowed", 1, 1)]),
            InvalidCase::ts(
                r"RegExp('globalsticky', 'gy');",
                vec![ExpectedError::id("globalShadowed")],
            ),
            InvalidCase::ts(
                r"new RegExp('globalsticky', 'gy');",
                vec![ExpectedError::id("globalShadowed")],
            ),
            InvalidCase::ts(
                r"while (/foo/g.exec('a')) {}",
                vec![ExpectedError::at("extractRegex", 1, 8)],
            ),
            InvalidCase::ts(
                r"do {} while (/foo/g.exec('a'));",
                vec![ExpectedError::id("extractRegex")],
            ),
            InvalidCase::ts(
                r"while ((/foo/g.exec('a')) !== null) {}",
                vec![ExpectedError::id("extractRegex")],
            ),
            InvalidCase::ts(
                r"while (RegExp('foo', 'g').exec('a')) {}",
                vec![ExpectedError::id("extractRegex")],
            ),
            InvalidCase::ts(
                r"while (new RegExp('foo', 'g').exec('a')) {}",
                vec![ExpectedError::id("extractRegex")],
            ),
            InvalidCase::ts(
                "\n        const re = /foo/g;\n        re.test('foo');\n        re.test('bar');\n      ",
                vec![ExpectedError::at("differentInputs", 2, 20)],
            ),
            InvalidCase::ts(
                "\n        const re = RegExp('foo', 'g');\n        re.test('foo');\n        re.test('bar');\n      ",
                vec![ExpectedError::id("differentInputs")],
            ),
            InvalidCase::ts(
                "\n        const re = new RegExp('foo', 'g');\n        re.test('foo');\n        re.test('bar');\n      ",
                vec![ExpectedError::id("differentInputs")],
            ),
            InvalidCase::ts(
                "\n        const re = /foo/g;\n        re.exec('foo');\n        re.exec('bar');\n      ",
                vec![ExpectedError::id("differentInputs")],
            ),
            InvalidCase::ts(
                r"while ({ [/foo/g.exec('a') as any]() {} }) {}",
                vec![ExpectedError::at("extractRegex", 1, 11)],
            ),
        ],
    );
}
