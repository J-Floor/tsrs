//! Port of `J-Floor/tsgolint`'s `internal/rules/require_disable_reason/require_disable_reason_test.go`.

use std::path::Path;

use crate::helpers::{ExpectedError, InvalidCase, ValidCase, run_rule_tester};

#[test]
fn require_disable_reason_matches_go_tests() {
    let fixture_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/minimal");
    let valid = vec![
        ValidCase::new(
            "// oxlint-disable-next-line no-console -- logging the boot banner is intended",
            "case.ts",
        ),
        ValidCase::new("const a = 1; // oxlint-disable-line no-console -- intended", "case.ts"),
        ValidCase::new("/* oxlint-disable no-console -- intended */", "case.ts"),
        ValidCase::new(
            "/* oxlint-disable-next-line no-console --- three dashes are fine */",
            "case.ts",
        ),
        ValidCase::new("/* oxlint-disable -- reason on\n\t\t  the next line */", "case.ts"),
        ValidCase::new("/* oxlint-enable */", "case.ts"),
        
        
        ValidCase::new("// we used to write eslint-disable here, but no more", "case.ts"),
        ValidCase::new("// see the oxlint-disable docs before you add one", "case.ts"),
        ValidCase::new("/* the oxlint-disable word mid-sentence is prose */", "case.ts"),
        ValidCase::new("// oxlint-enable", "case.ts"),
        
        ValidCase::new("// oxlint-disable--x", "case.ts"),
        ValidCase::new("// oxlint-disable: no-console", "case.ts"),
        ValidCase::new("//oxlint-disabled-later", "case.ts"),
        ValidCase::new("// eslint-disable-nextline", "case.ts"),
        ValidCase::new("// eslint-enabled by default in this app", "case.ts"),
        ValidCase::new("const s = '// oxlint-disable-line no-console';", "case.ts"),
        ValidCase::new(r#"const s = "/* eslint-disable */";"#, "case.ts"),
        ValidCase::new("const t = `// eslint-disable-next-line`;", "case.ts"),
        ValidCase::new(r"const r = /\/\/ eslint-disable/;", "case.ts"),
        ValidCase::new("const el = <p>// eslint-disable-line</p>;", "react.tsx"),
        ValidCase::new(r#"const el = <p title="// eslint-disable">x</p>;"#, "react.tsx"),
        ValidCase::new("const x = `a ${b /* plain */} c`;", "case.ts"),
    ];
    let invalid = vec![
        InvalidCase::new(
            "/* tsgolint-enable */",
            "case.ts",
            vec![ExpectedError::id("foreignDirective")],
        ),
        InvalidCase::new(
            "// tsgolint-disable-line must-use-result -- handled upstream",
            "case.ts",
            vec![ExpectedError::id("foreignDirective")],
        ),
        InvalidCase::new(
            "/* tsgolint-disable-next-line must-use-result -- handled upstream */",
            "case.ts",
            vec![ExpectedError::id("foreignDirective")],
        ),
        InvalidCase::new(
            "// oxlint-disable-next-line no-console",
            "case.ts",
            vec![ExpectedError::at("missingReason", 1, 1)],
        ),
        InvalidCase::new(
            "const a = 1; // oxlint-disable-line no-console",
            "case.ts",
            vec![ExpectedError::id("missingReason")],
        ),
        InvalidCase::new(
            "/* oxlint-disable no-console--because */",
            "case.ts",
            vec![ExpectedError::id("missingReason")],
        ),
        InvalidCase::new(
            "/* oxlint-disable no-console --because */",
            "case.ts",
            vec![ExpectedError::id("missingReason")],
        ),
        InvalidCase::new(
            "/* oxlint-disable no-console -- */",
            "case.ts",
            vec![ExpectedError::id("missingReason")],
        ),
        InvalidCase::new(
            "/* oxlint-disable no-console -- \n */",
            "case.ts",
            vec![ExpectedError::id("missingReason")],
        ),
        InvalidCase::new(
            "/* oxlint-disable no-console - reason */",
            "case.ts",
            vec![ExpectedError::id("missingReason")],
        ),
        InvalidCase::new(
            "/* tsgolint-disable-line */",
            "case.ts",
            vec![ExpectedError::id("foreignDirective")],
        ),
        InvalidCase::new(
            "/* oxlint-disable */",
            "case.ts",
            vec![ExpectedError::id("missingReason")],
        ),
        InvalidCase::new(
            "// oxlint-disable no-console",
            "case.ts",
            vec![ExpectedError::id("missingReason")],
        ),
        InvalidCase::new(
            "//oxlint-disable",
            "case.ts",
            vec![ExpectedError::id("missingReason")],
        ),
        InvalidCase::new(
            "// tsgolint-disable must-use-result",
            "case.ts",
            vec![ExpectedError::id("foreignDirective")],
        ),
        InvalidCase::new(
            "// tsgolint-disable-next-line",
            "case.ts",
            vec![ExpectedError::id("foreignDirective")],
        ),
        InvalidCase::new(
            "/*\n oxlint-disable-next-line\n no-console\n*/\nconsole.log(1);",
            "case.ts",
            vec![ExpectedError::at("missingReason", 1, 1)],
        ),
        InvalidCase::new(
            "// eslint-disable-next-line no-console",
            "case.ts",
            vec![ExpectedError::id("foreignDirective")],
        ),
        InvalidCase::new(
            "/* eslint-disable */",
            "case.ts",
            vec![ExpectedError::id("foreignDirective")],
        ),
        InvalidCase::new(
            "/* eslint-disable-line no-console -- with a reason */",
            "case.ts",
            vec![ExpectedError::id("foreignDirective")],
        ),
        InvalidCase::new(
            "// eslint-disable-line",
            "case.ts",
            vec![ExpectedError::id("foreignDirective")],
        ),
        InvalidCase::new(
            "/* eslint-enable no-console */",
            "case.ts",
            vec![ExpectedError::id("foreignDirective")],
        ),
        InvalidCase::new(
            "const s = '// x'; // oxlint-disable-line no-console",
            "case.ts",
            vec![ExpectedError::id("missingReason")],
        ),
    ];
    run_rule_tester(&fixture_dir, "require-disable-reason", &valid, &invalid);
}
