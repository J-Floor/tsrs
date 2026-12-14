//! Port of `J-Floor/tsgolint`'s
//! `internal/rules/no_collect_in_mutation/no_collect_in_mutation_test.go`.

use std::path::Path;

use tsrs_core::json;
use tsrs_lint::payload::ConfiguredRule;
use tsrs_lint::registry;

use crate::helpers::{ExpectedError, InvalidCase, ValidCase, run_rule_tester};

#[test]
fn no_collect_in_mutation_matches_go_tests() {
    let fixture_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/minimal");
    let valid = vec![
        ValidCase::new(
            r#"query({ args: {}, handler: async (ctx) => ctx.db.query("perks").collect() });"#,
            "case.ts",
        ),
        ValidCase::new(
            r#"internalQuery({ handler: async (ctx) => ctx.db.query("perks").collect() });"#,
            "case.ts",
        ),
        ValidCase::new(
            r#"mutation({ handler: async (ctx) => ctx.db.query("perks").withIndex("by_x", (r) => r.eq("x", 1)).take(10) });"#,
            "case.ts",
        ),
        ValidCase::new(
            r#"async function helper(ctx) { return ctx.db.query("perks").collect(); }"#,
            "case.ts",
        ),
        ValidCase::new(
            "export const save = mutation({ handler: async () => null });\nexport const list = query({ handler: async (ctx) => { const job = { handler: async () => ctx.db.query(\"perks\").collect() }; return job.handler(); } });",
            "case.ts",
        ),
        ValidCase::new(
            r#"mutation({ handler: async () => { const list = query({ handler: async (ctx) => ctx.db.query("perks").collect() }); return list; } });"#,
            "case.ts",
        ),
        ValidCase::new(
            r#"httpAction(async (ctx) => ctx.db.query("perks").collect());"#,
            "case.ts",
        ),
        ValidCase::new(
            r#"can("view").the("Tasks").asQuery({ handler: async (c) => { await c.db.query("t").collect(); } });"#,
            "case.ts",
        ),
        ValidCase::new(
            r#"const job = { handler: async (ctx) => ctx.db.query("perks").collect() };"#,
            "case.ts",
        ),
        ValidCase::new(
            r#"gatedInHandler.asQuery({ handler: async (c) => { await c.db.query("t").collect(); } });"#,
            "case.ts",
        ),
        ValidCase::new(
            r#"publicEndpoint.asAction({ handler: async (c) => { await c.db.query("t").collect(); } });"#,
            "case.ts",
        ),
        ValidCase::new(
            r#"forBoard.mutation({ handler: async (c) => { await c.db.query("t").collect(); } });"#,
            "case.ts",
        ),
        ValidCase::new(
            r#"can("manage").the("Tasks").asMutation({ handler: async (c) => { await c.db.query("t").collect(); } });"#,
            "case.ts",
        )
        .with_options(r#"{"permissionBuilder":"grant"}"#),
        ValidCase::new(
            r#"can("manage").the("Tasks").mutation({ handler: async (c) => { await c.db.query("t").collect(); } });"#,
            "case.ts",
        ),
        ValidCase::new(
            r#"can("manage").the("Tasks").asMutation({ handler: async (c) => { await c.db.query("t").collect(); } });"#,
            "case.ts",
        )
        .with_options(r#"{"chainMethods":{"query":"q","mutation":"m","action":"a"}}"#),
    ];

    let inv = |code: &str| InvalidCase::new(code, "case.ts", vec![ExpectedError::id("unbounded")]);
    let invalid = vec![
        inv(r#"can("manage").the("Tasks").asMutation({ handler: async (c) => { await c.db.query("t").collect(); } });"#),
        inv(r#"mutation({ handler: async (ctx) => { const job = { handler: async () => ctx.db.query("perks").collect() }; return job.handler(); } });"#),
        inv(r#"mutation({ args: {}, handler: async (ctx) => ctx.db.query("perks").collect() });"#),
        inv(r#"internalMutation({ handler: async (ctx) => { const rows = await ctx.db.query("perks").collect(); return rows; } });"#),
        inv(r#"internalMutation({ handler: async (ctx, { ids }) => Promise.all(ids.map(async () => ctx.db.query("perks").collect())) });"#),
        inv("mutation({ get handler() { return x.collect(); } });"),
        inv(r#"mutation({ set handler(v) { x.db.query("t").collect(); } });"#),
        inv(r#"mutation({ [handler]: async (ctx) => ctx.db.query("t").collect() });"#),
        inv(r#"mutation({ get ["handler"]() { return ctx.db.query("t").collect(); } });"#),
        inv(r#"mutation({ async ["handler"](ctx) { return ctx.db.query("t").collect(); } });"#),
        inv(r#"mutation({ ["handler"]: async (ctx) => ctx.db.query("t").collect() });"#),
        inv(r#"gatedInHandler.asMutation({ handler: async (c) => { await c.db.query("t").collect(); } });"#),
        inv(r#"publicEndpoint.asMutation({ handler: async (c) => { await c.db.query("t").collect(); } });"#),
        inv(r#"can("manage").the("Tasks").m({ handler: async (c) => { await c.db.query("t").collect(); } });"#)
            .with_options(r#"{"chainMethods":{"query":"q","mutation":"m","action":"a"}}"#),
        inv(r#"grant("manage").the("Tasks").asMutation({ handler: async (c) => { await c.db.query("t").collect(); } });"#)
            .with_options(r#"{"permissionBuilder":"grant"}"#),
    ];

    run_rule_tester(&fixture_dir, "no-collect-in-mutation", &valid, &invalid);
}

#[test]
fn no_collect_in_mutation_rejects_invalid_chain_methods() {
    for raw in [
        r#"{"chainMethods":{"bogus":"asBogus"}}"#,
        r#"{"chainMethods":{"mutation":""}}"#,
        r#"{"chainMethods":{"query":"same","mutation":"same"}}"#,
    ] {
        let cfg = ConfiguredRule {
            name: "no-collect-in-mutation".into(),
            options: json::unmarshal(raw).expect("valid json"),
        };
        assert!(registry::create_rule(&cfg).is_err(), "expected error for options {raw}");
    }
}
