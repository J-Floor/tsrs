use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_no_selector_parameter() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "no-selector-parameter",
        &[
            ValidCase::ts("function format(flag: boolean) { return flag ? 'Yes' : 'No'; }"),
            ValidCase::ts(
                "function foo(flag: boolean) { const x = 1; if (flag) { console.log(x); } else { console.log(2); } }",
            ),
            ValidCase::ts(
                "function foo(flag: boolean) { if (flag) { console.log('only then'); } }",
            ),
            ValidCase::ts(
                "const obj = { onChange(flag: boolean) { if (flag) { console.log(1); } else { console.log(2); } } };",
            ),
            ValidCase::ts(
                "declare function register(cb: (flag: boolean) => void): void;\nregister((flag: boolean) => { if (flag) { console.log(1); } else { console.log(2); } });",
            ),
            ValidCase::ts(
                "function foo({ flag }: { flag: boolean }) { if (flag) { console.log(1); } else { console.log(2); } }",
            ),
        ],
        &[
            InvalidCase::ts(
                r"function doAction(flag: boolean) {
  if (flag) {
    console.log('a');
  } else {
    console.log('b');
  }
}",
                vec![ExpectedError::at("message", 2, 7)],
            ),
            InvalidCase::ts(
                r"function doAction(flag: boolean) {
  return flag ? console.log('a') : console.log('b');
}",
                vec![ExpectedError::at("message", 2, 10)],
            ),
        ],
    );
}
