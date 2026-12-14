use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_no_identical_functions() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "no-identical-functions",
        &[
            ValidCase::ts(
                r#"
      function foo() {
        console.log("Hello");
        console.log("World");
        return 42;
      }

      function bar() {
        if (x) {
          console.log("Hello");
        }
        return 42;
      }"#,
            ),
            ValidCase::ts(
                r#"
      function foo() {
        console.log("Hello");
        return 42;
      }

      function bar() {
        console.log("Hello");
        return 42;
      }"#,
            ),
            ValidCase::ts(
                r"
      let foo = (a, b) => {
        [
          a,
          b
        ]
      }

      let bar = (a, b) => (
        [
          a,
          b
        ]
      )
      ",
            ),
            ValidCase::ts(
                r#"
      class Foo {
        foo() {
          console.log("Hello");
          console.log("World");
          return 42;
        }
        bar() {
          console.log("Hello");
          console.log("World");
          return 42;
        }
      }"#,
            )
            .with_options("[4]"),
        ],
        &[
            InvalidCase::ts(
                r#"
      function foo() {
        console.log("Hello");
        console.log("World");
        return 42;
      }

      function bar() {
        console.log("Hello");
        console.log("World");
        return 42;
      }"#,
                vec![ExpectedError::line("identicalFunctions", 8)],
            ),
            InvalidCase::ts(
                r#"
      function foo() {
        console.log("Hello");
        console.log("World");
        return 42;
      }

      let funcExpression = function () { // Noncompliant
        console.log("Hello");
        console.log("World");
        return 42;
      }

      let arrowFunction = () => { // Noncompliant
        console.log("Hello");
        console.log("World");
        return 42;
      }

      class A {
        constructor() { // Noncompliant
          console.log("Hello");
          console.log("World");
          return 42;
        }

        method() { // Noncompliant
          console.log("Hello");
          console.log("World");
          return 42;
        }

        set setter(p) { // Noncompliant
          console.log("Hello");
          console.log("World");
          return 42;
        }

        get getter() { // Noncompliant
          console.log("Hello");
          console.log("World");
          return 42;
        }
      }

      async function asyncFunction() { // Noncompliant
        console.log("Hello");
        console.log("World");
        return 42;
      }

      let asyncExpression = async function () { // Noncompliant
        console.log("Hello");
        console.log("World");
        return 42;
      }"#,
                vec![
                    ExpectedError::line("identicalFunctions", 8),
                    ExpectedError::line("identicalFunctions", 14),
                    ExpectedError::at("identicalFunctions", 21, 9),
                    ExpectedError::at("identicalFunctions", 27, 9),
                    ExpectedError::at("identicalFunctions", 33, 13),
                    ExpectedError::at("identicalFunctions", 39, 13),
                    ExpectedError::at("identicalFunctions", 46, 22),
                    ExpectedError::at("identicalFunctions", 52, 35),
                ],
            ),
            InvalidCase::ts(
                r"
        function foo(a, b) {
          a += b; b -= a; return {
            b
          };
        }
        function bar(a, b) {
          a += b; b -= a; return {
            b
          };
        }
      ",
                vec![ExpectedError::line("identicalFunctions", 7)],
            )
            .with_options("[3]"),
            InvalidCase::ts(
                r"
        function foo(a) {
          try {
            return a;
          } catch {
            return 2 * a;
          }
        }
        function bar(a) {
          try {
            return a;
          } catch {
            return 2 * a;
          }
        }
      ",
                vec![ExpectedError::line("identicalFunctions", 9)],
            )
            .with_options("[3]"),
            InvalidCase::ts(
                r#"
        class Foo {
          foo() {
            console.log("Hello");
            console.log("World");
            return 42;
          }
          bar() {
            console.log("Hello");
            console.log("World");
            return 42;
          }
        }
      "#,
                vec![ExpectedError::line("identicalFunctions", 8)],
            ),
            InvalidCase::ts(
                r#"
        const foo = () => {
          console.log("Hello");
          console.log("World");
          return 42;
        };
        const bar = () => {
          console.log("Hello");
          console.log("World");
          return 42;
        };
      "#,
                vec![ExpectedError::line("identicalFunctions", 7)],
            ),
        ],
    );
}
