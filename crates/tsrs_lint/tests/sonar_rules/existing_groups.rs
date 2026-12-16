use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_existing_groups() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "existing-groups",
        &[
            ValidCase::ts(r"declare function replace(): void; replace()"),
            ValidCase::ts(r"'str'.replace()"),
            ValidCase::ts(r"declare const replace: any; 'str'[replace]()"),
            ValidCase::ts(r"'str'.search()"),
            ValidCase::ts(r"([] as any).replace()"),
            ValidCase::ts(r"'str'.replaceAll(/(d+)/, '$1')"),
            ValidCase::ts(r"'str'.replace(/(d+)/, '$1')"),
            ValidCase::ts(r"'str'.replace(/(d+)s(d+)/, '$1, $2, $1')"),
            ValidCase::ts(r"'str'.replace(/(?<first>w+)/, '$<first>')"),
            ValidCase::ts(
                r"'str'.replace(/(?<first>w+)s(?<second>w+)/, '$<first>, $<second>, $<first>')",
            ),
            ValidCase::ts(r"'str'.replace(/(d+)s(?<first>w+)/, '$1, $<first>')"),
            ValidCase::ts(r"'str'.replace(/(?<abc123_>w+)/, '$<abc123_>')"),
            ValidCase::ts(r"'str'.replace(/str/, 'abc')"),
            ValidCase::ts(r"declare const substr: string; 'str'.replace(/str/, substr)"),
            ValidCase::ts(r"declare const pattern: RegExp; 'str'.replace(pattern, 'abc')"),
            ValidCase::ts(r"'str'.replace(new RegExp('(d+)'), '$1')"),
            ValidCase::ts(r"'str'.replace(new RegExp('(d'), '$1')"),
        ],
        &[
            InvalidCase::ts(
                r"'str'.replaceAll(/(d+)/, '$0')",
                vec![ExpectedError::at("nonExistingGroup", 1, 26)],
            ),
            InvalidCase::ts(
                r"'str'.replace(/(d+)/, '$0')",
                vec![ExpectedError::at("nonExistingGroup", 1, 23)],
            ),
            InvalidCase::ts(
                r"'str'.replace(/(d+)/, '$2')",
                vec![ExpectedError::at("nonExistingGroup", 1, 23)],
            ),
            InvalidCase::ts(
                r"'str'.replace(/(d+)s(d+)/, '$0 $1 $2 $3')",
                vec![
                    ExpectedError::at("nonExistingGroup", 1, 28)
                        .with_description("Referencing non-existing groups: $0, $3."),
                ],
            ),
            InvalidCase::ts(
                r"'str'.replace(/(?<first>w+)/, '$<second>')",
                vec![
                    ExpectedError::at("nonExistingGroup", 1, 31)
                        .with_description("Referencing non-existing group: $<second>."),
                ],
            ),
            InvalidCase::ts(
                r"'str'.replace(/(?<first>w+)s(?<second>w+)/, '$<first> $<third> $<second> $<fourth>')",
                vec![
                    ExpectedError::at("nonExistingGroup", 1, 45)
                        .with_description("Referencing non-existing groups: $<third>, $<fourth>."),
                ],
            ),
            InvalidCase::ts(
                r"'str'.replace(/(?<first>w+)/, '$0 $<first> $<second>')",
                vec![
                    ExpectedError::at("nonExistingGroup", 1, 31)
                        .with_description("Referencing non-existing groups: $0, $<second>."),
                ],
            ),
            InvalidCase::ts(
                r"'str'.replaceAll(new RegExp('(d+)'), '$0')",
                vec![ExpectedError::at("nonExistingGroup", 1, 38)],
            ),
            InvalidCase::ts(
                "\n        const pattern = '(d+)';\n        'str'.replaceAll(new RegExp(pattern), '$0')",
                vec![ExpectedError::at("nonExistingGroup", 3, 47)],
            ),
            InvalidCase::ts(
                "\n        const pattern = /(d+)/;\n        'str'.replaceAll(pattern, '$0')",
                vec![ExpectedError::id("nonExistingGroup")],
            ),
        ],
    );
}
