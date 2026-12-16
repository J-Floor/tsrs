//! Port of `J-Floor/tsgolint`'s `unicorn_no_break_in_nested_loop` tests.

use std::path::Path;

use crate::helpers::{ExpectedError, InvalidCase, ValidCase, run_rule_tester};

struct ValidSpec {
    code: &'static str,
    file_name: &'static str,
    options: Option<&'static str>,
    preserve_filename: bool,
}

struct InvalidSpec {
    code: &'static str,
    file_name: &'static str,
    options: Option<&'static str>,
    preserve_filename: bool,
    errors: &'static [(&'static str, usize, usize)],
}

const VALID_CASES: &[ValidSpec] = &[
    ValidSpec {
        code: "for (const item of items) {\n\tif (item.done) {\n\t\tbreak;\n\t}\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "for (const item of items) {\n\tif (!item.visible) {\n\t\tcontinue;\n\t}\n}",
        file_name: "react.tsx",
        options: Some("{\"checkContinue\":true}"),
        preserve_filename: false,
    },
    ValidSpec {
        code: "for (const group of groups) { for (const item of group) { if (!item.isValid) { continue; } validate(item); save(item); } }",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "for (const item of items) { switch (item.type) { case 1: continue; } process(item); }",
        file_name: "react.tsx",
        options: Some("{\"checkContinue\":false}"),
        preserve_filename: false,
    },
    ValidSpec {
        code: "for (const item of items) {\n\tfor (const child of item.children) {\n\t\tcheck(child);\n\t}\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "outer: for (const item of items) {\n\tfor (const child of item.children) {\n\t\tbreak outer;\n\t}\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "outer: for (const item of items) {\n\tfor (const child of item.children) {\n\t\tcontinue outer;\n\t}\n}",
        file_name: "react.tsx",
        options: Some("{\"checkContinue\":true}"),
        preserve_filename: false,
    },
    ValidSpec {
        code: "for (const item of items) {\n\tinner: for (const child of item.children) {\n\t\tbreak inner;\n\t}\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "label: {\n\tfor (const item of items) {\n\t\tswitch (item.type) {\n\t\t\tcase 'child':\n\t\t\t\tbreak label;\n\t\t}\n\t}\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "outer: for (const item of items) {\n\tswitch (item.type) {\n\t\tcase 'child':\n\t\t\tcontinue outer;\n\t}\n}",
        file_name: "react.tsx",
        options: Some("{\"checkContinue\":true}"),
        preserve_filename: false,
    },
    ValidSpec {
        code: "switch (value) {\n\tcase 1:\n\t\tbreak;\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "switch (value) {\n\tcase 1:\n\t\tfor (const item of items) {\n\t\t\tbreak;\n\t\t}\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "switch (value) {\n\tcase 1:\n\t\tswitch (otherValue) {\n\t\t\tcase 2:\n\t\t\t\tbreak;\n\t\t}\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function processItem(item) {\n\tfor (const child of item.children) {\n\t\tbreak;\n\t}\n}\n\nfor (const item of items) {\n\tprocessItem(item);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "for (const item of items) {\n\tfunction processItem() {\n\t\tfor (const child of item.children) {\n\t\t\tif (child.done) {\n\t\t\t\tbreak;\n\t\t\t}\n\n\t\t\tcontinue;\n\t\t}\n\t}\n\n\tprocessItem();\n}",
        file_name: "react.tsx",
        options: Some("{\"checkContinue\":true}"),
        preserve_filename: false,
    },
];

const INVALID_CASES: &[InvalidSpec] = &[
    InvalidSpec {
        code: "for (const item of items) {\n\tfor (const child of item.children) {\n\t\tbreak;\n\t}\n}",
        file_name: "react.tsx",
        options: Some("{\"checkContinue\":false}"),
        preserve_filename: false,
        errors: &[("no-break-in-nested-loop", 3, 3)],
    },
    InvalidSpec {
        code: "for (const item of items) {\n\twhile (item.children.pop()) {\n\t\tcontinue;\n\t}\n}",
        file_name: "react.tsx",
        options: Some("{\"checkContinue\":true}"),
        preserve_filename: false,
        errors: &[("no-break-in-nested-loop", 3, 3)],
    },
    InvalidSpec {
        code: "for (const item of items) {\n\tswitch (item.type) {\n\t\tcase 'child':\n\t\t\tbreak;\n\t}\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-break-in-nested-loop", 4, 4)],
    },
    InvalidSpec {
        code: "for (const item of items) {\n\tswitch (item.type) {\n\t\tcase 'child':\n\t\t\tcontinue;\n\t}\n}",
        file_name: "react.tsx",
        options: Some("{\"checkContinue\":true}"),
        preserve_filename: false,
        errors: &[("switch-continue", 4, 4)],
    },
    InvalidSpec {
        code: "for (const item of items) {\n\tfor (const child of item.children) {\n\t\tswitch (child.type) {\n\t\t\tcase 'child':\n\t\t\t\tcontinue;\n\t\t}\n\t}\n}",
        file_name: "react.tsx",
        options: Some("{\"checkContinue\":true}"),
        preserve_filename: false,
        errors: &[("switch-continue", 5, 5)],
    },
    InvalidSpec {
        code: "for (const item of items) {\n\tswitch (item.type) {\n\t\tcase 'child':\n\t\t\twhile (item.pending) {\n\t\t\t\tcontinue;\n\t\t\t}\n\t}\n}",
        file_name: "react.tsx",
        options: Some("{\"checkContinue\":true}"),
        preserve_filename: false,
        errors: &[("no-break-in-nested-loop", 5, 5)],
    },
    InvalidSpec {
        code: "for (let index = 0; index < items.length; index++) {\n\tfor (const child of items[index].children) {\n\t\tbreak;\n\t}\n}",
        file_name: "react.tsx",
        options: Some("{\"checkContinue\":true}"),
        preserve_filename: false,
        errors: &[("no-break-in-nested-loop", 3, 3)],
    },
    InvalidSpec {
        code: "for (const key in items) {\n\tdo {\n\t\tcontinue;\n\t} while (items[key].pending);\n}",
        file_name: "react.tsx",
        options: Some("{\"checkContinue\":true}"),
        preserve_filename: false,
        errors: &[("no-break-in-nested-loop", 3, 3)],
    },
    InvalidSpec {
        code: "for (const a of b) {\n\tswitch (a) {\n\t\tcase 1:\n\t\t\tfor (const c of d) {\n\t\t\t\tbreak;\n\t\t\t}\n\t}\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-break-in-nested-loop", 5, 5)],
    },
];

#[test]
fn unicorn_no_break_in_nested_loop_matches_go_tests() {
    let fixture_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/minimal");
    let valid: Vec<ValidCase> = VALID_CASES
        .iter()
        .map(|spec| {
            let mut case = ValidCase::new(spec.code, spec.file_name);
            if let Some(options) = spec.options {
                case = case.with_options(options);
            }
            if spec.preserve_filename {
                case = case.preserve_filename();
            }
            case
        })
        .collect();
    let invalid: Vec<InvalidCase> = INVALID_CASES
        .iter()
        .map(|spec| {
            let errors = spec
                .errors
                .iter()
                .map(|&(id, line, col)| ExpectedError::at(id, line, col))
                .collect();
            let mut case = InvalidCase::new(spec.code, spec.file_name, errors);
            if let Some(options) = spec.options {
                case = case.with_options(options);
            }
            if spec.preserve_filename {
                case = case.preserve_filename();
            }
            case
        })
        .collect();
    run_rule_tester(&fixture_dir, "unicorn-no-break-in-nested-loop", &valid, &invalid);
}
