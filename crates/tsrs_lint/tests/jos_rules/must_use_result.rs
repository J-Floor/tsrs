//! Port of `J-Floor/tsgolint`'s `internal/rules/must_use_result/must_use_result_test.go`.

use std::path::Path;

use tsrs_lint::payload::ConfiguredRule;
use tsrs_lint::registry;

use crate::helpers::{ExpectedError, InvalidCase, ValidCase, run_rule_tester};

const OPTIONS_JSON: &str = r#"{"consumers":{"fixtures/result.ts":["unwrap","unwrapLogged"],"fixtures/actions.ts":["trackResult","settleRosterAction"]},"resolverFile":"fixtures/withTimeout.ts"}"#;

const HELPERS: &str = r#"
import { err, errAsync, ok, type Result, ResultAsync } from "neverthrow";
import type { Refusal } from "./result.ts";

async function asyncResult(): Promise<Result<number, string>> {
  return Promise.resolve(ok(1));
}
function plainResult(value: number): Result<number, string> {
  return value > 0 ? ok(value) : err("negative");
}
function resultAsync(): ResultAsync<number, string> {
  return ResultAsync.fromSafePromise(Promise.resolve(1));
}
function refusal(): Result<number, Refusal> {
  return err({ type: "Forbidden" });
}
void [asyncResult, plainResult, resultAsync, refusal, errAsync];
"#;

fn case_code(body: &str) -> String {
    format!("{HELPERS}\n{body}")
}

fn valid_case(body: &str) -> ValidCase {
    ValidCase::new(case_code(body), "case.tsx").with_options(OPTIONS_JSON)
}

fn invalid_case(body: &str) -> InvalidCase {
    InvalidCase::new(case_code(body), "case.tsx", vec![ExpectedError::id("mustUseResult")])
        .with_options(OPTIONS_JSON)
}

