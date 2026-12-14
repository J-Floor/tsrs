use std::collections::BTreeMap;

use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_no_incompatible_assertion_types() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "no-incompatible-assertion-types",
        &[
            ValidCase::ts(
                r"
            import { expect, test } from 'vitest';

            test('matching types', () => {
              const count: number = 1;
              const title: string = '1';
              const enabled: boolean = true;

              expect(title).toBe(String(count));
              expect(enabled).toEqual(true);
            });
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';

            const count = 42;
            const title = 'ready';
            expect(count).toBe(42);
            expect(title).toBe('other');
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';

            const value: string | number = Math.random() > 0.5 ? 'hello' : 42;
            expect(value).toBe(42);
            expect(value).toBe('hello');
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';

            const actual: number | string = Math.random() > 0.5 ? 1 : 'hello';
            const expected: boolean | string = Math.random() > 0.5 ? true : 'world';
            expect(actual).toBe(expected);
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';

            const result: any = readValue();
            const value: unknown = readValue();
            expect(result).toBe(42);
            expect(value).toEqual('ready');
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';

            declare function readValue(): any;

            let value: number = 1;
            value = readValue();
            expect(value).toBe('1');
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';

            declare function readValue(): any;

            let value: number = 1;

            function mutate() {
              value = readValue();
            }

            mutate();
            expect(value).toBe('1');
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';

            declare function readValue(): any;

            let user: { id: number } = { id: 1 };
            user = readValue();
            expect(user.id).toBe('1');
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';

            function same<T>(actual: T, expected: number) {
              expect(actual).toBe(expected);
            }
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';

            const user = { id: 1, name: 'Alice' };
            expect(user).toStrictEqual({ id: 1, name: 'Alice' });
          ",
            ),
            ValidCase::ts(
                r"
            import { expect, vi } from 'vitest';

            const mockedNumber = vi.fn((): number => 1);
            mockedNumber.mockReturnValue(undefined as never);
            expect(mockedNumber()).toBe(undefined);
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';

            expect(null).toBe(true);
          ",
            ),
            ValidCase::ts(
                r"
            import assert from 'node:assert/strict';

            const startedAt: Date = new Date();
            assert.strictEqual(startedAt, 1);
          ",
            ),
            ValidCase::ts(
                r"
            import assert from 'node:assert';

            const count = 1;
            const title = '1';
            assert.equal(count, title);
            assert.notEqual(count, title);
          ",
            ),
            ValidCase::ts(
                r"
            import assert from 'node:assert';

            const count: number = 1;
            const title: string = '1';
            assert.deepEqual(count, title);
            assert.notDeepEqual(count, title);
          ",
            ),
            ValidCase::ts(
                r"
            import assert from 'node:assert';
            import assertStrict from 'node:assert/strict';

            const count: number = 1;
            const title: string = '1';
            assert.deepEqual(count, title);
            assertStrict.ok(count);
          ",
            ),
            ValidCase::ts(
                r"
            import 'cypress';
            import assert from 'node:assert';

            const count: number = 1;
            const title: string = '1';
            assert.deepEqual(count, title);
          ",
            ),
            ValidCase::ts(
                r"
            import { assert } from 'chai';

            const price = 19.99;
            assert.equal(price, '19.99');
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'chai';

            const version: number = 3;
            expect(version).to.equal(3);
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'chai';

            let messageErrorValue = false;

            try {
              throw 'boo!';
            } catch (e) {
              messageErrorValue = e;
            }

            expect(messageErrorValue).to.equal('boo!');
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';

            const id: number = 123;
            const otherId: number = 123;
            const name: string = '123';

            expect(id).toEqual(otherId);
            expect(name).toStrictEqual('123');
          ",
            ),
            ValidCase::ts(
                r"
            import assert from 'node:assert';

            const port: number = 8080;
            const portCopy: number = 8080;

            assert.deepStrictEqual(port, portCopy);
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'chai';

            const versionText: string = '3';

            expect(versionText).to.deep.equal('3');
            expect(versionText).to.eql('3');
          ",
            ),
            ValidCase::ts(
                r"
            import 'cypress';

            const count: number = 1;
            const otherCount: number = 1;

            cy.wrap(count).should('deep.equal', otherCount);
            cy.wrap(count).should('not.deep.equal', 2);
          ",
            ),
            ValidCase::ts(
                r"
            import 'chai/register-should';

            const timeout: number = 1000;
            timeout.should.equal(1000);
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';

            const value = 1;
            expect(value).toBeTruthy();
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';

            type UserId = number & { readonly _brand: unique symbol };
            const id = 1 as UserId;
            expect(id).toBe('hello');
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';

            function reset(): void {}
            expect(reset()).toBe(true);
          ",
            ),
        ],
        &[
            InvalidCase::ts(
                r"
            import { expect, test } from 'vitest';

            test('assertions on dissimilar types', () => {
              const count: number = 1;
              const title: string = '1';
              const enabled: boolean = true;

              expect(title).toBe(count);
              expect(enabled).not.toEqual('true');
            });
          ",
                vec![
                    ExpectedError::id("incompatibleStaticTypes"),
                    ExpectedError::id("incompatibleStaticTypes"),
                ],
            ),
            InvalidCase::ts(
                r"
            import assert from 'node:assert/strict';
            import test from 'node:test';

            test('assertions on dissimilar types', () => {
              const count: number = 1;
              const title: string = '1';
              const enabled: boolean = true;

              assert.deepEqual(count, title);
              assert.notDeepEqual(enabled, 1);
              assert.deepStrictEqual(count, title);
              assert.notDeepStrictEqual(enabled, 1);
            });
          ",
                vec![
                    ExpectedError::id("incompatibleStaticTypes"),
                    ExpectedError::id("incompatibleStaticTypes"),
                    ExpectedError::id("incompatibleStaticTypes"),
                    ExpectedError::id("incompatibleStaticTypes"),
                ],
            ),
            InvalidCase::ts(
                r"
            import { expect } from 'vitest';

            const id: number = 123;
            const name: string = '123';
            const score: number = 10;
            const scoreText: string = '10';

            expect(id).toEqual(name);
            expect(score).toStrictEqual(scoreText);
          ",
                vec![
                    ExpectedError::id("incompatibleStaticTypes"),
                    ExpectedError::id("incompatibleStaticTypes"),
                ],
            ),
            InvalidCase::ts(
                r"
            import { expect } from 'vitest';

            function getCount(): number {
              return 1;
            }

            expect(getCount()).toBe('1');
          ",
                vec![ExpectedError::id("incompatibleStaticTypes")],
            ),
            InvalidCase::ts(
                r"
            import { expect } from 'vitest';

            let value: number | string = 1;
            value = 'ready';

            expect(value).toBe(true);
          ",
                vec![ExpectedError::id("incompatibleStaticTypes")],
            ),
            InvalidCase::ts(
                r"
            import { expect } from 'vitest';

            let value: number | string;

            if (Math.random() > 0.5) {
              value = 'ready';
            } else {
              value = 1;
            }

            if (typeof value === 'string') {
              expect(value).toBe(true);
            }
          ",
                vec![ExpectedError::id("incompatibleStaticTypes")],
            ),
            InvalidCase::ts(
                r"
            import { expect } from 'vitest';

            let user: { id: string } | { id: number };

            if (Math.random() > 0.5) {
              user = { id: 'ready' };
            } else {
              user = { id: 1 };
            }

            if (typeof user.id === 'string') {
              expect(user.id).toBe(true);
            }
          ",
                vec![ExpectedError::id("incompatibleStaticTypes")],
            ),
            InvalidCase::ts(
                r"
            import { expect } from 'vitest';

            const token: symbol = Symbol('token');
            expect(token).toBe(1);
          ",
                vec![ExpectedError::id("incompatibleStaticTypes")],
            ),
            InvalidCase::ts(
                r"
            import { assert } from 'chai';

            const quantity: number = 2;
            const quantityText: string = '2';
            const inStock: boolean = true;

            assert.deepEqual(quantity, quantityText);
            assert.notDeepEqual(inStock, 1);
          ",
                vec![
                    ExpectedError::id("incompatibleStaticTypes"),
                    ExpectedError::id("incompatibleStaticTypes"),
                ],
            ),
            InvalidCase::ts(
                r"
            import { expect } from 'chai';

            const version: number = 3;
            const versionText: string = '3';
            const deprecated: boolean = false;

            expect(version).to.deep.equal(versionText);
            expect(deprecated).to.eql(version);
          ",
                vec![
                    ExpectedError::id("incompatibleStaticTypes"),
                    ExpectedError::id("incompatibleStaticTypes"),
                ],
            ),
            InvalidCase::ts(
                r"
            import 'chai/register-should';

            const timeout: number = 1000;
            const timeoutText: string = '1000';

            timeout.should.deep.equal(timeoutText);
            timeout.should.deep.equal('1000');
          ",
                vec![
                    ExpectedError::id("incompatibleStaticTypes"),
                    ExpectedError::id("incompatibleStaticTypes"),
                ],
            ),
            InvalidCase::ts(
                r"
            import { expect } from '@playwright/test';

            const pageTitle: string = 'Home';
            const expectedCount: number = 1;
            expect(pageTitle).toBe(expectedCount);
          ",
                vec![ExpectedError::id("incompatibleStaticTypes")],
            ),
            InvalidCase::ts(
                r"
            import 'cypress';

            const id: number = 1;
            const idText: string = '1';
            cy.wrap(id).should('deep.equal', idText);
            cy.wrap(true).should('deep.equal', id);
          ",
                vec![
                    ExpectedError::id("incompatibleStaticTypes"),
                    ExpectedError::id("incompatibleStaticTypes"),
                ],
            ),
            InvalidCase::ts(
                r"
            import 'cypress';

            const count: number = 1;
            const label: string = '1';
            cy.wrap(count).should('not.deep.equal', label);
          ",
                vec![ExpectedError::id("incompatibleStaticTypes")],
            ),
            InvalidCase::ts(
                r"
            import { expect } from 'vitest';

            const big: bigint = 1n;
            const count: number = 1;
            expect(big).toBe(count);
          ",
                vec![ExpectedError::id("incompatibleStaticTypes")],
            ),
            InvalidCase::ts(
                r"
            import { expect } from 'vitest';

            const token: symbol = Symbol('token');
            const name: string = 'token';
            expect(token).toBe(name);
          ",
                vec![ExpectedError::id("incompatibleStaticTypes")],
            ),
        ],
    );
}

