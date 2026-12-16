use std::collections::BTreeMap;

use tsrs_core::collections::OrderedMap;
use tsrs_core::json::Value;
use tsrs_lint::engine::Options;
use tsrs_lint::headless;
use tsrs_lint::payload::{Config, ConfiguredRule, Payload};
use tsrs_lint::protocol::MessageType;

use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

fn pkg_files(dir: &str, json: &str) -> BTreeMap<String, String> {
    BTreeMap::from([(format!("{dir}/package.json"), json.to_owned())])
}

fn apply_suggestion_output(
    code: &str,
    file_name: &str,
    extra_files: BTreeMap<String, String>,
    diag_idx: usize,
) -> String {
    let dir = minimal_fixture_dir();
    let cwd = dir.to_string_lossy().replace('\\', "/");
    let base = cwd.trim_end_matches('/');
    let path = format!("{base}/{file_name}");
    let mut overrides = OrderedMap::default();
    for (rel, content) in extra_files {
        overrides.insert(format!("{base}/{rel}"), content);
    }
    overrides.insert(path.clone(), code.to_owned());
    let payload = Payload {
        configs: vec![Config {
            file_paths: vec![path],
            rules: vec![ConfiguredRule { name: "explicit-test-skip".into(), options: Value::Null }],
        }],
        source_overrides: overrides,
        report_syntactic: false,
        report_semantic: false,
    };
    let frames = headless::run_payload(
        payload,
        Options { fix: true, fix_suggestions: true, ..Default::default() },
        cwd,
    )
    .expect("engine failed");
    let diags: Vec<Value> = frames
        .into_iter()
        .filter_map(|(mt, v)| (mt == MessageType::Diagnostic).then_some(v))
        .collect();
    let Value::Object(obj) = &diags[diag_idx] else {
        panic!("expected diagnostic object");
    };
    let Some(Value::Array(suggs)) = obj.get("suggestions") else {
        panic!("expected suggestions");
    };
    let Value::Object(sugg) = &suggs[0] else {
        panic!("expected suggestion object");
    };
    let Some(Value::Array(fixes)) = sugg.get("fixes") else {
        panic!("expected fixes");
    };
    let mut edits: Vec<(usize, usize, String)> = fixes
        .iter()
        .map(|f| {
            let Value::Object(fo) = f else {
                panic!("expected fix object");
            };
            let Some(Value::String(text)) = fo.get("text") else {
                panic!("expected fix text");
            };
            let Some(Value::Object(range)) = fo.get("range") else {
                panic!("expected fix range");
            };
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "JSON byte offset"
            )]
            let pos = match range.get("pos") {
                Some(Value::Integer(n)) => *n as usize,
                Some(Value::Number(n)) => *n as usize,
                _ => panic!("expected range.pos"),
            };
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "JSON byte offset"
            )]
            let end = match range.get("end") {
                Some(Value::Integer(n)) => *n as usize,
                Some(Value::Number(n)) => *n as usize,
                _ => panic!("expected range.end"),
            };
            (pos, end, text.clone())
        })
        .collect();
    edits.sort_by_key(|e| e.0);
    let mut out = String::new();
    let mut cursor = 0usize;
    for (pos, end, text) in edits {
        out.push_str(&code[cursor..pos]);
        out.push_str(&text);
        cursor = end;
    }
    out.push_str(&code[cursor..]);
    out
}

