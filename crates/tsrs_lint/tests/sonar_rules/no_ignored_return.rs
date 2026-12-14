use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_no_ignored_return() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "no-ignored-return",
        &[
            ValidCase::ts("const a = [1, 2]; const b = a.map(x => x + 1);"),
            ValidCase::ts("const a = [1, 2]; a.forEach(x => console.log(x));"),
            ValidCase::ts("const a = [1, 2]; a.push(3);"),
            ValidCase::ts(r"'abc'.replace('a', () => 'b');"),
            ValidCase::ts(
                r"
const a = [1, 2];
let found = 0;
a.find(x => { found = x; return x > 1; });
",
            ),
            ValidCase::ts("declare const a: number[] | undefined; a?.map(x => x + 1);"),
        ],
        &[
            InvalidCase::ts(
                "const a = [1, 2];\na.map(x => x + 1);",
                vec![ExpectedError::at("useForEach", 2, 1)],
            ),
            InvalidCase::ts(
                "const a = [1, 2];\na.slice(0, 1);",
                vec![ExpectedError::at("returnValueMustBeUsed", 2, 1)],
            ),
            InvalidCase::ts(
                r"const s = 'hello';
s.trim();
Math.abs(-5);",
                vec![
                    ExpectedError::at("returnValueMustBeUsed", 2, 1),
                    ExpectedError::at("returnValueMustBeUsed", 3, 1),
                ],
            ),
        ],
    );
}
