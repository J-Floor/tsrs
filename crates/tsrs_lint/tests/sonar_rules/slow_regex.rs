use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_slow_regex() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "slow-regex",
        &[
            ValidCase::ts(
                r"
      /a|b|c/;
      /x*x*/;
      /a*(ab)*/;
      /x*|x*/;
      /a*b*/;
      ",
            ),
            ValidCase::ts(r"/\p{EMod}/u;"),
            ValidCase::ts(
                r"
      /([^,]*,)*/;
      new RegExp('x*$');
      ",
            ),
            ValidCase::ts(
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
            ),
            ValidCase::ts(r"new RegExp('[\x09\x0A]*$');"),
        ],
        &[
            InvalidCase::ts(r"/(a+)+$/", vec![ExpectedError::at("message", 1, 1)]),
            InvalidCase::ts(
                r"declare const text: string; text.replace(/\033\[(\d+)*m/g, '');",
                vec![ExpectedError::line("message", 1)],
            ),
        ],
    );
}
