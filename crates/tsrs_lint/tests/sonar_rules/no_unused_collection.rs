use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_no_unused_collection() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "no-unused-collection",
        &[
            ValidCase::ts("export const arr: number[] = []; arr.push(1);"),
            ValidCase::ts("function f() { const arr: number[] = []; arr.push(1); return arr; }"),
            ValidCase::ts("function f() { const arr: number[] = []; }"),
        ],
        &[
            InvalidCase::ts(
                r"function f() {
  const arr: number[] = [];
  arr.push(1);
  arr[0] = 2;
}",
                vec![ExpectedError::at("unusedCollection", 2, 9)],
            ),
            InvalidCase::ts(
                r"function f() {
  const m = new Map<string, number>();
  m.set('a', 1);
}",
                vec![ExpectedError::at("unusedCollection", 2, 9)],
            ),
        ],
    );
}
