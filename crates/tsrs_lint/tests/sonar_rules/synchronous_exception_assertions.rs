use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_synchronous_exception_assertions() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "synchronous-exception-assertions",
        &[
            ValidCase::ts(
                r"
            import { expect } from 'vitest';
            function makeCallback(): () => void { return () => {}; }
            expect(makeCallback()).toThrow();
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';
            const value: any = 42;
            expect(value).toThrow();
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';
            const value: unknown = 42;
            expect(value).toThrow();
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';
            function check<T>(value: T) { expect(value).toThrow(); }
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';
            expect(Promise.resolve(42)).rejects.toThrow();
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';
            expect(Promise.resolve(42)).rejects.not.toThrow();
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';
            declare const value: (() => void) | string;
            expect(value).toThrow();
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';
            declare const value: object;
            expect(value).custom.toThrow();
          ",
            ),
            ValidCase::ts(
                r"
            import type { expect } from 'vitest';
            declare const value: object;
            expect(value).toThrow();
          ",
            ),
            ValidCase::ts(
                r"
            declare const value: object;
            expect(value).toThrow();
          ",
            ),
            ValidCase::ts(
                r"
            import { expect as importedExpect } from 'vitest';
            function expect(value: object) { return { toThrow() {} }; }
            expect({}).toThrow();
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';
            declare const value: object;
            expect(() => value).toThrowError();
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';
            declare const value: object;
            expect(value)['toThrow']();
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';
            expect(async function* stream() { yield 1; }).toThrow();
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';
            declare const value: object;
            expect(value).toThrow().foo();
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';
            declare const value: object;
            expect(value).not().toThrow();
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';
            expect(parseConfig()).toThrow();
          ",
            ),
        ],
        &[
            InvalidCase::ts(
                r"
            import { expect } from 'vitest';
            declare const value: object;
            expect(value, 'must throw').toThrow();
          ",
                vec![ExpectedError::id("nonCallable").with_suggestions(vec![])],
            ),
            InvalidCase::ts(
                r"
            import { expect } from 'vitest';
            function parseConfig(input: string): object { return {}; }
            expect(parseConfig('input')).toThrow(SyntaxError);
          ",
                vec![ExpectedError::id("nonCallable").with_suggestions(vec!["wrapInCallback"])],
            ),
            InvalidCase::ts(
                r"
            import { expect } from 'vitest';
            function parseConfig(input: string): object { return {}; }
            expect(parseConfig('input')).toThrowError(SyntaxError);
          ",
                vec![ExpectedError::id("nonCallable").with_suggestions(vec!["wrapInCallback"])],
            ),
            InvalidCase::ts(
                r"
            import { expect } from 'bun:test';
            function parseConfig(input: string): object { return {}; }
            expect(parseConfig('input')).toThrowError(SyntaxError);
          ",
                vec![ExpectedError::id("nonCallable").with_suggestions(vec!["wrapInCallback"])],
            ),
            InvalidCase::ts(
                r"
            import { expect as check } from 'vitest';
            function parseConfig(): object { return {}; }
            check(parseConfig()).toThrow();
          ",
                vec![ExpectedError::id("nonCallable").with_suggestions(vec!["wrapInCallback"])],
            ),
            InvalidCase::ts(
                r"
            import * as vitest from 'vitest';
            declare const value: object;
            vitest.expect(value).toThrow();
          ",
                vec![ExpectedError::id("nonCallable").with_suggestions(vec![])],
            ),
            InvalidCase::ts(
                r"
            const { expect } = require('vitest');
            declare const value: object;
            expect(value).toThrow();
          ",
                vec![ExpectedError::id("nonCallable").with_suggestions(vec![])],
            ),
            InvalidCase::ts(
                r"
            declare const value: object;
            require('vitest').expect(value).toThrow();
          ",
                vec![ExpectedError::id("nonCallable").with_suggestions(vec![])],
            ),
            InvalidCase::ts(
                r"
            import { expect } from 'vitest';
            function parseConfig(): string | number { return ''; }
            expect(parseConfig()).toThrow();
          ",
                vec![ExpectedError::id("nonCallable").with_suggestions(vec!["wrapInCallback"])],
            ),
            InvalidCase::ts(
                r"
            import { expect } from 'vitest';
            function loadUser(): Promise<void> { return Promise.resolve(); }
            expect(loadUser()).toThrow();
          ",
                vec![ExpectedError::id("nonCallable").with_suggestions(vec![])],
            ),
            InvalidCase::ts(
                r"
            import { expect } from 'vitest';
            function loadUser(): Promise<void> | object { return Promise.resolve(); }
            expect(loadUser()).toThrow();
          ",
                vec![ExpectedError::id("nonCallable").with_suggestions(vec![])],
            ),
            InvalidCase::ts(
                r"
            import { expect } from 'vitest';
            function parseConfig(input: string): object { return {}; }
            expect(parseConfig('input')).not.toThrow();
          ",
                vec![ExpectedError::id("nonCallable").with_suggestions(vec!["wrapInCallback"])],
            ),
            InvalidCase::ts(
                r"
            import { expect } from 'vitest';
            class Config {}
            expect(new Config()).toThrow();
          ",
                vec![ExpectedError::id("nonCallable").with_suggestions(vec!["wrapInCallback"])],
            ),
            InvalidCase::ts(
                r"
            import { expect } from 'bun:test';
            expect(async () => { throw new Error('failure'); }).toThrow();
          ",
                vec![ExpectedError::id("asyncCallback").with_suggestions(vec![])],
            ),
            InvalidCase::ts(
                r"
            import { expect, test } from 'vitest';
            test('rejects', async () => {
              expect(async () => { throw new Error('failure'); }).toThrow('failure');
            });
          ",
                vec![
                    ExpectedError::id("asyncCallback")
                        .with_suggestions(vec!["useRejectionAssertion"]),
                ],
            ),
            InvalidCase::ts(
                r"
            import { expect, test } from 'vitest';
            test('rejects', async () => {
              expect(async () => { throw new Error('failure'); }).toThrowError('failure');
            });
          ",
                vec![
                    ExpectedError::id("asyncCallback")
                        .with_suggestions(vec!["useRejectionAssertion"]),
                ],
            ),
            InvalidCase::ts(
                r"
            import { expect, test } from '@jest/globals';
            test('rejects', async () => {
              expect(async () => { throw new Error('failure'); }).not.toThrow(Error);
            });
          ",
                vec![
                    ExpectedError::id("asyncCallback")
                        .with_suggestions(vec!["useRejectionAssertion"]),
                ],
            ),
            InvalidCase::ts(
                r"
            import { beforeEach, expect } from 'bun:test';
            beforeEach(async () => {
              expect(async function loadUser() { throw new Error('failure'); }).not.toThrow(Error);
            });
          ",
                vec![
                    ExpectedError::id("asyncCallback")
                        .with_suggestions(vec!["useRejectionAssertion"]),
                ],
            ),
            InvalidCase::ts(
                r"
            import { expect, test } from 'vitest';
            test.skip('rejects', async () => {
              expect(async () => { throw new Error('failure'); }).toThrow('failure');
            });
          ",
                vec![
                    ExpectedError::id("asyncCallback")
                        .with_suggestions(vec!["useRejectionAssertion"]),
                ],
            ),
            InvalidCase::ts(
                r"
            import { expect, it } from 'vitest';
            it.skip('rejects', async () => {
              expect(async () => { throw new Error('failure'); }).toThrow('failure');
            });
          ",
                vec![
                    ExpectedError::id("asyncCallback")
                        .with_suggestions(vec!["useRejectionAssertion"]),
                ],
            ),
            InvalidCase::ts(
                r"
            import { expect, test } from 'vitest';
            test('rejects', async () => {
              function check() {
                expect(async () => { throw new Error('failure'); }).toThrow();
              }
              check();
            });
          ",
                vec![ExpectedError::id("asyncCallback").with_suggestions(vec![])],
            ),
            InvalidCase::ts(
                r"
            import { expect, test } from 'vitest';
            test('rejects', () => {
              expect(async () => { throw new Error('failure'); }).toThrow();
            });
          ",
                vec![ExpectedError::id("asyncCallback").with_suggestions(vec![])],
            ),
            InvalidCase::ts(
                r"
            import { expect } from 'bun:test';
            function test(name: string, callback: () => Promise<void>) {
              callback();
            }
            test('rejects', async () => {
              expect(async () => { throw new Error('failure'); }).toThrow();
            });
          ",
                vec![ExpectedError::id("asyncCallback").with_suggestions(vec![])],
            ),
        ],
    );
}
