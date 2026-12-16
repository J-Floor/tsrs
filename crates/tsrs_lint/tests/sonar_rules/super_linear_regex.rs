use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_super_linear_regex() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "super-linear-regex",
        &[
            ValidCase::ts(
                r"
      /a|b|c/;
      /x*x*/;
      /a*(ab)*/;
      /x*|x*/;
      /a*b*/;
      /^a+b/;
      /(a+)+$/;
      ",
            ),
            ValidCase::ts(r"/\p{EMod}/u;"),
        ],
        &[
            InvalidCase::ts(r"/a+b/", vec![ExpectedError::line("message", 1)]),
            InvalidCase::ts(r"/([^,]*,)*/", vec![ExpectedError::line("message", 1)]),
            InvalidCase::ts(r"new RegExp('x*$');", vec![ExpectedError::line("message", 1)]),
            InvalidCase::ts(r"/\s*$/", vec![ExpectedError::line("message", 1)]),
            InvalidCase::ts(r"/.*.*X/", vec![ExpectedError::line("message", 1)]),
            InvalidCase::ts(
                "
      declare const protocol: string, f: string, str: string, urlString: string;
      protocol.trim().split(/ *, */);
      var matcher = /.+\\@.+\\..+/;
      var enclosure = /[{[].*\\/.*[}\\]]$/;
      f.replace(/\\/+$/, '');
      var regex = /^(?:\\r\\n|\\n|\\r)+|(?:\\r\\n|\\n|\\r)+$/g;
      /^[s\u{200c}]+|[s\u{200c}]+$/;
      str.replace(/s*$/, '');
      str.replace(/^s+|s+$/g, '');
      const entryPattern1 = /^(.)(.*?)\\t(.*?)\\t(.*?)\\t(.*?)\\u000d\\u000a$/;
      const match = /^data:(?<type>.*?),(?<data>.*?)(?:#(?<hash>.*))?$/.exec(urlString);
      ",
                vec![
                    ExpectedError::line("message", 3),
                    ExpectedError::line("message", 4),
                    ExpectedError::line("message", 5),
                    ExpectedError::line("message", 6),
                    ExpectedError::line("message", 7),
                    ExpectedError::line("message", 8),
                    ExpectedError::line("message", 9),
                    ExpectedError::line("message", 10),
                    ExpectedError::line("message", 11),
                    ExpectedError::line("message", 12),
                ],
            ),
            InvalidCase::ts(
                r"new RegExp('[\x09\x0A]*$');",
                vec![ExpectedError::line("message", 1)],
            ),
        ],
    );
}
