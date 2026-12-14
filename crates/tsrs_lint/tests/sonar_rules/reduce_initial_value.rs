use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_reduce_initial_value() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "reduce-initial-value",
        &[
            ValidCase::ts("function f(xs: number[]) { return xs.reduce((acc, x) => acc + x, 0); }"),
            ValidCase::ts("function f(x: any) { x.reduce(); x.reduce(42); }"),
        ],
        &[
            InvalidCase::ts(
                "function f(xs: number[]) {\n  return xs.reduce((acc, x) => acc + x);\n}",
                vec![ExpectedError::at("message", 2, 13)],
            ),
            InvalidCase::ts(
                "const xs = [1, 2, 3];\nxs.reduce((acc, x) => acc + x);",
                vec![ExpectedError::at("message", 2, 4)],
            ),
        ],
    );
}
