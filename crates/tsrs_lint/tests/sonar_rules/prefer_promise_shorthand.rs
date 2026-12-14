use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_prefer_promise_shorthand() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "prefer-promise-shorthand",
        &[
            ValidCase::ts(
                r#"let fulfilledPromise = new Promise(resolve => { resolve(calc(42));  console.log("foo"); });"#,
            ),
            ValidCase::ts("let fulfilledPromise = Promise.resolve(42);"),
            ValidCase::ts("let fulfilledPromise = Promise.reject('fail');"),
            ValidCase::ts(
                "function calc(x:number): number { return x * 2; }\nlet somePromise = new Promise(() => { calc(42); });",
            ),
        ],
        &[
            InvalidCase::ts(
                "\n      let fulfilledPromise = new Promise(resolve => resolve(calc(42)));\n      ",
                vec![
                    ExpectedError::at("promiseAction", 2, 34)
                        .with_suggestions(vec!["suggestPromiseAction"]),
                ],
            ),
            InvalidCase::ts(
                "let rejectedPromise = new Promise((resolve, reject) => reject(new Error('fail')));",
                vec![
                    ExpectedError::id("promiseAction")
                        .with_suggestions(vec!["suggestPromiseAction"]),
                ],
            ),
            InvalidCase::ts(
                "let rejectedPromise = new Promise((p1, p2) => p2(new Error('fail')));",
                vec![
                    ExpectedError::id("promiseAction")
                        .with_suggestions(vec!["suggestPromiseAction"]),
                ],
            ),
            InvalidCase::ts(
                "new Promise(resolve => resolve(calc(42)));",
                vec![
                    ExpectedError::id("promiseAction")
                        .with_suggestions(vec!["suggestPromiseAction"]),
                ],
            ),
            InvalidCase::ts(
                "new Promise((resolve, reject) => reject(new Error('fail')));",
                vec![
                    ExpectedError::id("promiseAction")
                        .with_suggestions(vec!["suggestPromiseAction"]),
                ],
            ),
        ],
    );
}
