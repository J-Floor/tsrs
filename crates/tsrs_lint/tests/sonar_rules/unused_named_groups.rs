use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_unused_named_groups() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "unused-named-groups",
        &[
            ValidCase::ts(
                r"
        const pattern = /(?<foo>\w)/;
        const matched = 'str'.matchAll(pattern);
        if (matched) {
          matched.groups.foo;
        }
      ",
            ),
            ValidCase::ts(
                r"
        const pattern = /(?<foo>\w)/;
        const matched = 'str'.match(pattern);
        if (matched) {
          matched.groups?.foo;
        }
      ",
            ),
            ValidCase::ts(
                r"
        const pattern = /(?<foo>\w)(?<bar>\w)(?<baz>\w)/;
        const matched = 'str'.match(pattern);
        if (matched && matched.groups) {
          matched.groups.foo;
          matched.groups.bar;
          matched.groups.baz;
        }
      ",
            ),
            ValidCase::ts(
                r"
        const pattern = /(?<foo>\w)/;
        const matched = pattern.exec('str');
        if (matched) {
          matched.indices.groups.foo;
        }
      ",
            ),
            ValidCase::ts(
                r"
        const pattern = /(?<foo>\w)/;
        const result = 'str'.replace(pattern, '$<foo>');
      ",
            ),
            ValidCase::ts(r"/(?<foo>\w)/"),
            ValidCase::ts(
                r"
        const pattern = /(?<foo>\w)/;
        const found = pattern.test('str');
        if (found) {}
      ",
            ),
            ValidCase::ts(
                r"
      const pattern = /(?<foo>\w)(?<bar>\w)/;
      const matched = 'str'.match(pattern);
      if (matched && matched.groups) {
        const { foo, bar: b } = matched.groups;
      }
      ",
            ),
            ValidCase::ts(
                r"
      const pattern = /(?<foo>\w)(?<bar>\w)/;
      const matched = 'str'.match(pattern);
      if (matched && matched.groups) {
        let foo: any, bar: any;
        ({ foo, bar } = matched.groups);
      }
      ",
            ),
            ValidCase::ts(
                r"
        const pattern = /(?<foo>\w)/;
        const matched = 'str'.match(pattern);
        if (matched && matched.groups) {
          matched.groups['foo'];
        }
      ",
            ),
            ValidCase::ts(r"/(?<foo>\w)\k<foo>/"),
        ],
        &[
            InvalidCase::ts(
                r"
        const pattern = /(abc)(?<foo>\w)/;
        const matched = 'str'.match(pattern);
        if (matched) {
          matched[1];
          matched[2];
        }
      ",
                vec![ExpectedError::id("useGroupName")],
            ),
            InvalidCase::ts(
                r"
        const pattern = /(?<foo>\w)(?<bar>\w)/;
        const matched = 'str'.match(pattern);
        if (matched && matched.groups) {
          matched.groups.bar;
        }
      ",
                vec![ExpectedError::at("unusedNamedGroups", 2, 25)],
            ),
            InvalidCase::ts(
                r"
        const pattern = /(?<foo>\w)/;
        const matched = 'str'.match(pattern);
        if (matched && matched.groups) {
          matched.groups.foo;
          matched.groups.bar;
        }
      ",
                vec![ExpectedError::at("nonExistingGroup", 6, 26)],
            ),
            InvalidCase::ts(
                r"
        const pattern = /(?<foo>\w)/;
        const matched = pattern.exec('str');
        if (matched) {
          matched.indices.groups.foo;
          matched.indices.groups.bar;
        }
      ",
                vec![ExpectedError::at("nonExistingGroup", 6, 34)],
            ),
            InvalidCase::ts(
                r"
        const pattern = /(?<foo>\w)/;
        const result = 'str'.replace(pattern, '$1');
      ",
                vec![ExpectedError::at("useGroupNames", 3, 47)],
            ),
            InvalidCase::ts(
                r"
        const pattern = /(?<foo>\w)\1/;
      ",
                vec![ExpectedError::id("useGroupName")],
            ),
            InvalidCase::ts(
                r"
        const pattern = '(?<foo>\\w)(?<bar>\\w)(?<baz>\\w)';
        const matched = 'str'.match(pattern);
        if (matched) {
          matched[1];
          matched.indices.groups.bar;
          matched.indices.groups.qux;
        }
      ",
                vec![
                    ExpectedError::id("useGroupName"),
                    ExpectedError::id("nonExistingGroup"),
                    ExpectedError::id("unusedNamedGroups"),
                ],
            )
            .preserve_filename(),
        ],
    );
}
