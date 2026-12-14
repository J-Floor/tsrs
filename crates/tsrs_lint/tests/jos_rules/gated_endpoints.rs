//! Port of `J-Floor/tsgolint`'s `internal/rules/gated_endpoints/gated_endpoints_test.go`.

use std::path::Path;

use crate::helpers::{ExpectedError, InvalidCase, ValidCase, run_rule_tester};

#[test]
fn gated_endpoints_matches_go_tests() {
    let fixture_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/minimal");
    let root = fixture_dir.to_string_lossy().replace('\\', "/");
    let opts = format!(
        r#"{{"root":"{root}","backendFiles":["domain/**"],"allowedBuilders":["allowedOne","gate"],"ignoreCallees":["schemaHelper"]}}"#
    );

    let valid_backend = |code: &str| {
        ValidCase::new(code, "domain/case.ts").with_options(opts.clone()).preserve_filename()
    };
    let invalid_backend = |code: &str| {
        InvalidCase::new(code, "domain/case.ts", vec![ExpectedError::id("useAllowedBuilder")])
            .with_options(opts.clone())
            .preserve_filename()
    };

    let valid = vec![
        valid_backend("export const a = allowedOne.query({});"),
        valid_backend(r#"export const b = gate("view").the("x").mutation({});"#),
        valid_backend("export const c = schemaHelper.union();"),
        valid_backend("export const d = 1;"),
        valid_backend("export default 1;"),
        valid_backend("export const n = await allowedOne.query({});"),
        ValidCase::new("export const e = rawQuery({});", "view/case.tsx")
            .with_options(opts.clone())
            .preserve_filename(),
        valid_backend("export const m = gate!.query({});"),
    ];
    let invalid = vec![
        invalid_backend("export const e = rawQuery({});"),
        invalid_backend("export const f: Typed = rawMutation({});"),
        invalid_backend("export const g = unknownThing.query({});"),
        invalid_backend("export const h = rawQuery({}) as any;"),
        invalid_backend("export const i = rawQuery({}) satisfies Q;"),
        invalid_backend("export const j = rawQuery?.({});"),
        invalid_backend("export let k = rawQuery({});"),
        invalid_backend("export default rawQuery({});"),
        invalid_backend("export const n = await rawQuery({});"),
        invalid_backend("export var v = rawQuery({});"),
    ];
    run_rule_tester(&fixture_dir, "gated-endpoints", &valid, &invalid);
}
