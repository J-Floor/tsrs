//! Port of `J-Floor/tsgolint`'s
//! `internal/rules/no_client_transactions/no_client_transactions_test.go`.

use std::path::Path;

use crate::helpers::{ExpectedError, InvalidCase, ValidCase, run_rule_tester};

#[test]
fn no_client_transactions_matches_go_tests() {
    let fixture_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/minimal");
    let root = fixture_dir.to_string_lossy().replace('\\', "/");
    let opts = format!(
        r#"{{"root":"{root}","viewFiles":["view/**"],"mutationCallees":["mutateAsync","mutation"]}}"#
    );

    let valid_view = |code: &str| {
        ValidCase::new(code, "view/case.tsx").with_options(opts.clone()).preserve_filename()
    };
    let invalid_view = |code: &str| {
        InvalidCase::new(code, "view/case.tsx", vec![ExpectedError::id("addBatchMutation")])
            .with_options(opts.clone())
            .preserve_filename()
    };

    let valid = vec![
        valid_view("export const load = (ids: string[]) => Promise.all(ids.map((id) => fetch(id)));"),
        valid_view("export async function save(id: string) { await saver.mutateAsync({ id }); }"),
        ValidCase::new(
            "export const saveAll = (ids: string[]) => Promise.all(ids.map((id) => saver.mutateAsync({ id })));",
            "domain/case.ts",
        )
        .with_options(opts.clone())
        .preserve_filename(),
    ];
    let invalid = vec![
        invalid_view(
            "export const saveAll = (ids: string[]) => Promise.all(ids.map((id) => saver.mutateAsync({ id })));",
        ),
        invalid_view(
            "export const both = () => Promise.allSettled([first.mutation(x), second.mutation(y)]);",
        ),
        invalid_view(
            "export async function saveAll(ids: string[]) {\n        await Promise.all(\n          ids.map(async (id) => {\n            const input = { id };\n            return saver.mutateAsync(input);\n          })\n        );\n      }",
        ),
        invalid_view(
            "export const saveAll = (ids: string[]) => Promise.all(ids.map((id) => mutation(id)));",
        ),
        invalid_view(
            "export const saveAll = (groups: string[][]) => Promise.all(groups.flatMap((ids) => ids.map((id) => saver.mutateAsync({ id }))));",
        ),
    ];
    run_rule_tester(&fixture_dir, "no-client-transactions", &valid, &invalid);
}
