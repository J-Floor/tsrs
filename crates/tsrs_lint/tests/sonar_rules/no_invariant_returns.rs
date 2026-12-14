use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_no_invariant_returns() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "no-invariant-returns",
        &[
            ValidCase::ts("function f(c: boolean) { if (c) return 1; return 2; }"),
            ValidCase::ts("function f(c: boolean) { if (c) return 1; }"),
            ValidCase::ts(
                r"
function f(c: boolean) {
  if (c) {
    console.log('a');
    return 1;
  } else {
    console.log('b');
    return 1;
  }
}
",
            ),
            ValidCase::ts(
                r"
function f(c: boolean) {
  if (c) { throw new Error('boom'); }
  if (c) { return 1; }
  return 1;
}
",
            ),
            ValidCase::ts(
                r"
function f(c: boolean) {
  let x = 1;
  if (c) {
    x = 2;
    return x;
  }
  return x;
}
",
            ),
        ],
        &[
            InvalidCase::ts(
                r"function f(c: boolean) {
  if (c) {
    return 1;
  }
  return 1;
}",
                vec![ExpectedError::at("message", 1, 10)],
            ),
            InvalidCase::ts(
                r"function f(c: boolean) {
  const x = 42;
  if (c) {
    return x;
  }
  return x;
}",
                vec![ExpectedError::at("message", 1, 10)],
            ),
            InvalidCase::ts(
                r"const fn = (c: boolean) => {
  if (c) {
    return -1;
  }
  return -1;
};",
                vec![ExpectedError::at("message", 1, 25)],
            ),
            InvalidCase::ts(
                r"function f(c: boolean) {
  switch (c) {
    case true: return 'same';
    default: return 'same';
  }
}",
                vec![ExpectedError::at("message", 1, 10)],
            ),
        ],
    );
}
