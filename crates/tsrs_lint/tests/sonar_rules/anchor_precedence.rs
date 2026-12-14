use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_anchor_precedence() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "anchor-precedence",
        &[
            ValidCase::ts(r"/^(?:a|b|c)$/"),
            ValidCase::ts(r"/(?:^a)|b|(?:c$)/"),
            ValidCase::ts(r"/^abc$/"),
            ValidCase::ts(r"/a|b|c/"),
            ValidCase::ts(r"/^a$|^b$|^c$/"),
            ValidCase::ts(r"/^a$|b|c/"),
            ValidCase::ts(r"/a|b|^c$/"),
            ValidCase::ts(r"/^a|^b$|c$/"),
            ValidCase::ts(r"/^a|^b|c$/"),
            ValidCase::ts(r"/^a|b$|c$/"),
            ValidCase::ts(r"/^a|^b|c/"),
            ValidCase::ts(r"/aa|bb|cc/"),
            ValidCase::ts(r"/^/"),
            ValidCase::ts(r"/^[abc]$/"),
            ValidCase::ts(r"/|/"),
            ValidCase::ts(r"/^\s+|\s+$/g"),
            ValidCase::ts(r"/^-+|-+$/g"),
            ValidCase::ts(r#"/^['"]|['"]$/g"#),
            ValidCase::ts(r"/^\/+|\/+$/g"),
            ValidCase::ts(r"/^http:\/\/|\.html$/"),
            ValidCase::ts(r"/^\s*|={3,}\s*$/"),
            ValidCase::ts(r"/^([a-f0-9]{40})|(?:ref: (refs\/.*))$/m"),
            ValidCase::ts(
                r#"declare const whitespace: string; new RegExp("^" + whitespace + "+|((?:^|[^\\\\])(?:\\\\.)*)" + whitespace + "+$", "g")"#,
            ),
        ],
        &[
            InvalidCase::ts(r"/^a|b|c$/", vec![ExpectedError::at("message", 1, 2)]),
            InvalidCase::ts(r"/^a|b|cd/", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"/a|b|c$/", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"/^a|(b|c)/", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"/(a|b)|c$/", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"/^a|b/", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"/a|b$/", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"/^active|warn-[1-4]|locked$/", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"/^index|examples\/|ptore2e\//", vec![ExpectedError::id("message")]),
            InvalidCase::ts(r"/.+(?:\r\n?|\n)|.*$/g", vec![ExpectedError::id("message")]),
            InvalidCase::ts(
                r"/^(?:mouse|pointer|contextmenu|drag|drop)|click/",
                vec![ExpectedError::id("message")],
            ),
            InvalidCase::ts(r"/\s\S| \t|\t |\s$/", vec![ExpectedError::id("message")]),
        ],
    );
}
