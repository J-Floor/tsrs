//! Port of `J-Floor/tsgolint`'s `internal/rules/disable_enable_pair/disable_enable_pair_test.go`.

use std::path::Path;

use crate::helpers::{ExpectedError, InvalidCase, ValidCase, run_rule_tester};

struct UpstreamCase {
    code: &'static str,
    allow_whole_file: bool,
}

struct UpstreamError {
    message_id: &'static str,
    line: usize,
    column: usize,
}

const UPSTREAM_VALID: &[UpstreamCase] = &[
    UpstreamCase { code: "\n/*eslint-disable*/\n/*eslint-enable*/\n", allow_whole_file: false },
    UpstreamCase {
        code: "\n/*eslint-disable no-undef,no-unused-vars*/\n/*eslint-enable no-undef,no-unused-vars*/\n",
        allow_whole_file: false,
    },
    UpstreamCase {
        code: "\n/*eslint-disable no-undef,no-unused-vars*/\n/*eslint-enable*/\n",
        allow_whole_file: false,
    },
    UpstreamCase { code: "//eslint-disable-line", allow_whole_file: false },
    UpstreamCase { code: "//eslint-disable-next-line", allow_whole_file: false },
    UpstreamCase { code: "/*eslint-disable-line*/", allow_whole_file: false },
    UpstreamCase { code: "/*eslint-disable-next-line*/", allow_whole_file: false },
    UpstreamCase { code: "/*eslint no-undef: off */", allow_whole_file: false },
    UpstreamCase {
        code: "\nfunction foo() {\n    /*eslint-disable*/\n    /*eslint-enable*/\n}\n",
        allow_whole_file: false,
    },
    UpstreamCase {
        code: "\n/*eslint-disable no-undef*/\n/*eslint-disable no-unused-vars*/\n/*eslint-enable*/\n/*eslint-enable*/\n",
        allow_whole_file: false,
    },
    UpstreamCase {
        code: "\nconsole.log('This code does not even have any special comments')\n",
        allow_whole_file: true,
    },
    UpstreamCase { code: "\n/*eslint-disable*/\n", allow_whole_file: true },
    UpstreamCase {
        code: "\n/*eslint-disable no-undef*/\n/*eslint-disable no-unused-vars*/\n/*eslint-enable*/\n",
        allow_whole_file: true,
    },
    UpstreamCase {
        code: "\n\n/**\n * @file This test case makes sure comments and blank lines\n * before \"whole-file\" eslint-disable are allowed.\n */\n\n/*eslint-disable*/\n",
        allow_whole_file: true,
    },
    UpstreamCase {
        code: "\n/*eslint-disable no-unused-vars, no-undef */\nvar foo = 1\n",
        allow_whole_file: true,
    },
    UpstreamCase {
        code: "\n/*eslint-disable no-undef -- description*/\n/*eslint-enable no-undef*/\n",
        allow_whole_file: false,
    },
    UpstreamCase {
        code: "\n/*eslint-disable no-undef,no-unused-vars -- description*/\n/*eslint-enable no-undef,no-unused-vars*/\n",
        allow_whole_file: false,
    },
];

const UPSTREAM_INVALID: &[(UpstreamCase, &[UpstreamError])] = &[
    (
        UpstreamCase { code: "\n/*eslint-disable*/\n", allow_whole_file: false },
        &[UpstreamError { message_id: "missingPair", line: 2, column: 1 }],
    ),
    (
        UpstreamCase { code: "\n/*eslint-disable no-undef*/\n", allow_whole_file: false },
        &[UpstreamError { message_id: "missingRulePair", line: 2, column: 18 }],
    ),
    (
        UpstreamCase {
            code: "\n/*eslint-disable no-undef,no-unused-vars*/\n/*eslint-enable no-undef*/\n",
            allow_whole_file: false,
        },
        &[UpstreamError { message_id: "missingRulePair", line: 2, column: 27 }],
    ),
    (
        UpstreamCase {
            code: "\n/*eslint-disable no-undef*/\n/*eslint-disable no-unused-vars*/\n/*eslint-enable no-unused-vars*/\n",
            allow_whole_file: false,
        },
        &[UpstreamError { message_id: "missingRulePair", line: 2, column: 18 }],
    ),
    (
        UpstreamCase {
            code: "\n/*eslint-disable no-undef*/\nconsole.log();\n/*eslint-disable no-unused-vars*/\n",
            allow_whole_file: true,
        },
        &[UpstreamError { message_id: "missingRulePair", line: 4, column: 18 }],
    ),
    (
        UpstreamCase {
            code: "\nconsole.log();\n/*eslint-disable no-unused-vars*/\n",
            allow_whole_file: true,
        },
        &[UpstreamError { message_id: "missingRulePair", line: 3, column: 18 }],
    ),
    (
        UpstreamCase {
            code: "\n{\n/*eslint-disable no-unused-vars*/\n}\n",
            allow_whole_file: true,
        },
        &[UpstreamError { message_id: "missingRulePair", line: 3, column: 18 }],
    ),
    (
        UpstreamCase {
            code: "\n{\n/*eslint-disable no-unused-vars -- description */\n}\n",
            allow_whole_file: true,
        },
        &[UpstreamError { message_id: "missingRulePair", line: 3, column: 18 }],
    ),
];

