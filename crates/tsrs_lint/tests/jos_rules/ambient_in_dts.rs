//! Port of `J-Floor/tsgolint`'s `internal/rules/ambient_in_dts/ambient_in_dts_test.go`.

use std::path::Path;

use crate::helpers::{ExpectedError, InvalidCase, ValidCase, run_rule_tester};

const GLOBAL_AUGMENTATION: &str = "export {};\ndeclare global { interface Window { x?: number } }";
const MODULE_AUGMENTATION: &str =
    r#"declare module "solid-js" { namespace JSX { interface Directives { d: unknown } } }"#;

#[test]
fn ambient_in_dts_matches_go_tests() {
    let fixture_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/minimal");
    let valid = vec![
        ValidCase::new(GLOBAL_AUGMENTATION, "src/shared/window.d.ts").preserve_filename(),
        ValidCase::new(MODULE_AUGMENTATION, "src/modules/x/directives.d.ts").preserve_filename(),
        ValidCase::new("export namespace Local { export const a = 1; }", "src/a.ts")
            .preserve_filename(),
    ];
    let invalid = vec![
        InvalidCase::new(
            GLOBAL_AUGMENTATION,
            "src/shared/window.ts",
            vec![ExpectedError::id("moveToDts")],
        )
        .preserve_filename(),
        InvalidCase::new(
            MODULE_AUGMENTATION,
            "src/modules/x/directives.tsx",
            vec![ExpectedError::id("moveToDts")],
        )
        .preserve_filename(),
    ];
    run_rule_tester(&fixture_dir, "ambient-in-dts", &valid, &invalid);
}