#[test]
fn must_use_result_matches_go_tests() {
    let fixture_dir =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/must_use_result/fixtures");
    let with_timeout =
        std::fs::read_to_string(fixture_dir.join("withTimeout.ts")).expect("read withTimeout.ts");

    let valid = vec![
        // Uses of a Result (the probe's clean block).
        valid_case(
            r"export async function f(values: number[]) {
        const all = await Promise.all(values.map(async (value) => plainResult(value)));
        return all;
      }",
        ),
        valid_case(
            r"export async function f() {
        const first = await asyncResult();
        return first;
      }",
        ),
        valid_case(
            r"export async function f() {
        await resultAsync().then((result) => result.isOk());
      }",
        ),
        valid_case(
            r"export function f(values: number[]) {
        return values.map((value) => plainResult(value));
      }",
        ),
        // C1: only the real consumers exempt a Result handed to them.
        valid_case(
            r#"import { unwrap } from "./result.ts";
      export function f(): void {
        unwrap(refusal());
      }"#,
        ),
        valid_case(
            r#"import { unwrapLogged } from "./result.ts";
      export function f(): void {
        unwrapLogged(refusal(), "Merge");
      }"#,
        ),
        valid_case(
            r#"import { ignore } from "./packages/result/index.ts";
      export function f(): void {
        ignore(plainResult(1));
      }"#,
        ),
        ValidCase::new(
            case_code(
                r#"import { ignore } from "./packages/result/index.ts";
      export function f(): void {
        ignore(plainResult(1));
      }"#,
            ),
            "case.tsx",
        ),
        valid_case(
            r#"import { call, createActionError } from "./actions.ts";
      export async function f() {
        const { trackResult } = createActionError();
        await trackResult(call(Promise.resolve(1), "Could not save."));
      }"#,
        ),
        valid_case(
            r#"import { call, createActionError } from "./actions.ts";
      export function f() {
        const saveError = createActionError();
        void saveError.trackResult(call(Promise.resolve(1), "Could not save."));
      }"#,
        ),
        valid_case(
            r#"import { settleRosterAction } from "./actions.ts";
      export async function f() {
        await settleRosterAction("members", undefined, errAsync({ code: "Forbidden", message: "No." }));
      }"#,
        ),
        ValidCase::new(with_timeout, "withTimeout.ts")
            .with_options(OPTIONS_JSON)
            .preserve_filename(),
        // C2: the counterparts of the invalid cases below.
        valid_case(
            r"function onSave(handler: () => Promise<Result<number, string>>) {
        return handler;
      }
      export function f() {
        onSave(() => asyncResult());
      }",
        ),
        valid_case(
            r"function read(result: Result<number, string>): boolean {
        return result.isOk();
      }
      export async function f() {
        await resultAsync().then(read);
      }",
        ),
        valid_case(
            r"let latest: Promise<Result<number, string>> | undefined;
      export function f() {
        latest = asyncResult();
        return latest;
      }",
        ),
        // Fix 1: a parenthesised initializer is still the function passed to safeTry.
        valid_case(
            r#"import { safeTry } from "neverthrow";
      export function f() {
        const body = (function* () {
          const v = yield* plainResult(1);
          return ok(v);
        });
        return safeTry(body);
      }"#,
        ),
        // Fix 6: tsgo has no ChainExpression, so an optional call is the call itself.
        valid_case(
            r"declare const holder: { get(): Result<number, Refusal> } | undefined;
      export class A {
        f = holder?.get();
      }",
        ),
        valid_case(
            r#"import { unwrap } from "./result.ts";
      declare const holder: { get(): Result<number, Refusal> } | undefined;
      export function f(): void {
        unwrap(holder?.get());
      }"#,
        ),
        // Fix 2: a `typeof` of the variable is a type-level use, as in the JS rule.
        valid_case(
            r"export function f(): void {
        const r = plainResult(1);
        type T = typeof r;
      }",
        ),
        // Fix 4: `using` is block-scoped, so a use in the same block counts.
        valid_case(
            r"export function f(flag: boolean): void {
        if (flag) {
          using r = plainResult(1);
          r.isErr();
        }
      }",
        ),
    ];

    let invalid = vec![
        // The probe's holes.
        invalid_case("export function f() { void asyncResult(); }"),
        invalid_case("export function f() { asyncResult(); }"),
        invalid_case(
            r"export async function f(values: number[]) {
        await Promise.all(values.map(async (value) => plainResult(value)));
      }",
        ),
        invalid_case(
            r"export function f(values: number[]) {
        void Promise.all(values.map(async () => asyncResult()));
      }",
        ),
        invalid_case("export async function f() { await resultAsync().then(() => null); }"),
        invalid_case("export function f() { setTimeout(() => plainResult(1), 0); }"),
        invalid_case(
            r#"export const f = () => <button type="button" onClick={() => asyncResult()} />;"#,
        ),
        invalid_case(
            r#"export const f = () => <button type="button" onClick={() => void asyncResult()} />;"#,
        ),
        invalid_case(
            r#"export const f = () => <button type="button" onClick={() => void plainResult(1)} />;"#,
        ),
        invalid_case(
            r#"export const f = () => (
        <button
          type="button"
          onClick={() => {
            return plainResult(2);
          }}
        />
      );"#,
        ),
        // C1: a lookalike of a consumer's name does not consume.
        invalid_case(
            r#"import { unwrap } from "./lookalikes.ts";
      export function f(): void {
        unwrap(plainResult(1));
      }"#,
        ),
        invalid_case(
            r#"import { ignore } from "./lookalikes.ts";
      export function f(): void {
        ignore(plainResult(1));
      }"#,
        ),
        invalid_case(
            r#"import { trackResult } from "./lookalikes.ts";
      export function f(): void {
        trackResult(plainResult(1));
      }"#,
        ),
        invalid_case(
            r#"export function f() {
        return new Promise<Result<number, string>>((resolve) => {
          resolve(err("late"));
        });
      }"#,
        ),
        // C2: a callback typed void | Promise<void> discards what it returns.
        invalid_case(
            r"function onCommit(handler: () => void | Promise<void>) {
        return handler;
      }
      export function f() {
        onCommit(() => asyncResult());
      }",
        ),
        // Without options, no function consumes a Result.
        InvalidCase::new(
            case_code(
                r#"import { unwrap } from "./result.ts";
      export function f(): void {
        unwrap(refusal());
      }"#,
            ),
            "case.tsx",
            vec![ExpectedError::id("mustUseResult")],
        ),
        // C2: a named .then handler that takes nothing drops the Result.
        invalid_case(
            r"function ignore(): null {
        return null;
      }
      export async function f() {
        await resultAsync().then(ignore);
      }",
        ),
        // Fix 3: two declarations that only read each other are a cycle, not a use.
        invalid_case(
            r"export function f(flag: boolean) {
        var a: Result<number, string> = flag ? plainResult(1) : b;
        var b: Result<number, string> = a;
      }",
        ),
        // Fix 4: `await using` is not a plain const, so safeTry does not take it.
        invalid_case(
            r#"import { safeTry } from "neverthrow";
      export async function f() {
        await using body = (function* () {
          const v = yield* plainResult(1);
          return ok(v);
        });
        return safeTry(body);
      }"#,
        ),
    ];

    run_rule_tester(&fixture_dir, "must-use-result", &valid, &invalid);
}

#[test]
fn must_use_result_rejects_malformed_options() {
    for raw in [
        r#""bad""#,
        r#"{"consumers":123}"#,
        r#"{"consumers":{"a.ts":"not-an-array"}}"#,
        r#"{"consumers":{"a.ts":[1]}}"#,
        r#"{"resolverFile":42}"#,
    ] {
        let options = tsrs_core::json::unmarshal(raw).unwrap();
        let config = ConfiguredRule { name: "must-use-result".into(), options };
        assert!(registry::create_rule(&config).is_err(), "expected error for {raw}");
    }
}
