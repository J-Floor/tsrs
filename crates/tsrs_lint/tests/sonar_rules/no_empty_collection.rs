use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_no_empty_collection() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "no-empty-collection",
        &[
            ValidCase::ts(
                r"
function foo() {
  const arr = [1, 2];
  arr.forEach(x => console.log(x));
}
",
            ),
            ValidCase::ts(
                r"
function foo() {
  const arr: number[] = [];
  arr.push(1);
  arr.forEach(x => console.log(x));
}
",
            ),
            ValidCase::ts(
                r"
function foo(arr: number[]) {
  arr.forEach(x => console.log(x));
}
",
            ),
            ValidCase::ts(
                r"
function foo() {
  const arr: number[] = [];
  arr[0] = 1;
  console.log(arr[0]);
}
",
            ),
        ],
        &[
            InvalidCase::ts(
                r"function foo() {
  const arr: number[] = [];
  arr.forEach(x => console.log(x));
}",
                vec![ExpectedError::at("reviewUsageOfIdentifier", 3, 3)],
            ),
            InvalidCase::ts(
                r"function foo() {
  const s = new Set<string>();
  for (const x of s) { console.log(x); }
}",
                vec![ExpectedError::at("reviewUsageOfIdentifier", 3, 19)],
            ),
            InvalidCase::ts(
                r"function foo() {
  const arr: number[] = [];
  console.log(arr[0]);
}",
                vec![ExpectedError::at("reviewUsageOfIdentifier", 3, 15)],
            ),
        ],
    );
}
