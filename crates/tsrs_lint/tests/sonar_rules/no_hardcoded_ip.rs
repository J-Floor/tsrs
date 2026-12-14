use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_no_hardcoded_ip() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "no-hardcoded-ip",
        &[ValidCase::ts(
            r#"
      address = "127.0.0.0";
      address = "::ffff:0:127.0.0.0";
      address = "127.0.255.0";
      address = "255.255.255.255";
      address = "2.5.1.1";
      address = "0.0.0.0";
      address = "0.00.0.0";
      address = "0.0.0.0:8080";
      address = "1.2.03.4";
      address = "[1.1.1.1]";
      address = "0177.0000.0000.0001";
      address = "7f.00.00.01";
      address = "::1";
      address = "0:0:0:0:0:0:0:1";
      address = "::1/128";
      address = "::";
      address = "0:0:0:0:0:0:0:0";
      address = 42,
      address = "192.0.2.5",
      address = "198.51.100.5",
      address = "::ffff:0:198.51.100.5",
      address = "203.0.113.5",
      address = "2001:db8:acad:1::ff""#,
        )],
        &[
            InvalidCase::ts(
                r#"address = "192.168.12.42";"#,
                vec![
                    ExpectedError::at("checkIP", 1, 11).with_description(
                        "Make sure using a hardcoded IP address 192.168.12.42 is safe here.",
                    ),
                ],
            ),
            InvalidCase::ts(
                r#"address = "2001:0db8:3c4d:0015:0000:0000:1a2f:1a2b";"#,
                vec![ExpectedError::id("checkIP")],
            ),
            InvalidCase::ts(
                r#"address = "0012.0012.0012.0001";"#,
                vec![ExpectedError::id("checkIP")],
            ),
            InvalidCase::ts(
                r#"address = "0xa.0xa.0xa.0x1";"#,
                vec![ExpectedError::id("checkIP")],
            ),
            InvalidCase::ts(
                r#"address = "10.10.10.1/32";"#,
                vec![ExpectedError::id("checkIP")],
            ),
            InvalidCase::ts(
                r#"address = "::ffff:0:10.10.10.1";"#,
                vec![ExpectedError::id("checkIP")],
            ),
        ],
    );
}