#[test]
fn test_explicit_test_skip() {
    let dir = minimal_fixture_dir();
    let jest_and_playwright_pkg =
        r#"{"devDependencies":{"jest":"30.0.0","@playwright/test":"1.49.0"}}"#;
    let jest_and_mocha_pkg = r#"{"devDependencies":{"jest":"30.0.0","mocha":"10.0.0"}}"#;
    let mocha_pkg = r#"{"devDependencies":{"mocha":"10.0.0"}}"#;

    run_rule_tester(
        &dir,
        "explicit-test-skip",
        &[
            ValidCase::ts(
                r"
import { it, expect } from '@jest/globals';
it('reorders columns', async () => {
  if (readOnlyMode) {
    return;
  }
  await db.reorderColumns();
  expect(db.columns).toEqual(['a', 'b']);
});
",
            ),
            ValidCase::ts(
                r"
import 'jasmine';
it('reorders columns', function () {
  if (readOnlyMode) {
    return;
  }
  db.reorderColumns();
  expect(db.columns).toEqual(['a', 'b']);
});
",
            ),
            ValidCase::ts(
                r"
import test from 'ava';
test('reorders columns', t => {
  if (readOnlyMode) {
    return;
  }
  db.reorderColumns();
  t.deepEqual(db.columns, ['a', 'b']);
});
",
            ),
            ValidCase::ts(
                r"
import { test } from 'qunit';
test('reorders columns', function (assert) {
  if (readOnlyMode) {
    return;
  }
  db.reorderColumns();
  assert.deepEqual(db.columns, ['a', 'b']);
});
",
            ),
            ValidCase::ts(
                r"
it('reorders columns', function () {
  if (readOnlyMode) {
    return;
  }
  db.reorderColumns();
  expect(db.columns).toEqual(['a', 'b']);
});
",
            ),
        ],
        &[
            InvalidCase::new(
                r"
import { test } from '@playwright/test';
test('checkout', async ({ page }) => {
  if (readOnlyMode) {
    return; // Noncompliant
  }
  await page.click('#reorder');
});
",
                "ets_jest_playwright/checkout.spec.ts",
                vec![
                    ExpectedError::id("playwright").with_suggestions(vec!["suggestPlaywrightSkip"]),
                ],
            )
            .preserve_filename()
            .with_extra_files(pkg_files("ets_jest_playwright", jest_and_playwright_pkg)),
            InvalidCase::new(
                r"
import { it } from 'mocha';
it('reorders columns', function () {
  if (readOnlyMode) {
    return; // Noncompliant
  }
  db.reorderColumns();
  expect(db.columns).toEqual(['a', 'b']);
});
",
                "ets_jest_mocha/reorder.spec.ts",
                vec![ExpectedError::id("mocha").with_suggestions(vec!["suggestMochaSkip"])],
            )
            .preserve_filename()
            .with_extra_files(pkg_files("ets_jest_mocha", jest_and_mocha_pkg)),
            InvalidCase::ts(
                r"
import { it as mochaIt } from 'mocha';
mochaIt.only('reorders columns', function () {
  if (readOnlyMode) {
    return; // Noncompliant
  }
  db.reorderColumns();
  expect(db.columns).toEqual(['a', 'b']);
});
",
                vec![ExpectedError::id("mocha").with_suggestions(vec!["suggestMochaSkip"])],
            ),
            InvalidCase::ts(
                r"
import { test } from '@playwright/test';
test('reorders columns', async ({ page }) => {
  if (readOnlyMode) {
    return; // Noncompliant
  }
  await page.click('#reorder');
});
",
                vec![
                    ExpectedError::id("playwright").with_suggestions(vec!["suggestPlaywrightSkip"]),
                ],
            ),
            InvalidCase::ts(
                r"
import { test as t } from '@playwright/test';
t('reorders columns', async ({ page }) => {
  if (readOnlyMode) {
    return; // Noncompliant
  }
  await page.click('#reorder');
});
",
                vec![
                    ExpectedError::id("playwright").with_suggestions(vec!["suggestPlaywrightSkip"]),
                ],
            ),
            InvalidCase::ts(
                r"
import test from 'node:test';
test('reorders columns', t => {
  if (readOnlyMode) {
    return; // Noncompliant
  }
  db.reorderColumns();
});
",
                vec![ExpectedError::id("nodeTest").with_suggestions(vec!["suggestNodeTestSkip"])],
            ),
            InvalidCase::ts(
                r"
import test from 'node:test';
test('reorders columns', () => {
  if (readOnlyMode) {
    return; // Noncompliant
  }
  db.reorderColumns();
});
",
                vec![ExpectedError::id("nodeTest").with_suggestions(vec![])],
            ),
            InvalidCase::ts(
                r"
import { it } from 'vitest';
it('reorders columns', async ({ skip }) => {
  if (readOnlyMode) {
    return; // Noncompliant
  }
  await db.reorderColumns();
});
",
                vec![ExpectedError::id("vitest").with_suggestions(vec!["suggestVitestSkip"])],
            ),
            InvalidCase::ts(
                r"
import { it } from 'vitest';
it('reorders columns', async ({ skip: mySkip }) => {
  if (readOnlyMode) {
    return; // Noncompliant
  }
  await db.reorderColumns();
});
",
                vec![ExpectedError::id("vitest").with_suggestions(vec!["suggestVitestSkip"])],
            ),
            InvalidCase::ts(
                r"
import { it } from 'vitest';
it('reorders columns', async (ctx) => {
  if (readOnlyMode) {
    return; // Noncompliant
  }
  await db.reorderColumns();
});
",
                vec![ExpectedError::id("vitest").with_suggestions(vec!["suggestVitestSkip"])],
            ),
            InvalidCase::ts(
                r"
import { it } from 'vitest';
it('reorders columns', async () => {
  if (readOnlyMode) {
    return; // Noncompliant
  }
  await db.reorderColumns();
});
",
                vec![ExpectedError::id("vitest").with_suggestions(vec![])],
            ),
            InvalidCase::ts(
                r"
import { test } from 'bun:test';
test('reorders columns', () => {
  if (readOnlyMode) {
    return; // Noncompliant
  }
  db.reorderColumns();
});
",
                vec![ExpectedError::id("bun").with_suggestions(vec!["suggestBunSkipIf"])],
            ),
            InvalidCase::ts(
                r"
import { test } from 'bun:test';
test.only('reorders columns', () => {
  if (readOnlyMode) {
    return; // Noncompliant
  }
  db.reorderColumns();
});
",
                vec![ExpectedError::id("bun").with_suggestions(vec![])],
            ),
            InvalidCase::ts(
                r"
import { it } from 'mocha';
it('reorders columns', function () {
  if (readOnlyMode) {
    return; // Noncompliant
  }
  db.reorderColumns();
});
",
                vec![ExpectedError::id("mocha").with_suggestions(vec!["suggestMochaSkip"])],
            ),
            InvalidCase::ts(
                r"
import { it } from 'mocha';
it('reorders columns', () => {
  if (readOnlyMode) {
    return; // Noncompliant
  }
  db.reorderColumns();
});
",
                vec![ExpectedError::id("mocha").with_suggestions(vec![])],
            ),
            // bun fixture
            InvalidCase::ts(
                r"import { test, expect } from 'bun:test';

test('reorders columns', () => {
  if (readOnlyMode) {
    return;
  }
  db.reorderColumns();
  expect(db.columns).toEqual(['a', 'b']);
});

test.skipIf(readOnlyMode)('reorders columns', () => {
  db.reorderColumns();
  expect(db.columns).toEqual(['a', 'b']);
});
",
                vec![ExpectedError::line("bun", 5).with_suggestions(vec!["suggestBunSkipIf"])],
            ),
            // node-test fixture
            InvalidCase::ts(
                r"import test from 'node:test';
import assert from 'node:assert/strict';

test('reorders columns', t => {
  if (readOnlyMode) {
    return;
  }
  db.reorderColumns();
  assert.deepEqual(db.columns, ['a', 'b']);
});

test('reorders columns', context => {
  if (readOnlyMode) {
    return;
  }
  db.reorderColumns();
  assert.deepEqual(db.columns, ['a', 'b']);
});

test('reorders columns', t => {
  if (readOnlyMode) {
    t.skip('Reordering is disabled in read-only mode');
    return;
  }
  db.reorderColumns();
  assert.deepEqual(db.columns, ['a', 'b']);
});

test('reorders columns', { skip: readOnlyMode }, t => {
  db.reorderColumns();
  assert.deepEqual(db.columns, ['a', 'b']);
});
",
                vec![
                    ExpectedError::line("nodeTest", 6)
                        .with_suggestions(vec!["suggestNodeTestSkip"]),
                    ExpectedError::line("nodeTest", 14)
                        .with_suggestions(vec!["suggestNodeTestSkip"]),
                ],
            ),
            // playwright fixture
            InvalidCase::ts(
                r"import { test, expect, test as pwTest } from '@playwright/test';

test('reorders columns', async ({ page }) => {
  if (readOnlyMode) {
    return;
  }
  await page.click('#reorder');
  await expect(page.locator('.column')).toHaveText(['a', 'b']);
});

test('reorders columns', async ({ page }) => {
  test.skip(readOnlyMode, 'Reordering is disabled in read-only mode');
  await page.click('#reorder');
  await expect(page.locator('.column')).toHaveText(['a', 'b']);
});

test('reorders columns', { tag: '@slow' }, async ({ page }) => {
  if (readOnlyMode) {
    return;
  }
  await page.click('#reorder');
  await expect(page.locator('.column')).toHaveText(['a', 'b']);
});

pwTest.only('reorders columns and focuses on this one', async ({ page }) => {
  if (readOnlyMode) {
    return;
  }
  await page.click('#reorder');
  await expect(page.locator('.column')).toHaveText(['a', 'b']);
});
",
                vec![
                    ExpectedError::line("playwright", 5)
                        .with_suggestions(vec!["suggestPlaywrightSkip"]),
                    ExpectedError::line("playwright", 19)
                        .with_suggestions(vec!["suggestPlaywrightSkip"]),
                    ExpectedError::line("playwright", 27)
                        .with_suggestions(vec!["suggestPlaywrightSkip"]),
                ],
            ),
            // vitest fixture
            InvalidCase::ts(
                r"import { it, expect, it as vitestIt } from 'vitest';

it('reorders columns', async () => {
  if (readOnlyMode) {
    return;
  }
  await db.reorderColumns();
  expect(db.columns).toEqual(['a', 'b']);
});

it('reorders columns', async ({ skip }) => {
  if (readOnlyMode) {
    skip();
  }
  await db.reorderColumns();
  expect(db.columns).toEqual(['a', 'b']);
});

it.sequential('reorders columns sequentially', async () => {
  if (readOnlyMode) {
    return;
  }
  await db.reorderColumns();
  expect(db.columns).toEqual(['a', 'b']);
});

vitestIt.concurrent('reorders columns concurrently', async () => {
  if (readOnlyMode) {
    return;
  }
  await db.reorderColumns();
  expect(db.columns).toEqual(['a', 'b']);
});
",
                vec![
                    ExpectedError::line("vitest", 5).with_suggestions(vec![]),
                    ExpectedError::line("vitest", 21).with_suggestions(vec![]),
                    ExpectedError::line("vitest", 29).with_suggestions(vec![]),
                ],
            ),
            // vitest ts fixture
            InvalidCase::ts(
                r"import { it, expect, type TestContext } from 'vitest';

interface Db {
  reorderColumns(): Promise<void>;
  columns: string[];
}

declare const db: Db;
declare const readOnlyMode: boolean;

it('reorders columns', async (): Promise<void> => {
  if (readOnlyMode) {
    return;
  }
  await db.reorderColumns();
  expect(db.columns).toEqual(['a', 'b']);
});

it('reorders columns', async ({ skip }: TestContext): Promise<void> => {
  if (readOnlyMode) {
    skip();
  }
  await db.reorderColumns();
  expect(db.columns).toEqual(['a', 'b']);
});
",
                vec![ExpectedError::line("vitest", 13).with_suggestions(vec![])],
            ),
            // mocha fixture (via package.json)
            InvalidCase::new(
                r"it('reorders columns', function () {
  if (readOnlyMode) {
    return;
  }
  db.reorderColumns();
  expect(db.columns).toEqual(['a', 'b']);
});

it('reorders columns', function () {
  if (readOnlyMode) {
    this.skip();
  }
  db.reorderColumns();
  expect(db.columns).toEqual(['a', 'b']);
});
",
                "ets_mocha/mocha.fixture.ts",
                vec![ExpectedError::line("mocha", 3).with_suggestions(vec!["suggestMochaSkip"])],
            )
            .preserve_filename()
            .with_extra_files(pkg_files("ets_mocha", mocha_pkg)),
            // mocha edge-cases fixture (via package.json)
            InvalidCase::new(
                r"// if/else: not a guard clause, both branches are meant to run.
it('handles both modes', () => {
  if (readOnlyMode) {
    return;
  } else {
    db.reorderColumns();
  }
  expect(db.columns).toEqual(['a', 'b']);
});

// Unconditional return with nothing after it: nothing is being skipped over.
it('does nothing special', () => {
  if (readOnlyMode) {
    return;
  }
});

// Return with a value: usually a promise/result, not a skip attempt.
it('returns a promise', () => {
  if (readOnlyMode) {
    return Promise.resolve();
  }
  db.reorderColumns();
});

// Return inside a nested callback: not a top-level statement of the test body.
it('processes each row', () => {
  rows.forEach(row => {
    if (row.ignored) {
      return;
    }
    process(row);
  });
  expect(db.columns).toEqual(['a', 'b']);
});

// Hooks are out of scope, only it/test callbacks are checked.
beforeEach(function () {
  if (readOnlyMode) {
    return;
  }
  db.reset();
});

// Only the first of several sequential guard clauses is checked.
it('checks two prerequisites', () => {
  if (readOnlyMode) {
    return;
  }
  if (!db.isConnected()) {
    return;
  }
  db.reorderColumns();
  expect(db.columns).toEqual(['a', 'b']);
});

// The `specify` alias is recognized like `it`/`test`.
specify('reorders columns', function () {
  if (readOnlyMode) {
    return;
  }
  db.reorderColumns();
  expect(db.columns).toEqual(['a', 'b']);
});

// A test already marked `.skip` can never be misreported as 'passed'.
it.skip('reorders columns', function () {
  if (readOnlyMode) {
    return;
  }
  db.reorderColumns();
  expect(db.columns).toEqual(['a', 'b']);
});

// `.only` still runs normally, so the anti-pattern still applies.
it.only('reorders columns', function () {
  if (readOnlyMode) {
    return;
  }
  db.reorderColumns();
  expect(db.columns).toEqual(['a', 'b']);
});

// Chained `.skipIf(...)(...)` declarations are not recognized as test cases at all.
it.skipIf(readOnlyMode)('reorders columns', () => {
  if (somethingElse) {
    return;
  }
  db.reorderColumns();
  expect(db.columns).toEqual(['a', 'b']);
});
",
                "ets_mocha/edge-cases.fixture.ts",
                vec![
                    ExpectedError::line("mocha", 48).with_suggestions(vec![]),
                    ExpectedError::line("mocha", 60).with_suggestions(vec!["suggestMochaSkip"]),
                    ExpectedError::line("mocha", 78).with_suggestions(vec!["suggestMochaSkip"]),
                ],
            )
            .preserve_filename()
            .with_extra_files(pkg_files("ets_mocha", mocha_pkg)),
        ],
    );
}

