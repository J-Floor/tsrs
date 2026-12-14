use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_no_all_duplicated_branches() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "no-all-duplicated-branches",
        &[
            ValidCase::ts("if (a) { first('const'); } else { first('var'); }"),
            ValidCase::ts("if (a) { first(); } else { second(); }"),
            ValidCase::ts("if (a) { first(); } else if (b) { first(); }"),
            ValidCase::ts("if (a) { first(); } else if (b) { second(); }"),
            ValidCase::ts("if (a) { second(); } else if (b) { first(); } else { first(); }"),
            ValidCase::ts("if (a) { first(); } else if (b) { second(); } else { first(); }"),
            ValidCase::ts("if (a) { first(); } else if (b) { first(); } else { second(); }"),
            ValidCase::ts("if (a) { first(); second(); } else { second(); first(); }"),
            ValidCase::ts("if (a) { first(); second(); } else { first(); third(); }"),
            ValidCase::ts("if (a) { first(); second(); } else { first(); }"),
            ValidCase::ts(
                "if (a) { first(); second(); } else if (b) { first(); second(); } else { first(); third(); }",
            ),
            ValidCase::ts(
                r"
      switch (a) {
        case 1:
          first();
          second();
          break;
        case 2:
        case 3:
          first();
          second();
      }",
            ),
            ValidCase::ts(
                r"
      switch (a) {
        case 1:
          first();
          second();
          break;
        case 3:
          first();
          second();
          break;
        default:
          third();
      }",
            ),
            ValidCase::ts(
                r"
      switch (a) {
        case 1:
          first();
          second();
          break;
        case 2:
          first();
          second();
          break;
        default:
      }",
            ),
            ValidCase::ts("a ? first : second;"),
            ValidCase::tsx(
                r"
      function render() {
        if (a) {
          return <p>foo</p>;
        } else {
          return <p>bar</p>;
        }
      }",
            ),
        ],
        &[
            InvalidCase::ts(
                "if (a) { first(); } else { first(); }",
                vec![ExpectedError::at("removeOrEditConditionalStructure", 1, 1)],
            ),
            InvalidCase::ts(
                "if (a) { first(); } else if (b) { first(); } else { first(); }",
                vec![ExpectedError::at("removeOrEditConditionalStructure", 1, 1)],
            ),
            InvalidCase::ts(
                "if (a) { first(); second(); } else { first(); second(); }",
                vec![ExpectedError::at("removeOrEditConditionalStructure", 1, 1)],
            ),
            InvalidCase::ts(
                "if (a) { first(); second(); } else if (b) { first(); second(); } else { first(); second(); }",
                vec![ExpectedError::at("removeOrEditConditionalStructure", 1, 1)],
            ),
            InvalidCase::ts(
                r"
      switch (a) {
        case 1:
          first();
          second();
          break;
        default:
          first();
          second();
      }",
                vec![ExpectedError::at("removeOrEditConditionalStructure", 2, 7)],
            ),
            InvalidCase::ts(
                r"
      switch (a) {
        case 1:
          first();
          second();
          break;
        case 2:
          first();
          second();
          break;
        default:
          first();
          second();
      }",
                vec![ExpectedError::at("removeOrEditConditionalStructure", 2, 7)],
            ),
            InvalidCase::ts(
                r"
      switch (a) {
        case 1:
          first();
          break;
        case 2:
          first();
          break;
        default:
          first();
      }",
                vec![ExpectedError::at("removeOrEditConditionalStructure", 2, 7)],
            ),
            InvalidCase::ts(
                r"
      switch (a) {
        case 1:
        case 2:
          first();
          second();
          break;
        case 3:
          first();
          second();
          break;
        default:
          first();
          second();
      }",
                vec![ExpectedError::at("removeOrEditConditionalStructure", 2, 7)],
            ),
            InvalidCase::ts(
                "a ? first : first;",
                vec![ExpectedError::at("returnsTheSameValue", 1, 1)],
            ),
            InvalidCase::ts(
                "a ? (first) : first;",
                vec![ExpectedError::at("returnsTheSameValue", 1, 1)],
            ),
        ],
    );
}