fn shift_column(column: usize, shift: isize) -> usize {
    if column == 1 {
        1
    } else {
        usize::try_from(isize::try_from(column).unwrap() + shift).unwrap()
    }
}

#[test]
fn disable_enable_pair_upstream_cases() {
    let fixture_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/minimal");
    for prefix in ["oxlint", "eslint"] {
        let shift =
            isize::try_from(prefix.len()).unwrap() - isize::try_from("eslint".len()).unwrap();
        let mut valid = Vec::new();
        for c in UPSTREAM_VALID {
            let code = c.code.replace("eslint-", &format!("{prefix}-"));
            let mut vc = ValidCase::new(code, "case.ts");
            if c.allow_whole_file {
                vc = vc.with_options(r#"{"allowWholeFile": true}"#);
            }
            valid.push(vc);
        }
        let mut invalid = Vec::new();
        for (c, errs) in UPSTREAM_INVALID {
            let code = c.code.replace("eslint-", &format!("{prefix}-"));
            let expected: Vec<ExpectedError> = errs
                .iter()
                .map(|e| ExpectedError::at(e.message_id, e.line, shift_column(e.column, shift)))
                .collect();
            let mut ic = InvalidCase::new(code, "case.ts", expected);
            if c.allow_whole_file {
                ic = ic.with_options(r#"{"allowWholeFile": true}"#);
            }
            invalid.push(ic);
        }
        run_rule_tester(&fixture_dir, "disable-enable-pair", &valid, &invalid);
    }
}

#[test]
fn disable_enable_pair_prefixes() {
    let fixture_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/minimal");
    let valid = vec![
        ValidCase::new("/*eslint-disable no-undef*/\n/*eslint-enable no-undef*/", "case.ts"),
        // tsgolint- is no longer a directive prefix: require-disable-reason refuses it.
        ValidCase::new("/*tsgolint-disable*/", "case.ts"),
        ValidCase::new("/*oxlint-disable*/ /*oxlint-enable*/", "case.ts"),
        ValidCase::new(
            "/*oxlint-disable*/ /*oxlint-enable*/ /*eslint-disable*/ /*eslint-enable*/",
            "case.ts",
        ),
        ValidCase::new(
            "/*oxlint-disable no-undef*/ /*oxlint-disable no-undef*/ /*oxlint-enable*/",
            "case.ts",
        ),
        ValidCase::new("/*oxlint-disable no-undef*/ /*oxlint-enable no-undef*/", "case.ts"),
        ValidCase::new("// oxlint-disable\n// eslint-disable no-undef", "case.ts"),
        ValidCase::new("/* oxlint-disable-line */ /* eslint-disable-next-line */", "case.ts"),
        ValidCase::new(r#"const s = "/*oxlint-disable*/";"#, "case.ts"),
        ValidCase::new("const t = `/*eslint-disable*/`;", "case.ts"),
    ];
    let invalid = vec![
        InvalidCase::new(
            "/*oxlint-disable*/\n/*eslint-enable*/",
            "case.ts",
            vec![ExpectedError::at("missingPair", 1, 1)],
        ),
        InvalidCase::new(
            "/*eslint-disable*/ /*oxlint-enable*/",
            "case.ts",
            vec![ExpectedError::at("missingPair", 1, 1)],
        ),
        InvalidCase::new(
            "/*oxlint-disable no-undef*/\n/*eslint-enable no-undef*/",
            "case.ts",
            vec![ExpectedError::at("missingRulePair", 1, 18)],
        ),
        InvalidCase::new(
            "/*eslint-disable no-undef*/\n/*oxlint-enable no-undef*/",
            "case.ts",
            vec![ExpectedError::at("missingRulePair", 1, 18)],
        ),
        InvalidCase::new(
            "/*oxlint-disable*/ /*oxlint-enable no-alert*/",
            "case.ts",
            vec![ExpectedError::at("missingPair", 1, 1)],
        ),
        InvalidCase::new(
            "/*oxlint-disable no-undef*/ /*oxlint-enable no-alert*/",
            "case.ts",
            vec![ExpectedError::at("missingRulePair", 1, 18)],
        ),
        InvalidCase::new(
            "// oxlint-disable\n/*oxlint-disable*/",
            "case.ts",
            vec![ExpectedError::at("missingPair", 2, 1)],
        ),
    ];
    run_rule_tester(&fixture_dir, "disable-enable-pair", &valid, &invalid);
}
