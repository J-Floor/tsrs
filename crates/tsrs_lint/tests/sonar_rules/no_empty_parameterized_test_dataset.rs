use std::collections::BTreeMap;

use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_no_empty_parameterized_test_dataset() {
    let dir = minimal_fixture_dir();
    let jest_pkg = BTreeMap::from([(
        "neptd_jest/package.json".to_owned(),
        r#"{"dependencies":{"jest":"^29.0.0"}}"#.to_owned(),
    )]);

    run_rule_tester(
        &dir,
        "no-empty-parameterized-test-dataset",
        &[
            ValidCase::ts(
                r"
            import { test } from '@jest/globals';
            test.each([[1]])('case %i', value => expect(value).toBe(1));
          ",
            ),
            ValidCase::ts(
                r"
            import { suite } from 'vitest';
            const cases: number[] = [[1]];
            suite.each(cases)('case %i', () => {});
          ",
            ),
            ValidCase::ts(
                r"
            import { test } from 'vitest';
            const cases: number[] = [];
            cases.push(1);
            test.each(cases)('case %i', () => {});
          ",
            ),
            ValidCase::ts(
                r"
            import { test } from 'vitest';
            test.skip.each([])('case %i', () => {});
          ",
            ),
            ValidCase::ts(
                r"
            import { test } from 'vitest';
            test.each(getCases())('case %i', () => {});
          ",
            ),
            ValidCase::ts(
                r"
            import { test } from 'vitest';
            test.each(getCases() as unknown[])('case %i', () => {});
          ",
            ),
            ValidCase::ts(
                r"
            import { test } from 'vitest';
            const cases = [];
            const alias = cases;
            test.each(alias)('case %i', () => {});
          ",
            ),
            ValidCase::ts(
                r"
            import { test } from 'vitest';
            const cases = [];
            test.todo.each(cases)('case %i', () => {});
          ",
            ),
            ValidCase::ts(
                r"
            import { test } from 'vitest';
            test.each([])();
          ",
            ),
            ValidCase::ts(
                r"
            import { test } from 'vitest';
            function f() {
              const test = { each: () => () => {} };
              test.each([])('case %i', () => {});
            }
          ",
            ),
            ValidCase::ts(
                r"
            import { it } from 'mocha';
            it.each([])('case %i', () => {});
          ",
            ),
            ValidCase::ts(
                r"
            import { test } from 'vitest';
            function f() {
              const cases: number[] = [];
              return () => test.each(cases)('case %i', () => {});
            }
            f();
          ",
            ),
            ValidCase::ts(
                r"
            import { test } from 'vitest';
            const cases = [];
            populate();
            test.each(cases)('case %i', () => {});
            function populate() { cases.push([1]); }
          ",
            ),
            ValidCase::ts(
                r"
            import { test } from 'vitest';
            let body = () => {};
            body = getBody();
            test.each([])('case %i', body);
          ",
            ),
            ValidCase::ts(
                r"
            import { test } from 'vitest';
            test.each([[], []])('case %i', () => {});
          ",
            ),
        ],
        &[
            InvalidCase::ts(
                r"
            import { test } from 'vitest';
            test.each([] as const)('case %i', () => {});
          ",
                vec![ExpectedError::id("emptyDataset")],
            ),
            InvalidCase::ts(
                r"
            import { test } from 'vitest';
            test.each([] satisfies unknown[])('case %i', () => {});
          ",
                vec![ExpectedError::id("emptyDataset")],
            ),
            InvalidCase::ts(
                r"
            import { test } from '@jest/globals';
            function body() {}
            test.each([])('case %i', body);
          ",
                vec![ExpectedError::id("emptyDataset")],
            ),
            InvalidCase::ts(
                r"
            import { test } from 'vitest';
            const body = () => {};
            test.each([])('case %i', body);
          ",
                vec![ExpectedError::id("emptyDataset")],
            ),
            InvalidCase::ts(
                r"
            import { test } from 'bun:test';
            const body = function () {};
            test.each([])('case %i', body);
          ",
                vec![ExpectedError::id("emptyDataset")],
            ),
            InvalidCase::ts(
                r"
            import { describe, test } from 'bun:test';
            test.each([])('case %i', () => {});
            describe.each([])('case %i', () => {});
          ",
                vec![ExpectedError::id("emptyDataset"), ExpectedError::id("emptyDataset")],
            ),
            InvalidCase::ts(
                r"
            import { test as bunTest } from 'bun:test';
            const cases = [];
            bunTest.each(cases)('case %i', () => {});
            cases.push(1);
          ",
                vec![ExpectedError::id("emptyDataset")],
            ),
            InvalidCase::new(
                r"
            test.each([])('case %i', () => {});
          ",
                "neptd_jest/test.ts",
                vec![ExpectedError::id("emptyDataset")],
            )
            .preserve_filename()
            .with_extra_files(jest_pkg),
            InvalidCase::ts(
                r"
            import { test } from '@jest/globals';
            test.each([])('case %i', () => {});
          ",
                vec![ExpectedError::id("emptyDataset")],
            ),
            InvalidCase::ts(
                r"
            import { it } from 'vitest';
            it.each([])('case %i', () => {});
          ",
                vec![ExpectedError::id("emptyDataset")],
            ),
            InvalidCase::ts(
                r"
            import { describe } from 'vitest';
            describe.each([])('case %i', () => {});
          ",
                vec![ExpectedError::id("emptyDataset")],
            ),
            InvalidCase::ts(
                r"
            import { test as check } from '@jest/globals';
            check.failing.each([])('case %i', () => {});
          ",
                vec![ExpectedError::id("emptyDataset")],
            ),
            InvalidCase::ts(
                r"
            const { test } = require('@jest/globals');
            test.each([])('case %i', () => {});
          ",
                vec![ExpectedError::id("emptyDataset")],
            ),
            InvalidCase::ts(
                r"
            import { describe } from 'vitest';
            describe.concurrent.each([])('case %i', () => {});
            describe.sequential.each([])('case %i', () => {});
          ",
                vec![ExpectedError::id("emptyDataset"), ExpectedError::id("emptyDataset")],
            ),
            InvalidCase::ts(
                r"
            import { suite } from 'vitest';
            const cases: number[] = [];
            suite.each(cases)('case %i', () => {});
            cases.push(1);
          ",
                vec![ExpectedError::id("emptyDataset")],
            ),
            InvalidCase::ts(
                r"
            import { test } from 'vitest';
            let cases = [];
            test.each(cases)('case %i', () => {});
            cases = [[1]];
          ",
                vec![ExpectedError::id("emptyDataset")],
            ),
            InvalidCase::ts(
                r"
            import { test } from 'vitest';
            {
              const cases = [];
              {
                const marker = 1;
                test.each(cases)('case %i', () => marker);
              }
            }
          ",
                vec![ExpectedError::id("emptyDataset")],
            ),
            InvalidCase::ts(
                r"
            import { test } from 'vitest';
            test.only.each([])('case %i', () => {});
            test.concurrent.each([])('case %i', () => {});
            test.fails.each([])('case %i', () => {});
            test.sequential.each([])('case %i', () => {});
          ",
                vec![
                    ExpectedError::id("emptyDataset"),
                    ExpectedError::id("emptyDataset"),
                    ExpectedError::id("emptyDataset"),
                    ExpectedError::id("emptyDataset"),
                ],
            ),
        ],
    );
}
