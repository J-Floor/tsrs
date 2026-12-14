use std::path::Path;

use crate::helpers::{ExpectedError, InvalidCase, ValidCase, run_rule_tester};

#[test]
fn no_throw_rule_matches_go_corpus() {
    let fixture_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/minimal");
    let valid = vec![
        ValidCase::new("const a: any = {};", "case.tsx"),
        ValidCase::new("try { a(); } catch { }", "case.tsx"),
        ValidCase::new("try { a(); } finally { }", "case.tsx"),
        ValidCase::new("const s1 = \"throw new Error('x')\";", "case.tsx"),
        ValidCase::new("Promise.reject(new Error(\"x\"));", "case.tsx"),
        ValidCase::new("export const k1 = a as object;", "case.tsx"),
    ];
    let invalid = vec![
        InvalidCase::new(
            "throw new Error(\"x\");",
            "case.tsx",
            vec![ExpectedError::at("noThrow", 1, 1)],
        ),
        InvalidCase::new(
            "/* c */ throw new Error(\"y\");",
            "case.tsx",
            vec![ExpectedError::at("noThrow", 1, 9)],
        ),
        InvalidCase::new(
            "export const t1 = () => { throw 1; };",
            "case.tsx",
            vec![ExpectedError::at("noThrow", 1, 27)],
        ),
    ];
    run_rule_tester(&fixture_dir, "no-throw", &valid, &invalid);
}
