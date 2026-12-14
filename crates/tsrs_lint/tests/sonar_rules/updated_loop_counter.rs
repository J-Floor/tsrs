use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_updated_loop_counter() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "updated-loop-counter",
        &[
            ValidCase::ts("for (let i = 0; i < 10; i++) { console.log(i); }"),
            ValidCase::ts("for (let i = 0; i < 10; i++) { i++; }"),
            ValidCase::ts("for (let i = 0; i < 10; i++) { i += 2; }"),
            ValidCase::ts(
                r"
const arr = [1, 2, 3];
for (let i = 0; i < arr.length; i++) {
  arr.splice(i, 1);
  i = i - 1;
}
",
            ),
        ],
        &[
            InvalidCase::ts(
                r"for (let i = 0; i < 10; i++) {
  i = 5;
}",
                vec![ExpectedError::at("message", 2, 3)],
            ),
            InvalidCase::ts(
                r"for (let i = 0, j = 0; i < 10; i++, j++) {
  j = 10;
}",
                vec![ExpectedError::at("message", 2, 3)],
            ),
        ],
    );
}
