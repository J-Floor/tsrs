use tsrs_core::collections::OrderedMap;
use tsrs_core::json::Value;
use tsrs_lint::engine::Options;
use tsrs_lint::headless;
use tsrs_lint::payload::{Config, ConfiguredRule, Payload};
use tsrs_lint::protocol::MessageType;

use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

fn run_rule_raw(code: &str, file_name: &str) -> Vec<Value> {
    let dir = minimal_fixture_dir();
    let cwd = dir.to_string_lossy().replace('\\', "/");
    let base = cwd.trim_end_matches('/');
    let path = format!("{base}/{file_name}");
    let mut overrides = OrderedMap::default();
    overrides.insert(path.clone(), code.to_owned());
    let payload = Payload {
        configs: vec![Config {
            file_paths: vec![path],
            rules: vec![ConfiguredRule {
                name: "no-duplicate-parameterized-test-case".into(),
                options: Value::Null,
            }],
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
    frames.into_iter().filter_map(|(mt, v)| (mt == MessageType::Diagnostic).then_some(v)).collect()
}

fn apply_diag_fixes(code: &str, diag: &Value) -> String {
    let Value::Object(obj) = diag else {
        panic!("expected diagnostic object");
    };
    let Some(Value::Array(fixes)) = obj.get("fixes") else {
        panic!("expected fixes array");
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
        assert!(pos >= cursor, "overlapping fixes: {pos} < {cursor}");
        out.push_str(&code[cursor..pos]);
        out.push_str(&text);
        cursor = end;
    }
    out.push_str(&code[cursor..]);
    out
}

#[test]
fn test_no_duplicate_parameterized_test_case() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "no-duplicate-parameterized-test-case",
        &[
            ValidCase::ts(
                r"
            import { test } from '@jest/globals';
            test.each([
              ['Alice', 'Hello, Alice!'],
              ['Bob', 'Hello, Bob!'],
              ['Carol', 'Hello, Carol!'],
            ])('greets %s', (name, expected) => expect(greet(name)).toBe(expected));
          ",
            ),
            ValidCase::ts(
                r"
            import { test } from 'vitest';
            const cases = [
              [1, 2],
              [2, 4],
            ];
            test.each(cases)('doubles %i', (value, expected) => expect(value * 2).toBe(expected));
          ",
            ),
            ValidCase::ts(
                r"
            import { test } from 'vitest';
            test.each([
              ['Alice', 'admin'],
              ['Alice', 'admin'],
            ])(() => {});
          ",
            ),
            ValidCase::ts(
                r"
            import { test } from 'vitest';
            test.each([
              [makeUser('Alice'), 'admin'],
              [makeUser('Bob'), 'user'],
              [makeUser('Alice'), 'editor'],
            ])('handles users', (user, role) => expect(user.role).toBe(role));
          ",
            ),
            ValidCase::ts(
                r"
            import { test } from '@playwright/test';
            test.describe('users', () => {
              [
                ['Alice', 'admin'],
                ['Alice', 'admin'],
              ].forEach(([name, role]) => test(name, () => expect(role).toBeDefined()));
            });
          ",
            ),
        ],
        &[
            InvalidCase::ts(
                r"
            import { test } from '@jest/globals';
            test.each([
              ['Alice', 'Hello, Alice!'],
              ['Bob', 'Hello, Bob!'],
              ['Alice', 'Hello, Alice!'],
            ])('greets %s', (name, expected) => expect(greet(name)).toBe(expected));
          ",
                vec![ExpectedError::id("duplicate")],
            ),
            InvalidCase::ts(
                r"
            import { test } from 'vitest';
            test.each([
              ['Alice', 'admin'],
              ['Bob', 'user'], // Keep this row
              ['Alice', 'admin'],
            ])('handles users', () => {});
          ",
                vec![ExpectedError::id("duplicate")],
            ),
            InvalidCase::ts(
                r"
            import { test } from 'vitest';
            test.each([
              ['Alice', 'admin'],
              ['Bob', 'user'],
              ['Alice', 'admin'], // Remove this row
              ['Carol', 'editor'],
            ])('handles users', () => {});
          ",
                vec![ExpectedError::id("duplicate")],
            ),
            InvalidCase::ts(
                r"
            import { test } from 'vitest';
            test.each([
              ['Alice', 'admin'],
              // Remove this duplicate row
              ['Alice', 'admin'],
            ])('handles users', () => {});
          ",
                vec![ExpectedError::id("duplicate")],
            ),
            InvalidCase::ts(
                r"
            import { suite } from 'vitest';
            suite.each([
              ['Alice', 'admin'],
              ['Bob', 'user'],
              ['Alice', 'admin'],
            ])('handles users', () => {});
          ",
                vec![ExpectedError::id("duplicate")],
            ),
            InvalidCase::ts(
                r"
            import { test } from 'vitest';
            const alice = { name: 'Alice' };
            const bob = { name: 'Bob' };
            test.each([
              [alice, 'Alice'],
              [bob, 'Bob'],
              [alice, 'Alice'],
            ])('handles users', (user, expected) => expect(user.name).toBe(expected));
          ",
                vec![ExpectedError::id("duplicate")],
            ),
            InvalidCase::ts(
                r"
            import { test } from 'vitest';
            const runCase = () => {};
            test.each([
              ['Alice', 'admin'],
              ['Bob', 'user'],
              ['Alice', 'admin'],
            ])('handles users', runCase);
          ",
                vec![ExpectedError::id("duplicate")],
            ),
            InvalidCase::ts(
                r"
            import { test } from 'bun:test';
            test.each([
              [makeGreeting('Alice'), 'Hello, Alice!'],
              [makeGreeting('Bob'), 'Hello, Bob!'],
              [makeGreeting('Alice'), 'Hello, Alice!'],
            ])('creates greetings', (greeting, expected) => expect(greeting).toBe(expected));
          ",
                vec![ExpectedError::id("duplicate")],
            ),
            InvalidCase::ts(
                r"
            import { test } from 'vitest';
            test.each([
              ['Alice', 'admin'],
              ['Bob', 'user'],
              ['Alice', 'admin'],
            ] as const)('handles users', () => {});
          ",
                vec![ExpectedError::id("duplicate")],
            ),
            InvalidCase::ts(
                r"
            import { test } from 'vitest';
            test.each([
              ['Alice', 'admin'],
              ['Bob', 'user'],
              ['Alice', 'admin'],
            ] satisfies string[][])('handles users', () => {});
          ",
                vec![ExpectedError::id("duplicate")],
            ),
            InvalidCase::ts(
                r"
            import { test } from 'vitest';
            test.each(<string[][]>[
              ['Alice', 'admin'],
              ['Bob', 'user'],
              ['Alice', 'admin'],
            ])('handles users', () => {});
          ",
                vec![ExpectedError::id("duplicate")],
            ),
            InvalidCase::ts(
                "import { test } from 'vitest';\ntest.each([\n  ['Alice'],\n  ['Alice'],\n  ['Alice'],\n])('handles users', () => {});",
                vec![ExpectedError::line("duplicate", 4)],
            ),
            InvalidCase::ts(
                r"
      import { test } from 'vitest';
      test.each([
        ['Alice', 'admin'],
        ['Bob', 'user'],
        ['Alice', 'admin'],
        ['Bob', 'user'],
        ['Alice', 'admin'],
      ])('handles users', () => {});
    ",
                vec![ExpectedError::id("duplicate"), ExpectedError::id("duplicate")],
            ),
        ],
    );
}

#[test]
fn test_no_duplicate_parameterized_test_case_fixes_and_secondaries() {
    // Trailing comment on preceding row
    let keep_comment = "\nimport { test } from 'vitest';\ntest.each([\n  ['Alice', 'admin'],\n  ['Bob', 'user'], // Keep this row\n  ['Alice', 'admin'],\n])('handles users', () => {});\n";
    let diags = run_rule_raw(keep_comment, "ndptc_fix_1.ts");
    assert_eq!(diags.len(), 1);
    assert_eq!(
        apply_diag_fixes(keep_comment, &diags[0]),
        "\nimport { test } from 'vitest';\ntest.each([\n  ['Alice', 'admin'],\n  ['Bob', 'user'], // Keep this row\n])('handles users', () => {});\n"
    );

    // Trailing comment on duplicate row itself
    let remove_comment = "\nimport { test } from 'vitest';\ntest.each([\n  ['Alice', 'admin'],\n  ['Bob', 'user'],\n  ['Alice', 'admin'], // Remove this row\n  ['Carol', 'editor'],\n])('handles users', () => {});\n";
    let diags = run_rule_raw(remove_comment, "ndptc_fix_2.ts");
    assert_eq!(diags.len(), 1);
    assert_eq!(
        apply_diag_fixes(remove_comment, &diags[0]),
        "\nimport { test } from 'vitest';\ntest.each([\n  ['Alice', 'admin'],\n  ['Bob', 'user'],\n  ['Carol', 'editor'],\n])('handles users', () => {});\n"
    );

    // Standalone leading comment before duplicate row
    let leading_comment = "\nimport { test } from 'vitest';\ntest.each([\n  ['Alice', 'admin'],\n  // Remove this duplicate row\n  ['Alice', 'admin'],\n])('handles users', () => {});\n";
    let diags = run_rule_raw(leading_comment, "ndptc_fix_3.ts");
    assert_eq!(diags.len(), 1);
    assert_eq!(
        apply_diag_fixes(leading_comment, &diags[0]),
        "\nimport { test } from 'vitest';\ntest.each([\n  ['Alice', 'admin'],\n])('handles users', () => {});\n"
    );

    // Consecutive duplicates + secondary labels
    let triple = "import { test } from 'vitest';\ntest.each([\n  ['Alice'],\n  ['Alice'],\n  ['Alice'],\n])('handles users', () => {});";
    let diags = run_rule_raw(triple, "ndptc_fix_4.ts");
    assert_eq!(diags.len(), 1);
    assert_eq!(
        apply_diag_fixes(triple, &diags[0]),
        "import { test } from 'vitest';\ntest.each([\n  ['Alice'],\n])('handles users', () => {});"
    );
    let Value::Object(obj) = &diags[0] else {
        panic!("expected object");
    };
    let Some(Value::Array(labeled)) = obj.get("labeled_ranges") else {
        panic!("expected labeled_ranges");
    };
    assert_eq!(labeled.len(), 2);

    // scopes_quickfix_test.go: applying only Bob's diagnostic leaves Alice duplicates intact
    let scoped = "\n      import { test } from 'vitest';\n      test.each([\n        ['Alice', 'admin'],\n        ['Bob', 'user'],\n        ['Alice', 'admin'],\n        ['Bob', 'user'],\n        ['Alice', 'admin'],\n      ])('handles users', () => {});\n    ";
    let diags = run_rule_raw(scoped, "ndptc_fix_scoped.ts");
    assert_eq!(diags.len(), 2);
    let bob_only = apply_diag_fixes(scoped, &diags[1]);
    assert!(
        bob_only.contains("['Alice', 'admin'],\n        ['Bob', 'user'],\n        ['Alice', 'admin'],\n        ['Alice', 'admin'],"),
        "unexpected bob-only output:\n{bob_only}"
    );
}
