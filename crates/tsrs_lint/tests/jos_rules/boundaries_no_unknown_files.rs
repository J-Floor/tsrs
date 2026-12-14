//! Port of `J-Floor/tsgolint`'s
//! `internal/rules/boundaries_no_unknown_files/boundaries_no_unknown_files_test.go`.

use std::path::Path;

use tsrs_core::json::{self, Value};

use crate::helpers::{ExpectedError, InvalidCase, ValidCase, run_rule_tester};

const UNKNOWN_MESSAGE: &str =
    "File does not match any file pattern and does not belong to any known element";

#[test]
fn boundaries_no_unknown_files_matches_go_tests() {
    let fixture_dir =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/boundaries_dependencies");
    let raw = std::fs::read_to_string(fixture_dir.join("jos-options.json"))
        .expect("read jos-options.json");
    let mut value = json::unmarshal(&raw).expect("valid options JSON");
    let Value::Object(ref mut map) = value else { panic!("options must be an object") };
    let root = fixture_dir.to_string_lossy().replace('\\', "/");
    map.insert("root", Value::String(root));
    let opts = json::marshal(&value).expect("marshal options");

    let valid = vec![
        ValidCase::new("export const a = 1;", "src/modules/foo/view.tsx")
            .with_options(opts.clone())
            .preserve_filename(),
        ValidCase::new("export const a = 1;", "src/index.tsx")
            .with_options(opts.clone())
            .preserve_filename(),
        ValidCase::new("export const a = 1;", "src/modules/foo/view.test.tsx")
            .with_options(opts.clone())
            .preserve_filename(),
        ValidCase::new("export const a = 1;", "emails/welcome.tsx")
            .with_options(opts.clone())
            .preserve_filename(),
    ];
    let invalid = vec![
        InvalidCase::new(
            "export const a = 1;",
            "src/other/x.ts",
            vec![ExpectedError::at(UNKNOWN_MESSAGE, 1, 1)],
        )
        .with_options(opts)
        .preserve_filename(),
    ];
    run_rule_tester(&fixture_dir, "boundaries-no-unknown-files", &valid, &invalid);
}
