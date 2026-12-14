use std::collections::BTreeMap;

use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

const JS_TSCONFIG: &str = r#"{
  "compilerOptions": {
    "allowJs": true,
    "checkJs": true,
    "noEmit": true,
    "strict": false,
    "lib": ["ESNext"]
  },
  "include": ["**/*"]
}"#;

fn pkg_files(subdir: &str, package_json: &str) -> BTreeMap<String, String> {
    BTreeMap::from([
        (format!("{subdir}/tsconfig.json"), JS_TSCONFIG.to_owned()),
        (format!("{subdir}/package.json"), package_json.to_owned()),
    ])
}

#[test]
fn test_no_trivial_assertions() {
    let dir = minimal_fixture_dir();
    let no_dep = pkg_files("nta-no-dependency", "{}");
    let mocha = pkg_files("nta-mocha", r#"{"devDependencies":{"mocha":"1.2.3"}}"#);
    let jest = pkg_files("nta-jest", r#"{"devDependencies":{"jest":"29.7.0"}}"#);
    let jasmine = pkg_files("nta-jasmine", r#"{"devDependencies":{"jasmine":"1.2.3"}}"#);
    let cypress = pkg_files("nta-cypress", r#"{"devDependencies":{"cypress":"1.2.3"}}"#);
    let playwright =
        pkg_files("nta-playwright", r#"{"devDependencies":{"@playwright/test":"1.2.3"}}"#);

    run_rule_tester(
        &dir,
        "no-trivial-assertions",
        &[
            ValidCase::new("expect(true).toBeTruthy();", "nta-no-dependency/test.js")
                .with_extra_files(no_dep.clone()),
            ValidCase::new("expect(true).to.be.true;", "nta-no-dependency/test.js")
                .with_extra_files(no_dep.clone()),
            ValidCase::new("assert(false);", "nta-no-dependency/test.js")
                .with_extra_files(no_dep),
            ValidCase::new("expect(true).toBeTruthy();", "nta-mocha/test.js")
                .with_extra_files(mocha),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';
            expect(isReady()).toBeTruthy();
          ",
            ),
            ValidCase::new(
                "let value = true; value = false; expect(value).toBeTruthy();",
                "nta-jest/test.js",
            )
            .with_extra_files(jest.clone()),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';
            let flag;
            const observer = { complete: () => { flag = true; } };
            observer.complete();
            expect(flag).toBeTruthy();
          ",
            ),
            ValidCase::new("var value = true; expect(value).toBeTruthy();", "nta-jest/test.js")
                .with_extra_files(jest.clone()),
            ValidCase::new(
                "const { value } = { value: true }; expect(value).toBeTruthy();",
                "nta-jest/test.js",
            )
            .with_extra_files(jest.clone()),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';
            const a = b;
            const b = a;
            expect(a).toBeTruthy();
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';
            expect(x).toBeTruthy();
            const x = true;
          ",
            ),
            ValidCase::new("function f(x) { expect(x).toBeTruthy(); }", "nta-jest/test.js")
                .with_extra_files(jest.clone()),
            ValidCase::new(
                "function f(undefined) { expect(undefined).toBeTruthy(); }",
                "nta-jest/test.js",
            )
            .with_extra_files(jest.clone()),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';
            import { CONST } from './constants';
            expect(CONST).toBeTruthy();
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';
            expect(count()).toBe(0);
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';
            expect(getUser()).toEqual({ id: 1 });
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';
            expect(1 + 1).toEqual(2);
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';
            expect(Math.sqrt(144)).toStrictEqual(12);
          ",
            ),
            ValidCase::ts(
                r"
            import assert from 'node:assert';
            assert.ok(loadConfig());
          ",
            ),
            ValidCase::ts(
                r#"
            import assert from 'node:assert';
            assert.fail("should not be called");
          "#,
            ),
            ValidCase::ts(
                r"
            import assert from 'node:assert';
            assert.notDeepEqual(1, '1');
          ",
            ),
            ValidCase::ts(
                r"
            import assert from 'node:assert/strict';
            function run(assert) {
              assert.deepEqual(1, '1');
            }
          ",
            ),
            ValidCase::ts(
                r"
            import assert from 'node:assert';
            assert.deepEqual(getValue(), {});
          ",
            ),
            ValidCase::ts(
                r"
            import assert from 'node:assert';
            assert.deepStrictEqual(getUser(), {});
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';
            expect(Boolean(value)).toBeTruthy();
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'chai';
            expect(getValue()).to.deep.equal({});
          ",
            ),
            ValidCase::ts(
                r"
            import { assert } from 'chai';
            assert.deepEqual(getValue(), {});
          ",
            ),
            ValidCase::ts(
                r"
            import { assert } from 'chai';
            assert.equal([], false);
          ",
            ),
            ValidCase::new("cy.wrap(getValue()).should('be.true');", "nta-cypress/test.js")
                .with_extra_files(cypress.clone()),
            ValidCase::new("cy.wrap(getValue()).should('be.null');", "nta-cypress/test.js")
                .with_extra_files(cypress.clone()),
            ValidCase::ts(
                r"
            import { expect } from '@playwright/test';
            expect(page.locator('h1')).toHaveText('Hello');
          ",
            ),
            ValidCase::ts(
                r"const { expect } = await import('vitest');
            expect(getValue()).toBeTruthy();",
            ),
            ValidCase::ts(
                r"const assert = await import('node:assert');
            assert.ok(getValue());",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';
            expect(getValue()).not.toBe(null);
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';
            expect(getValue()).not.toBe(undefined);
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'chai';
            expect(getValue()).to.be.true;
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'chai';
            expect(1).to.be.true;
          ",
            ),
            ValidCase::ts(
                r"
            import { assert } from 'chai';
            assert.isTrue(1);
          ",
            ),
            ValidCase::ts(
                r"
            import { assert } from 'chai';
            assert.isFalse(0);
          ",
            ),
            ValidCase::ts(
                r"
            import 'chai/register-should';
            getValue().should.not.be.null;
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'chai';
            expect(getValue()).to.equal(null);
          ",
            ),
            ValidCase::ts(
                r"
            import 'chai/register-should';
            getValue().should.equal(undefined);
          ",
            ),
            ValidCase::ts(
                r"
            import assert from 'node:assert';
            assert.strictEqual(getValue(), null);
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'chai';
            expect(getValue(), 'should match').to.equal(null);
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';
            expect(typeof getValue()).toBeTruthy();
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';
            expect(undefined).toBeDefined();
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';
            expect(null).not.toBeNull();
          ",
            ),
            ValidCase::ts(
                r"
            import assert from 'node:assert';
            assert(false);
          ",
            ),
            ValidCase::ts(
                r#"
            import assert from 'node:assert';
            assert(false, "should not be called");
          "#,
            ),
            ValidCase::ts(
                r"const { expect } = await import('vitest');
            expect(null).not.toBeNull();",
            ),
            ValidCase::ts(
                r"const assert = await import('node:assert');
            assert.ok(false);",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';
            expect(-1).toBeFalsy();
          ",
            ),
            ValidCase::ts(
                r"
            import assert from 'node:assert/strict';
            assert.ok(false);
          ",
            ),
            ValidCase::ts(
                r"
            import assert from 'node:assert';
            assert.strictEqual(1, 2);
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'chai';
            expect(undefined).to.exists;
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'chai';
            expect(null).to.exist;
          ",
            ),
            ValidCase::ts(
                r"
            import assert from 'node:assert';
            const flag = false;
            assert(flag);
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';
            expect(true).toBe(false);
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';
            expect(0 / 0).not.toBe(0 / 0);
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';
            expect(-0).toBe(0);
          ",
            ),
            ValidCase::ts(
                r"
            import assert from 'node:assert';
            assert.strictEqual(-0, 0);
          ",
            ),
            ValidCase::new("expect(0 / 0).toBe(0 / 0);", "nta-jasmine/test.js")
                .with_extra_files(jasmine.clone()),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';
            expect({}).not.toBeTruthy();
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';
            expect(~1).toBeTruthy();
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';
            expect(+10n).toBeTruthy();
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';
            expect(1 + 10n).toBe(11);
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';
            expect(1 instanceof Number).toBeTruthy();
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';
            expect(getValue() + 1).toBe(5);
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';
            expect(1 + getValue()).toBe(5);
          ",
            ),
        ],
        &[
            InvalidCase::ts(
                r"
            import assert from 'node:assert';
            assert.notStrictEqual(1, 2);
          ",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                r"
            import { expect } from 'vitest';
            expect(1).not.toBe(2);
          ",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                r"
            import { expect } from 'vitest';
            expect(true).toBeTruthy();
          ",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                r"
            import { expect } from 'vitest';
            expect(0).toBeFalsy();
          ",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                r"
            import { expect } from 'vitest';
            expect(undefined).not.toBeDefined();
          ",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                r"
            import { expect } from 'vitest';
            expect({}).toBeTruthy();
          ",
                vec![ExpectedError::id("freshPredicate")],
            ),
            InvalidCase::ts(
                r"
            import { expect } from 'vitest';
            expect(class {}).toBeDefined();
          ",
                vec![ExpectedError::id("freshPredicate")],
            ),
            InvalidCase::ts(
                r"
            import { expect } from 'vitest';
            expect(getValue()).toBe({});
          ",
                vec![
                    ExpectedError::id("freshIdentity")
                        .with_suggestions(vec!["suggestDeepEquality"]),
                ],
            ),
            InvalidCase::ts(
                r"
            import { expect } from 'vitest';
            expect([]).not.toBe(getValue());
          ",
                vec![
                    ExpectedError::id("freshIdentity")
                        .with_suggestions(vec!["suggestDeepEquality"]),
                ],
            ),
            InvalidCase::new(
                "expect(true).toBeTruthy();",
                "nta-jest/test.js",
                vec![ExpectedError::id("issue")],
            )
            .with_extra_files(jest.clone()),
            InvalidCase::new(
                "expect(true).toBeTruthy();",
                "nta-jasmine/test.js",
                vec![ExpectedError::id("issue")],
            )
            .with_extra_files(jasmine.clone()),
            InvalidCase::new(
                "expect(getValue()).toBe({});",
                "nta-jasmine/test.js",
                vec![
                    ExpectedError::id("freshIdentity")
                        .with_suggestions(vec!["suggestDeepEquality"]),
                ],
            )
            .with_extra_files(jasmine.clone()),
            InvalidCase::ts(
                r#"
            import assert from 'node:assert';
            assert.ok("ready");
          "#,
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                r"
            import assert from 'node:assert';
            assert.ok(function handler() {});
          ",
                vec![ExpectedError::id("freshPredicate")],
            ),
            InvalidCase::ts(
                r"
            import assert from 'node:assert';
            assert.strictEqual(getValue(), {});
          ",
                vec![
                    ExpectedError::id("freshIdentity")
                        .with_suggestions(vec!["suggestDeepEquality"]),
                ],
            ),
            InvalidCase::ts(
                r"
            import assert from 'node:assert';
            assert.notStrictEqual(getItems(), []);
          ",
                vec![
                    ExpectedError::id("freshIdentity")
                        .with_suggestions(vec!["suggestDeepEquality"]),
                ],
            ),
            InvalidCase::ts(
                r"
            import assert from 'node:assert';
            assert.strictEqual(getValue(), new Value());
          ",
                vec![
                    ExpectedError::id("freshIdentity")
                        .with_suggestions(vec!["suggestDeepEquality"]),
                ],
            ),
            InvalidCase::ts(
                r"
            import { strictEqual as same } from 'node:assert';
            same(getValue(), {});
          ",
                vec![ExpectedError::id("freshIdentity").with_suggestions(vec![])],
            ),
            InvalidCase::ts(
                r"
            import { expect } from 'chai';
            expect(true).to.be.true;
          ",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                r"
            import { expect } from 'chai';
            expect(true).to.be.ok;
          ",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                r"
            import { expect } from 'chai';
            expect(getValue()).to.equal({});
          ",
                vec![
                    ExpectedError::id("freshIdentity")
                        .with_suggestions(vec!["suggestDeepEquality"]),
                ],
            ),
            InvalidCase::ts(
                r#"
            import { assert } from 'chai';
            assert.ok("ready");
          "#,
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                r"
            import { assert } from 'chai';
            assert.isTrue(true);
          ",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                r"
            import { assert } from 'chai';
            assert.isFalse(false);
          ",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                r"
            import { assert } from 'chai';
            assert.strictEqual(getValue(), {});
          ",
                vec![
                    ExpectedError::id("freshIdentity")
                        .with_suggestions(vec!["suggestDeepEquality"]),
                ],
            ),
            InvalidCase::ts(
                r#"
            import 'chai/register-should';
            "done".should.be.ok;
          "#,
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                r"
            import 'chai/register-should';
            getValue().should.equal({});
          ",
                vec![
                    ExpectedError::id("freshIdentity")
                        .with_suggestions(vec!["suggestDeepEquality"]),
                ],
            ),
            InvalidCase::ts(
                r"
            import 'chai/register-should';
            ({}).should.be.ok;
          ",
                vec![ExpectedError::id("freshPredicate")],
            ),
            InvalidCase::ts(
                r"
            import { expect } from '@playwright/test';
            expect(true).toBeTruthy();
          ",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::new(
                "expect(true).toBeTruthy();",
                "nta-playwright/test.js",
                vec![ExpectedError::id("issue")],
            )
            .with_extra_files(playwright),
            InvalidCase::new(
                "expect(true).to.be.true;",
                "nta-cypress/test.js",
                vec![ExpectedError::id("issue")],
            )
            .with_extra_files(cypress.clone()),
            InvalidCase::new(
                "assert.strictEqual(getValue(), {});",
                "nta-cypress/test.js",
                vec![
                    ExpectedError::id("freshIdentity")
                        .with_suggestions(vec!["suggestDeepEquality"]),
                ],
            )
            .with_extra_files(cypress.clone()),
            InvalidCase::new(
                "cy.wrap(true).should('be.true');",
                "nta-cypress/test.js",
                vec![ExpectedError::id("issue")],
            )
            .with_extra_files(cypress.clone()),
            InvalidCase::new(
                "cy.wrap(null).should('be.null');",
                "nta-cypress/test.js",
                vec![ExpectedError::id("issue")],
            )
            .with_extra_files(cypress.clone()),
            InvalidCase::new(
                "cy.wrap(undefined).should('be.undefined');",
                "nta-cypress/test.js",
                vec![ExpectedError::id("issue")],
            )
            .with_extra_files(cypress.clone()),
            InvalidCase::new(
                "cy.wrap(false).should('not.be.ok');",
                "nta-cypress/test.js",
                vec![ExpectedError::id("issue")],
            )
            .with_extra_files(cypress.clone()),
            InvalidCase::new(
                "cy.wrap(true).should('exist').and('be.true');",
                "nta-cypress/test.js",
                vec![ExpectedError::id("issue"), ExpectedError::id("issue")],
            )
            .with_extra_files(cypress.clone()),
            InvalidCase::new(
                "cy.wrap(getValue()).should('equal', {});",
                "nta-cypress/test.js",
                vec![
                    ExpectedError::id("freshIdentity")
                        .with_suggestions(vec!["suggestDeepEquality"]),
                ],
            )
            .with_extra_files(cypress),
            InvalidCase::ts(
                r"const { expect } = await import('vitest');
            expect(true).toBeTruthy();",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                r"const { expect } = await import('vitest');
            expect(getValue()).toBe({});",
                vec![
                    ExpectedError::id("freshIdentity")
                        .with_suggestions(vec!["suggestDeepEquality"]),
                ],
            ),
            InvalidCase::ts(
                r"const assert = await import('node:assert');
            assert.strictEqual(getValue(), {});",
                vec![
                    ExpectedError::id("freshIdentity")
                        .with_suggestions(vec!["suggestDeepEquality"]),
                ],
            ),
            InvalidCase::ts(
                r"
            import { expect } from 'vitest';
            expect(!false).toBeTruthy();
          ",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                r"
            import assert from 'node:assert';
            assert.ok(!false);
          ",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                r"
            import { expect } from 'vitest';
            expect(true && false).toBeFalsy();
          ",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                r"
            import { expect } from 'vitest';
            expect(null ?? 'x').toBeTruthy();
          ",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                r"
            import { expect } from 'vitest';
            expect(new Map()).toBeTruthy();
          ",
                vec![ExpectedError::id("freshPredicate")],
            ),
            InvalidCase::ts(
                r"
            import { expect } from 'vitest';
            expect(`hello`).toBeTruthy();
          ",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                r"
            import assert from 'node:assert/strict';
            assert.strictEqual(getValue(), {});
          ",
                vec![
                    ExpectedError::id("freshIdentity")
                        .with_suggestions(vec!["suggestDeepEquality"]),
                ],
            ),
            InvalidCase::ts(
                r"
            import { assert } from 'chai';
            assert.notStrictEqual({}, getValue());
          ",
                vec![
                    ExpectedError::id("freshIdentity")
                        .with_suggestions(vec!["suggestDeepEquality"]),
                ],
            ),
            InvalidCase::ts(
                r"
            import 'chai/register-should';
            getValue().should.not.equal({});
          ",
                vec![
                    ExpectedError::id("freshIdentity")
                        .with_suggestions(vec!["suggestDeepEquality"]),
                ],
            ),
            InvalidCase::ts(
                r"
            import { assert } from 'chai';
            assert.strictEqual(getValue(), /value/);
          ",
                vec![
                    ExpectedError::id("freshIdentity")
                        .with_suggestions(vec!["suggestDeepEquality"]),
                ],
            ),
            InvalidCase::ts(
                r"
            import { assert } from 'chai';
            assert.notStrictEqual(getItems(), new Set());
          ",
                vec![
                    ExpectedError::id("freshIdentity")
                        .with_suggestions(vec!["suggestDeepEquality"]),
                ],
            ),
            InvalidCase::ts(
                r"
            import { expect } from 'chai';
            expect(true, 'should be true').to.be.true;
          ",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                r"
            import { expect } from 'chai';
            expect(getValue(), 'msg').to.equal({});
          ",
                vec![
                    ExpectedError::id("freshIdentity")
                        .with_suggestions(vec!["suggestDeepEquality"]),
                ],
            ),
            InvalidCase::ts(
                r"
            import { expect } from 'vitest';
            expect(true).toBe(true);
          ",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                r"
            import { expect } from 'vitest';
            expect(0 / 0).toBe(0 / 0);
          ",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                r"
            import assert from 'node:assert';
            assert.strictEqual(0 / 0, 0 / 0);
          ",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::new(
                "expect(-0).toBe(0);",
                "nta-jasmine/test.js",
                vec![ExpectedError::id("issue")],
            )
            .with_extra_files(jasmine.clone()),
            InvalidCase::ts(
                r"
            import assert from 'node:assert';
            assert.deepEqual(1, '1');
          ",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                r"
            import assert from 'node:assert';
            assert.notDeepEqual(1, 2);
          ",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                r"
            import 'cypress';
            import assert from 'node:assert';
            assert.deepEqual(1, '1');
          ",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                r"
            import { expect } from 'vitest';
            expect(/foo/).toBeTruthy();
          ",
                vec![ExpectedError::id("freshPredicate")],
            ),
            InvalidCase::ts(
                r"
            import { expect } from 'vitest';
            expect(getValue()).toBe(/foo/);
          ",
                vec![
                    ExpectedError::id("freshIdentity")
                        .with_suggestions(vec!["suggestDeepEquality"]),
                ],
            ),
            InvalidCase::ts(
                r"
            import { expect } from 'vitest';
            expect(void getValue()).toBeUndefined();
          ",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                r"
            import { expect } from 'vitest';
            expect(typeof undefined).toBe('undefined');
          ",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                r"
            import { expect } from 'chai';
            expect({}).to.exist;
          ",
                vec![ExpectedError::id("freshPredicate")],
            ),
            InvalidCase::ts(
                r"
            import { assert } from 'chai';
            assert.notExists(null);
          ",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::new(
                "const value = true; expect(value).toBeTruthy();",
                "nta-jest/test.js",
                vec![ExpectedError::id("issue")],
            )
            .with_extra_files(jest.clone()),
            InvalidCase::new(
                "const limit: number = 10 + 5; expect(limit).toBeTruthy();",
                "nta-jest/test.ts",
                vec![ExpectedError::id("issue")],
            )
            .with_extra_files(jest),
            InvalidCase::ts(
                r"
            import { expect } from 'vitest';
            const negated = !true;
            expect(negated).toBeFalsy();
          ",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                r"
            import { expect } from 'chai';
            const both = true && false;
            expect(both).to.be.false;
          ",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::new(
                "const greeting = `hello`; expect(greeting).toBeTruthy();",
                "nta-jasmine/test.js",
                vec![ExpectedError::id("issue")],
            )
            .with_extra_files(jasmine),
            InvalidCase::ts(
                r"
            import { expect } from 'vitest';
            const a = 1;
            const b = a;
            expect(b).toBe(1);
          ",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                r"
            import { expect } from 'vitest';
            const a = 5;
            const x = a + a;
            expect(x).toBe(10);
          ",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                r"
            import { expect } from 'vitest';
            test('x', () => {
              expect(answer).toBe(42);
            });
            const answer = 42;
          ",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                r"
            import { expect } from 'chai';
            const total = 4 * 25;
            expect(100).to.equal(total);
          ",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                "import { expect } from 'vitest';\nexpect(5 - 2).toBe(3);",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                "import { expect } from 'vitest';\nexpect(10 / 2).toBe(5);",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                "import { expect } from 'vitest';\nexpect(10 % 3).toBe(1);",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                "import { expect } from 'vitest';\nexpect(2 ** 3).toBe(8);",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                "import { expect } from 'vitest';\nexpect(2 === 2).toBeTruthy();",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                "import { expect } from 'vitest';\nexpect(2 !== 3).toBeTruthy();",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                "import { expect } from 'vitest';\nexpect(2 == '2').toBeTruthy();",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                "import { expect } from 'vitest';\nexpect(2 != 3).toBeTruthy();",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                "import { expect } from 'vitest';\nexpect(1 < 2).toBeTruthy();",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                "import { expect } from 'vitest';\nexpect(2 <= 2).toBeTruthy();",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                "import { expect } from 'vitest';\nexpect(2 > 1).toBeTruthy();",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                "import { expect } from 'vitest';\nexpect(2 >= 2).toBeTruthy();",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                "import { expect } from 'vitest';\nexpect(1 << 2).toBe(4);",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                "import { expect } from 'vitest';\nexpect(8 >> 2).toBe(2);",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                "import { expect } from 'vitest';\nexpect(8 >>> 1).toBe(4);",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                "import { expect } from 'vitest';\nexpect(6 & 3).toBe(2);",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                "import { expect } from 'vitest';\nexpect(4 | 1).toBe(5);",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                "import { expect } from 'vitest';\nexpect(5 ^ 1).toBe(4);",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                "import { expect } from 'vitest';\nexpect(0 || 5).toBeTruthy();",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                "import { expect } from 'vitest';\nexpect(+'5').toBe(5);",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                "import { expect } from 'vitest';\nexpect(false && getValue()).toBeFalsy();",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                "import { expect } from 'vitest';\nexpect(true || getValue()).toBeTruthy();",
                vec![ExpectedError::id("issue")],
            ),
            InvalidCase::ts(
                "import { expect } from 'vitest';\nexpect(5 ?? getValue()).toBe(5);",
                vec![ExpectedError::id("issue")],
            ),
        ],
    );
}

