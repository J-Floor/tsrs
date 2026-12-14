use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_no_empty_after_reluctant() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "no-empty-after-reluctant",
        &[ValidCase::ts(
            r"
      /a*?x/;
      /a*?[abc]/;
      /|x|a*x/;
      ",
        )],
        &[
            InvalidCase::ts(r"/a*?$/", vec![ExpectedError::at("removeReluctance", 1, 2)]),
            InvalidCase::ts(r"/a*?x?/", vec![ExpectedError::id("fixReluctantQuantifier")]),
            InvalidCase::ts(r"/a*?x*/", vec![ExpectedError::id("fixReluctantQuantifier")]),
            InvalidCase::ts(
                r"/a{5,25}?/",
                vec![ExpectedError::id("fixReluctantQuantifier").with_description(
                    "Fix this reluctant quantifier that will only ever match 5 repetitions.",
                )],
            ),
            InvalidCase::ts(
                r"/a*?|a*?x?/",
                vec![
                    ExpectedError::at("fixReluctantQuantifier", 1, 2),
                    ExpectedError::at("fixReluctantQuantifier", 1, 6),
                ],
            ),
            InvalidCase::ts(
                r"/a+?(x)?/",
                vec![ExpectedError::id("fixReluctantQuantifier").with_description(
                    "Fix this reluctant quantifier that will only ever match 1 repetition.",
                )],
            ),
            InvalidCase::ts(r"/foo_a+?/", vec![ExpectedError::id("fixReluctantQuantifier")]),
        ],
    );
}
