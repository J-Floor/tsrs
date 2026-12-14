use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_use_type_alias() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "use-type-alias",
        &[
            ValidCase::ts(
                r"
function f1(x: string | number) { return x; }
function f2(x: string | number) { return x; }
function f3(x: string | number) { return x; }
",
            ),
            ValidCase::ts(
                r"
function f1(x: string | null | undefined) { return x; }
function f2(x: string | null | undefined) { return x; }
function f3(x: string | null | undefined) { return x; }
",
            ),
            ValidCase::ts(
                r"
type MyAlias = string | number | boolean;
function f1(x: string | number | boolean) { return x; }
function f2(x: string | number | boolean) { return x; }
",
            ),
        ],
        &[
            InvalidCase::ts(
                r"function f1(x: string | number | boolean) { return x; }
function f2(x: boolean | string | number) { return x; }
function f3(x: number | boolean | string) { return x; }",
                vec![ExpectedError::at("unionType", 1, 16)],
            ),
            InvalidCase::ts(
                r"function g1(x: { a: number } & { b: string } & { c: boolean }) { return x; }
function g2(x: { a: number } & { b: string } & { c: boolean }) { return x; }
function g3(x: { a: number } & { b: string } & { c: boolean }) { return x; }",
                vec![ExpectedError::at("intersectionType", 1, 16)],
            ),
        ],
    );
}
