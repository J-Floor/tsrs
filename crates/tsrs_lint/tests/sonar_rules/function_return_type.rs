use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_function_return_type() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "function-return-type",
        &[
            ValidCase::ts("function foo() {}"),
            ValidCase::ts(
                "function foo(cond: boolean) { if (cond) { return 42; } else { return 24; } }",
            ),
            ValidCase::ts(
                "function foo(cond: boolean) { if (cond) { return 42; } else { return null; } }",
            ),
            ValidCase::ts(
                "function foo(cond: boolean) { if (cond) { return true; } return 'error'; }",
            ),
            ValidCase::ts(
                r"
/** @returns {number | string} */
function foo(cond: boolean) {
  if (cond) { return 42; }
  return 'str';
}
",
            ),
            ValidCase::ts(
                r"
class Builder {
  step(cond: boolean) {
    if (cond) { return this; }
    return 42;
  }
}
",
            ),
        ],
        &[
            InvalidCase::ts(
                r"function foo(cond: boolean) {
  if (cond) {
    return 42;
  }
  return 'str';
}",
                vec![ExpectedError::at("differentReturnTypes", 1, 10)],
            ),
            InvalidCase::ts(
                r"const fn = (cond: boolean) => {
  if (cond) {
    return [1, 2];
  }
  return { a: 1 };
};",
                vec![ExpectedError::at("differentReturnTypes", 1, 28)],
            ),
            InvalidCase::ts(
                r"class C {
  method(cond: boolean) {
    if (cond) { return () => {}; }
    return 123;
  }
}",
                vec![ExpectedError::at("differentReturnTypes", 2, 3)],
            ),
        ],
    );
}