#[test]
fn test_no_incompatible_assertion_types_javascript() {
    let dir = minimal_fixture_dir();
    let js_files = BTreeMap::from([
        (
            "niat-js/tsconfig.json".to_owned(),
            r#"{
  "compilerOptions": {
    "allowJs": true,
    "checkJs": true,
    "noEmit": true,
    "noImplicitAny": true,
    "strict": false,
    "lib": ["ESNext", "DOM"]
  },
  "files": ["placeholder.js"]
}"#
            .to_owned(),
        ),
        (
            "niat-js/package.json".to_owned(),
            r#"{
  "devDependencies": {
    "jasmine-node": "1.16.2"
  }
}"#
            .to_owned(),
        ),
    ]);

    run_rule_tester(
        &dir,
        "no-incompatible-assertion-types",
        &[ValidCase::new(
            r"
            var date = new Date(0);
            date.toISOString = function () {
              return 1;
            };

            expect(date.toJSON()).toBe(1);
          ",
            "niat-js/placeholder.js",
        )
        .with_extra_files(js_files.clone())],
        &[InvalidCase::new(
            r"
            import { expect } from 'vitest';

            /** @type {number} */
            const count = 1;
            /** @type {string} */
            const title = '1';

            expect(count).toBe(title);
          ",
            "niat-js/placeholder.js",
            vec![ExpectedError::id("incompatibleStaticTypes")],
        )
        .with_extra_files(js_files)],
    );
}
