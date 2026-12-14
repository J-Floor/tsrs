use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_no_duplicated_branches() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "no-duplicated-branches",
        &[
            // no-duplicated-branches if
            ValidCase::ts(
                r"
      if (a) {
        first('const');
        first('foo');
      } else {
        first('var');
        first('foo');
      }",
            ),
            ValidCase::ts(
                r"
      if (a) {
        first();
      } else {
        first();
      }",
            ),
            ValidCase::ts(
                r"
      if (a) {
        first();
        first();
      } else {
        second();
        second();
      }",
            ),
            ValidCase::ts(
                r"
      if (a) {
        first();
        second();
      } else {
        second();
        first();
      }",
            ),
            ValidCase::ts(
                r"
      if (a) {
        first();
        second();
      } else {
        first();
        third();
      }",
            ),
            ValidCase::ts(
                r"
      if (a) {
        first();
        second();
      } else {
        first();
      }",
            ),
            ValidCase::ts(
                r"
      if(a == 1) {
        doSomething();  //no issue, usually this is done on purpose to increase the readability
      } else if (a == 2) {
        doSomethingElse();
      } else {
        doSomething();
      }",
            ),
            // no-duplicated-branches switch
            ValidCase::ts(
                r"
      function foo() {
        switch (a) {
          case 1:
            return first();
          default:
            return first();
        }
      }",
            ),
            ValidCase::ts(
                r"
      switch (a) {
        case 1: {
          // comment
          break;
        }
        case 2: {
          // comment
          break;
        }
      }",
            ),
            ValidCase::ts(
                r"
      switch (a) {
        case 1:
          first();
          second();
          break;
        default:
          second();
          first();
      }",
            ),
            ValidCase::ts(
                r"
      switch (a) {
        case 1:
          first();
          second();
          break;
        case 2:
          third();
      }",
            ),
        ],
        &[
            // no-duplicated-branches if
            InvalidCase::ts(
                r"
      if (a) {
        first();
        second();
      } else {
        first();
        second();
      }",
                vec![ExpectedError::at("sameConditionalBlock", 5, 14)],
            ),
            InvalidCase::ts(
                r"
      if (a) {
        first();
        second();
      } else if (b) {
        first();
        second();
      }",
                vec![ExpectedError::line("sameConditionalBlock", 5)],
            ),
            InvalidCase::ts(
                r"
      if (a) {
        first();
        second();
      } else if (b) {
        second();
        third();
      } else {
        first();
        second();
      }",
                vec![ExpectedError::line("sameConditionalBlock", 8)],
            ),
            InvalidCase::ts(
                r"
      if(a == 1) {
        doSomething();
      } else if (a == 2) {
        doSomething();
      }",
                vec![ExpectedError::line("sameConditionalBlock", 4)],
            ),
            InvalidCase::ts(
                r"
      if(a == 1) {
        doSomething();
      } else if (a == 2) {
        doSomething();
      } else if (a == 3) {
        doSomething();
      }",
                vec![
                    ExpectedError::line("sameConditionalBlock", 4),
                    ExpectedError::line("sameConditionalBlock", 6),
                ],
            ),
            // no-duplicated-branches switch
            InvalidCase::ts(
                r"
      switch(a) {
        case 2:
        case 1:
          first();
          second();
          break;
        case 3:
          first();
          second();
          break;
      }",
                vec![ExpectedError::line("sameConditionalBlock", 8)],
            ),
            InvalidCase::ts(
                r"
      switch (a) {
        case 1:
          first();
          second();
          break;
        default:
          first();
          second();
      }",
                vec![ExpectedError::at("sameConditionalBlock", 7, 9)],
            ),
            InvalidCase::ts(
                r"
      switch (a) {
        case 1:
          first();
          second();
          break;
        case 2:
          first();
          second();
          break;
      }",
                vec![ExpectedError::line("sameConditionalBlock", 7)],
            ),
            InvalidCase::ts(
                r"
      switch (a) {
        case 1:
          first();
          first();
          break;
        case 2:
          second();
          second();
          break;
        case 3:
          first();
          first();
          break;
      }",
                vec![ExpectedError::line("sameConditionalBlock", 11)],
            ),
            InvalidCase::ts(
                r"
      switch (a) {
        case 1: {
          first();
          second();
          break;
        }
        default: {
          first();
          second();
        }
      }",
                vec![ExpectedError::line("sameConditionalBlock", 8)],
            ),
            InvalidCase::ts(
                r"
      switch (a) {
        case 1:
          first();
          second();
          break;
        case 2:
          first();
          second();
          break;
        case 3:
          first();
          second();
          break;
        case 4:
          first();
          second();
          break;
      }",
                vec![
                    ExpectedError::line("sameConditionalBlock", 7),
                    ExpectedError::line("sameConditionalBlock", 11),
                    ExpectedError::line("sameConditionalBlock", 15),
                ],
            ),
            InvalidCase::ts(
                r"
      switch(a) {
        case 1:
          doSomething();
          break;
        case 2:
          doSomething();
          break;
      }",
                vec![ExpectedError::line("sameConditionalBlock", 6)],
            ),
            InvalidCase::ts(
                r"
      switch(a) {
        case 0:
          foo();
          bar();
          break;
        case 2:
        case 1:
          first();
          second();
          break;
        case 3:
          first();
          second();
          break;
      }",
                vec![ExpectedError::line("sameConditionalBlock", 12)],
            ),
        ],
    );
}