#[test]
fn test_no_trivial_assertions_js_semantics() {
    let dir = minimal_fixture_dir();
    let pairs: &[(&str, &str)] = &[
        ("'a' + 1", "\"a1\""),
        ("1 + '2'", "\"12\""),
        ("null + 1", "1"),
        ("undefined + 1", "(0 / 0)"),
        ("true + true", "2"),
        ("'5' * '2'", "10"),
        ("'5' - 2", "3"),
        ("'x' - 1", "(0 / 0)"),
        ("'' + null", "\"null\""),
        ("'' + undefined", "\"undefined\""),
        ("1.5 + ''", "\"1.5\""),
        ("0.1 + 0.2", "0.30000000000000004"),
        ("1e21 + ''", "\"1e+21\""),
        ("-0 + ''", "\"0\""),
        ("1 / 3 + ''", "\"0.3333333333333333\""),
        ("7 % -3", "1"),
        ("-7 % 3", "-1"),
        ("5.5 % 2", "1.5"),
        ("2 ** -1", "0.5"),
        ("(-8) ** (1/3)", "(0 / 0)"),
        ("0 ** 0", "1"),
        ("(-2) ** 2", "4"),
        ("2 ** 0.5", "1.4142135623730951"),
        ("1 ** (1/0)", "(0 / 0)"),
        ("null == undefined", "true"),
        ("null == 0", "false"),
        ("null == false", "false"),
        ("undefined == 0", "false"),
        ("'' == 0", "true"),
        ("'0' == false", "true"),
        ("'1' == 1", "true"),
        ("' 1 ' == 1", "true"),
        ("'0x10' == 16", "true"),
        ("'1e3' == 1000", "true"),
        ("true == 1", "true"),
        ("true == '1'", "true"),
        ("1n == 1", "true"),
        ("1n == '1'", "true"),
        ("1n == true", "true"),
        ("2n == '0x2'", "true"),
        ("'abc' == 'abc'", "true"),
        ("0 == -0", "true"),
        ("(0/0) == (0/0)", "false"),
        ("1n === 1", "false"),
        ("1n === 1n", "true"),
        ("'1' != 1", "false"),
        ("null != undefined", "false"),
        ("'b' > 'a'", "true"),
        ("'a' < 'B'", "false"),
        ("'10' < '9'", "true"),
        ("10 < '9'", "false"),
        ("'abc' < 'abd'", "true"),
        ("'a' <= 'a'", "true"),
        ("null >= 0", "true"),
        ("null > 0", "false"),
        ("undefined < 1", "false"),
        ("undefined >= 0", "false"),
        ("1n < 2", "true"),
        ("2 > 1n", "true"),
        ("1n < 1.5", "true"),
        ("1n <= 1", "true"),
        ("'1' < 2n", "true"),
        ("'x' < 1n", "false"),
        ("(0/0) <= 1", "false"),
        ("1 < (1/0)", "true"),
        ("1n < (1/0)", "true"),
        ("9007199254740993n > 9007199254740992", "true"),
        ("2n ** 3n", "8n"),
        ("7n / 2n", "3n"),
        ("-7n / 2n", "-3n"),
        ("-7n % 3n", "-1n"),
        ("1n << 3n", "8n"),
        ("-8n >> 1n", "-4n"),
        ("5n & 3n", "1n"),
        ("-5n & 3n", "3n"),
        ("5n | 3n", "7n"),
        ("5n ^ 3n", "6n"),
        ("1n + 2n", "3n"),
        ("2n * 3n", "6n"),
        ("3n - 5n", "-2n"),
        ("-(1n)", "-1n"),
        ("typeof 1n", "\"bigint\""),
        ("typeof null", "\"object\""),
        ("typeof 'a'", "\"string\""),
        ("typeof void 0", "\"undefined\""),
        ("1 << 33", "2"),
        ("-1 >>> 0", "4294967295"),
        ("-1 >> 31", "-1"),
        ("2147483648 | 0", "-2147483648"),
        ("1.9 | 0", "1"),
        ("5 & '3'", "1"),
        ("'8' >> 1", "4"),
        ("null | 5", "5"),
        ("undefined | 5", "5"),
        ("(0/0) | 1", "1"),
        ("1e10 | 0", "1410065408"),
        ("+'  12  '", "12"),
        ("+''", "0"),
        ("+'abc'", "(0 / 0)"),
        ("+null", "0"),
        ("+undefined", "(0 / 0)"),
        ("+true", "1"),
        ("-'3'", "-3"),
        ("-null", "-0"),
        ("!''", "true"),
        ("!'0'", "false"),
        ("!0n", "true"),
        ("!!'a'", "true"),
        ("+'0b11'", "3"),
        ("+'1_0'", "(0 / 0)"),
        ("+'Infinity'", "(1 / 0)"),
        ("+'-Infinity'", "(-1 / 0)"),
        ("+'.5'", "0.5"),
        ("+'5.'", "5"),
        ("+'+5'", "5"),
        ("0 || 'a'", "\"a\""),
        ("'' ?? 'a'", "\"\""),
        ("null ?? undefined", "undefined"),
        ("0 && 1", "0"),
        ("1 && 0", "0"),
        ("null || null", "null"),
        ("1n * 2n === 2n", "true"),
        ("'a' + 1n", "\"a1\""),
        ("1n + '1'", "\"11\""),
        ("1 + null + '1'", "\"11\""),
    ];

    let throwing_exprs: &[&str] = &[
        "1n >>> 1n",
        "1n / 0n",
        "1n % 0n",
        "2n ** -1n",
        "+1n",
        "1n + 1",
        "1n - 1",
        "1n << 1",
        "1n & 1",
        "1n | 1",
        "1n ^ 1",
        "1n ** 1",
        "1n * 1",
        "1n / 1",
        "1n % 1",
    ];

    let mut valid = Vec::with_capacity(pairs.len() + throwing_exprs.len() * 2);
    let mut invalid = Vec::with_capacity(pairs.len());

    for &(expr, expected) in pairs {
        valid.push(ValidCase::ts(format!(
            "import {{ expect }} from 'vitest';\nexpect({expr}).not.toBe({expected});"
        )));
        invalid.push(InvalidCase::ts(
            format!("import {{ expect }} from 'vitest';\nexpect({expr}).toBe({expected});"),
            vec![ExpectedError::id("issue")],
        ));
    }
    for &expr in throwing_exprs {
        valid.push(ValidCase::ts(format!(
            "import {{ expect }} from 'vitest';\nexpect({expr}).toBeDefined();"
        )));
        valid.push(ValidCase::ts(format!(
            "import {{ expect }} from 'vitest';\nexpect({expr}).toBeTruthy();"
        )));
    }

    run_rule_tester(&dir, "no-trivial-assertions", &valid, &invalid);
}
