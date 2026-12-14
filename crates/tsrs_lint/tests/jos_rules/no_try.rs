use std::path::Path;

use crate::helpers::{ExpectedError, InvalidCase, ValidCase, run_rule_tester};

#[test]
fn no_try_rule_matches_go_corpus() {
    let fixture_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/minimal");
    let valid = vec![
        ValidCase::new("const a: any = {};", "case.tsx"),
        ValidCase::new("throw new Error(\"x\");", "case.tsx"),
        ValidCase::new("const s1 = \"try { }\";", "case.tsx"),
        ValidCase::new("Promise.reject(new Error(\"x\"));", "case.tsx"),
        ValidCase::new("export const k1 = a as object;", "case.tsx"),
    ];
    let invalid = vec![
        InvalidCase::new(
            "try { a(); } catch { }",
            "case.tsx",
            vec![ExpectedError::at("noTry", 1, 1)],
        ),
        InvalidCase::new(
            "try { a(); } finally { }",
            "case.tsx",
            vec![ExpectedError::at("noTry", 1, 1)],
        ),
        InvalidCase::new(
            "export function f() {\n  try { return 1; } catch (e) { return 2; }\n}",
            "case.tsx",
            vec![ExpectedError::at("noTry", 2, 3)],
        ),
    ];
    run_rule_tester(&fixture_dir, "no-try", &valid, &invalid);
}
