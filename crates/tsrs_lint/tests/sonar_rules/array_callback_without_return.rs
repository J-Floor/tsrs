use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_array_callback_without_return() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "array-callback-without-return",
        &[
            ValidCase::ts("const arr = [1, 2]; arr.map(x => x * 2);"),
            ValidCase::ts("const obj = { map(_f: () => void) {} }; obj.map(function () {});"),
            ValidCase::ts("const arr = [1, 2]; arr.forEach(function () {});"),
            ValidCase::ts(
                r"
const arr = [1, 2];
arr.map(async (x) => { await Promise.resolve(x); });
",
            ),
            ValidCase::ts("Array.from([1], function (x) { return x + 1; });"),
            ValidCase::ts("const arr = [1, 2]; arr.map(x => { return x + 1; });"),
        ],
        &[
            InvalidCase::ts(
                "const arr = [1, 2];\narr.map(function(x) { x * 2; });",
                vec![ExpectedError::at("message", 2, 9)],
            ),
            InvalidCase::ts(
                r"const myArray = [1, 2];
myArray.every(function() {});
myArray.filter(function() {});
myArray.find(function() {});
myArray.findIndex(function() {});
myArray.map(function() {});
myArray.reduce(function() {});
myArray.reduceRight(function() {});
myArray.some(function() {});
myArray.sort(function() {});",
                vec![
                    ExpectedError::line("message", 2),
                    ExpectedError::line("message", 3),
                    ExpectedError::line("message", 4),
                    ExpectedError::line("message", 5),
                    ExpectedError::line("message", 6),
                    ExpectedError::line("message", 7),
                    ExpectedError::line("message", 8),
                    ExpectedError::line("message", 9),
                    ExpectedError::line("message", 10),
                ],
            ),
            InvalidCase::ts(
                "const arr = [1, 2];\nconst mapper = function () {};\narr.map(mapper);",
                vec![ExpectedError::at("message", 3, 9)],
            ),
            InvalidCase::ts(
                "Array.from([1, 2], () => {});",
                vec![ExpectedError::at("message", 1, 23)],
            ),
        ],
    );
}
