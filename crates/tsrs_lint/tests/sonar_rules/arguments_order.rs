use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_arguments_order() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "arguments-order",
        &[
            ValidCase::ts(
                r"
function divide(dividend: number, divisor: number) { return dividend / divisor; }
const dividend = 10, divisor = 2;
divide(dividend, divisor);
",
            ),
            ValidCase::ts(
                r"
function divide(dividend: number, divisor: number) { return dividend / divisor; }
const dividend = 10, divisor = 2;
if (dividend < divisor) {
  divide(divisor, dividend);
}
",
            ),
            ValidCase::ts(
                r"
function compare(a: number, b: number) { return a - b; }
const reverseCompare = (a: number, b: number) => compare(b, a);
",
            ),
            ValidCase::ts(
                r"
function draw(start: number, stop: number) { return start + stop; }
const start = 1, stop = 2;
const res = start < stop ? draw(start, stop) : draw(stop, start);
",
            ),
            ValidCase::ts(
                r"
function layout(left: number, right: number) { return left + right; }
const left = 1, right = 2;
const handlers = {
  rtl() { return layout(right, left); }
};
",
            ),
            ValidCase::ts(
                r"
function ff(a: number, b: number, c: number, d: number) { return a + b + c + d; }
const a = 1, b = 2, c = 3, d = 4;
ff(d, a, b, c);
",
            ),
            ValidCase::ts(
                r"
function mixed(foo: string, bar: number) { return foo + bar; }
const bar = 'x', foo = 1;
mixed(bar, foo);
",
            ),
        ],
        &[
            InvalidCase::ts(
                r"function divide(dividend: number, divisor: number) { return dividend / divisor; }
const dividend = 10, divisor = 2;
divide(divisor, dividend);",
                vec![ExpectedError::at("argumentsOrder", 3, 8)],
            ),
            InvalidCase::ts(
                r"class Box { constructor(width: number, height: number) {} }
const width = 10, height = 20;
new Box(height, width);",
                vec![ExpectedError::at("argumentsOrder", 3, 9)],
            ),
            InvalidCase::ts(
                r"function draw(start: number, stop: number) { return start + stop; }
const start = 1, stop = 2, legacy = true;
const res = legacy ? draw(stop, start) : draw(start, stop);",
                vec![ExpectedError::at("argumentsOrder", 3, 27)],
            ),
        ],
    );
}
