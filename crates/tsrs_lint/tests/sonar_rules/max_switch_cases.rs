use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_max_switch_cases() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "max-switch-cases",
        &[
            ValidCase::ts(
                r"switch(i) {
      case 1:
        f();
      case 2:
        g();
    }",
            ),
            ValidCase::ts(
                r#"switch(i) {
      case 1:
        f();
      case 2:
        g();
      default:
        console.log("foo");
    }"#,
            )
            .with_options("2"),
            ValidCase::ts(
                r#"switch(i) {
      case 1:
      case 2:
        g();
      case 3:
        console.log("foo");
    }"#,
            )
            .with_options("2"),
            ValidCase::ts("switch(i) {}"),
        ],
        &[InvalidCase::ts(
            r"switch(i) {
        case 1:
          f();
        case 2:
          g();
      }",
            vec![ExpectedError::at("reduceNumberOfNonEmptySwitchCases", 1, 1)],
        )
        .with_options("1")],
    );
}