#[test]
fn test_explicit_test_skip_suggestion_outputs() {
    let bun_in = "\nimport { test } from 'bun:test';\ntest('reorders columns', () => {\n  if (readOnlyMode) {\n    return;\n  }\n  db.reorderColumns();\n});\n";
    let bun_expected = "\nimport { test } from 'bun:test';\ntest.skipIf(readOnlyMode)('reorders columns', () => {\n  db.reorderColumns();\n});\n";
    assert_eq!(
        apply_suggestion_output(bun_in, "ets_sugg_bun.ts", BTreeMap::new(), 0),
        bun_expected
    );

    let pw_in = "\nimport { test as t } from '@playwright/test';\nt('reorders columns', async ({ page }) => {\n  if (readOnlyMode) {\n    return;\n  }\n  await page.click('#reorder');\n});\n";
    let pw_expected = "\nimport { test as t } from '@playwright/test';\nt('reorders columns', async ({ page }) => {\n  t.skip(readOnlyMode);\n  await page.click('#reorder');\n});\n";
    assert_eq!(apply_suggestion_output(pw_in, "ets_sugg_pw.ts", BTreeMap::new(), 0), pw_expected);

    let vitest_in = "\nimport { it } from 'vitest';\nit('reorders columns', async ({ skip: mySkip }) => {\n  if (readOnlyMode) {\n    return;\n  }\n  await db.reorderColumns();\n});\n";
    let vitest_expected = "\nimport { it } from 'vitest';\nit('reorders columns', async ({ skip: mySkip }) => {\n  if (readOnlyMode) { mySkip(); }\n  await db.reorderColumns();\n});\n";
    assert_eq!(
        apply_suggestion_output(vitest_in, "ets_sugg_vitest.ts", BTreeMap::new(), 0),
        vitest_expected
    );

    let node_in = "\nimport test from 'node:test';\ntest('reorders columns', t => {\n  if (readOnlyMode) {\n    return;\n  }\n  db.reorderColumns();\n});\n";
    let node_expected = "\nimport test from 'node:test';\ntest('reorders columns', t => {\n  if (readOnlyMode) { t.skip(); return; }\n  db.reorderColumns();\n});\n";
    assert_eq!(
        apply_suggestion_output(node_in, "ets_sugg_node.ts", BTreeMap::new(), 0),
        node_expected
    );

    let mocha_in = "\nimport { it } from 'mocha';\nit('reorders columns', function () {\n  if (readOnlyMode) {\n    return;\n  }\n  db.reorderColumns();\n});\n";
    let mocha_expected = "\nimport { it } from 'mocha';\nit('reorders columns', function () {\n  if (readOnlyMode) { this.skip(); }\n  db.reorderColumns();\n});\n";
    assert_eq!(
        apply_suggestion_output(mocha_in, "ets_sugg_mocha.ts", BTreeMap::new(), 0),
        mocha_expected
    );
}
