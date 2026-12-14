use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_no_nested_functions() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "no-nested-functions",
        &[
            ValidCase::ts(
                r"
      function f1() {
        function f2() {
            function f3() {

            }
        }
      }",
            ),
            ValidCase::ts(
                r"
      function f1() {
        function f2() {
          function f3() {
            function f4() {
              function f5() {

              }
            }
          }
        }
      }",
            ),
            ValidCase::ts(
                r#"
      describe("Foo", () => {
        describe("visiting", () => {
          describe("accept()", () => {
            it("throws an exception", () => {
              expect(() => "id").toThrowError("some error");
            });
          });
        });
      });"#,
            ),
            ValidCase::ts(
                r#"
      describe("Suite", () => {
        beforeEach(() => {
          setup();
        });
        describe("nested", () => {
          afterEach(() => {
            cleanup();
          });
          it("works", () => {
            expect(true).toBe(true);
          });
        });
      });"#,
            ),
            ValidCase::ts(
                r#"
      describe.only("focused suite", () => {
        test.skip("skipped test", () => {
          it.todo("todo test", () => {
            expect(true).toBe(true);
          });
        });
      });"#,
            ),
            ValidCase::ts(
                r#"
      describe("Suite", () => {
        it("test", () => {
          function helper1() {
            function helper2() {
              function helper3() {
                // This is fine - only 3 levels of regular functions
              }
            }
          }
        });
      });"#,
            ),
        ],
        &[
            InvalidCase::ts(
                r"
        function f1() {
          function f2() {
            function f3() {
              function f4() {
                function f5() {
                  function f6() {

                  }
                }
              }
            }
          }
        }",
                vec![ExpectedError::id("message")],
            ),
            InvalidCase::ts(
                r"
        function f1() {
            function f2() {
                function f3() {

                }
            }
        }",
                vec![ExpectedError::id("message")],
            )
            .with_options(r#"{"threshold":2}"#),
            InvalidCase::ts(
                r"function f1() {
//       ^^> {{Nesting +1}}
    function f2() {
//           ^^> {{Nesting +1}}
        function f3() {
//               ^^> {{Nesting +1}}
            function f4() {
//                   ^^> {{Nesting +1}}
                function f5() {
//                       ^^> {{Nesting +1}}
                    function f6() { // Noncompliant {{Refactor this code to not nest functions more than 5 levels deep.}}
//                           ^^
                    }
                }
            }
        }
    }
}
",
                vec![ExpectedError::at("message", 11, 30)],
            ),
        ],
    );
}
