use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_prefer_single_boolean_return() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "prefer-single-boolean-return",
        &[
            ValidCase::ts(
                "function f(a: boolean, b: boolean) { if (a) return true; else if (b) return false; return true; }",
            ),
            ValidCase::ts(
                "function f(a: boolean, b: boolean) { if (a) return true; if (b) return true; return false; }",
            ),
            ValidCase::ts(
                "function f(a: boolean) { if (a) { console.log(1); return true; } return false; }",
            ),
        ],
        &[
            InvalidCase::ts(
                r"function f(x: number) {
  if (x > 0) {
    return true;
  } else {
    return false;
  }
}",
                vec![
                    ExpectedError::at("replaceIfThenElseByReturn", 2, 3)
                        .with_suggestions(vec!["suggest"]),
                ],
            ),
            InvalidCase::ts(
                r"function f(x: number) {
  if (x) {
    return true;
  }
  return false;
}",
                vec![
                    ExpectedError::at("replaceIfThenElseByReturn", 2, 3)
                        .with_suggestions(vec!["suggestCast", "suggestBoolean"]),
                ],
            ),
            InvalidCase::ts(
                r"function f(x: number) {
  if (x) {
    return false;
  }
  return true;
}",
                vec![
                    ExpectedError::at("replaceIfThenElseByReturn", 2, 3)
                        .with_suggestions(vec!["suggest"]),
                ],
            ),
            InvalidCase::ts(
                r"function f(x: number) {
  if (x) {
    // comment suppresses suggestions
    return true;
  }
  return false;
}",
                vec![ExpectedError::at("replaceIfThenElseByReturn", 2, 3).with_suggestions(vec![])],
            ),
        ],
    );
}
