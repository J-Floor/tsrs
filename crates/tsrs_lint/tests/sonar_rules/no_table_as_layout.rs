use crate::helpers::{ExpectedError, InvalidCase, minimal_fixture_dir, run_rule_tester};

const NO_LAYOUT_TABLE_DESC: &str = "Replace this layout table with a CSS layout.";

#[test]
fn test_no_table_as_layout() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "no-table-as-layout",
        &[],
        &[InvalidCase::tsx(
            r#"
function Foo() {
  return (
    <>
      <table> { /* Compliant */}
        <tr>
          <td></td>
        </tr>
      </table>

      <table role="">
        <tr>
          <td></td>
        </tr>
      </table>

      <table role="dummy">
        <tr>
          <td></td>
        </tr>
      </table>

      <table role="presentation"> { /* Noncompliant {{Replace this layout table with a CSS layout.}} */}
        <tr>
          <td></td>
        </tr>
      </table>

      <table role="none"> { /* Noncompliant {{Replace this layout table with a CSS layout.}} */}
        <tr>
          <td></td>
        </tr>
      </table>

      <table role="None"> { /* Noncompliant {{Replace this layout table with a CSS layout.}} */}
        <tr>
          <td></td>
        </tr>
      </table>

      <table custom:role="none">
        <tr>
          <td></td>
        </tr>
      </table>

    </>
  );
}
"#,
            vec![
                ExpectedError::line("noLayoutTable", 23).with_description(NO_LAYOUT_TABLE_DESC),
                ExpectedError::line("noLayoutTable", 29).with_description(NO_LAYOUT_TABLE_DESC),
                ExpectedError::line("noLayoutTable", 35).with_description(NO_LAYOUT_TABLE_DESC),
            ],
        )],
    );
}
