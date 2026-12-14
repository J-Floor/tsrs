use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

#[test]
fn test_no_floating_point_equality() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "no-floating-point-equality",
        &[
            ValidCase::ts("count === 3;"),
            ValidCase::ts("count !== 10 / 2;"),
            ValidCase::ts("x === 3 / 2;"),
            ValidCase::ts("x === 5 / 4;"),
            ValidCase::ts("x === 7 / 8;"),
            ValidCase::ts("codePoint === 0xFEFF;"),
            ValidCase::ts("timestamp === 1e15;"),
            ValidCase::ts("anchor === 0.5;"),
            ValidCase::ts("total === 1000 * 1.2;"),
            ValidCase::ts("total === (3 / 2) * 2;"),
            ValidCase::ts("imageWidth === CONTAINER_HEIGHT * 0.75;"),
            ValidCase::ts("expectedRemainder === total % 0.5;"),
            ValidCase::ts("result === expected;"),
            ValidCase::ts("value < 4 || value > 5;"),
            ValidCase::ts("value <= 4 && value >= 5;"),
            ValidCase::ts("Math.abs(total - 0.3) < Number.EPSILON;"),
            ValidCase::ts("almostEqual(total, 0.3);"),
            ValidCase::ts(
                r"
            import { expect } from 'vitest';
            expect(serviceFee(2)).toBeCloseTo(0.3);
          ",
            ),
            ValidCase::ts(
                r"
            import assert from 'node:assert/strict';
            assert.ok(almostEqual(taxAmount(1), 1 / 12));
          ",
            ),
            ValidCase::ts(
                r"
            import { expect } from 'chai';
            expect(0.1 + 0.2).to.be.closeTo(0.3, Number.EPSILON);
          ",
            ),
            ValidCase::ts(
                r"
            function expect(value) {
              return { toBe(expected) {} };
            }
            expect(0.1 + 0.2).toBe(0.3);
          ",
            ),
            ValidCase::ts(
                r"
            const exact = 4 / 2;
            exact === 2;
          ",
            ),
            ValidCase::ts(
                r"
            let mutable = 0.1 + 0.2;
            mutable === expected;
          ",
            ),
            ValidCase::ts(
                r"
            const precision = 10 / 2;
            total === precision;
          ",
            ),
            ValidCase::ts(
                r"
            const safeTotal = 1000 * 1.2;
            total === safeTotal;
          ",
            ),
            ValidCase::ts(
                r"
            switch (count) {
              case 3:
              case 10 / 2:
                publish(count);
            }
          ",
            ),
            ValidCase::ts(
                r"
            import { expect, test } from 'vitest';
            test('computes a total', () => {
              expect(0.1 + 0.2).not.toBeCloseTo(0.4);
            });
          ",
            ),
        ],
        &[
            InvalidCase::ts(
                "if (total === 0.3) { publish(total); }",
                vec![ExpectedError::id("noExactFloatEquality")],
            ),
            InvalidCase::ts(
                "if (total === +0.3) { publish(total); }",
                vec![ExpectedError::id("noExactFloatEquality")],
            ),
            InvalidCase::ts(
                "if (delta !== -1e-12) { publish(delta); }",
                vec![ExpectedError::id("noExactFloatEquality")],
            ),
            InvalidCase::ts(
                "const retryStatus = total !== 0.3 ? 'retry' : 'settled';",
                vec![ExpectedError::id("noExactFloatEquality")],
            ),
            InvalidCase::ts(
                "function isUnexpected() { return getRatio() != 10 / 3; }",
                vec![ExpectedError::id("noExactFloatEquality")],
            ),
            InvalidCase::ts(
                "const same = 0.1 + 0.2 == expected;",
                vec![ExpectedError::id("noExactFloatEquality")],
            ),
            InvalidCase::ts(
                "const same = amount * 0.0825 === expectedTax;",
                vec![ExpectedError::id("noExactFloatEquality")],
            ),
            InvalidCase::ts(
                "function isUnexpected() { return getRatio() != -10 / 3; }",
                vec![ExpectedError::id("noExactFloatEquality")],
            ),
            InvalidCase::ts(
                "if (average <= 1.1 && average >= 1.1) { publish(average); }",
                vec![ExpectedError::id("noExactFloatEquality")],
            ),
            InvalidCase::ts(
                "if (average >= 1.1 && average <= 1.1) { publish(average); }",
                vec![ExpectedError::id("noExactFloatEquality")],
            ),
            InvalidCase::ts(
                "if (1.1 >= average && 1.1 <= average) { publish(average); }",
                vec![ExpectedError::id("noExactFloatEquality")],
            ),
            InvalidCase::ts(
                "if (1.1 <= average && average <= 1.1) { publish(average); }",
                vec![ExpectedError::id("noExactFloatEquality")],
            ),
            InvalidCase::ts(
                "if (conversionRate < 10 / 3 || conversionRate > 10 / 3) { retry(); }",
                vec![ExpectedError::id("noExactFloatEquality")],
            ),
            InvalidCase::ts(
                "if (conversionRate > 10 / 3 || conversionRate < 10 / 3) { retry(); }",
                vec![ExpectedError::id("noExactFloatEquality")],
            ),
            InvalidCase::ts(
                "if (10 / 3 < conversionRate || conversionRate < 10 / 3) { retry(); }",
                vec![ExpectedError::id("noExactFloatEquality")],
            ),
            InvalidCase::ts(
                r"
            const averageScore = (0.8 + 0.3) / 2;
            if (averageScore <= 0.55 && averageScore >= 0.55) {
              publish(averageScore);
            }
          ",
                vec![ExpectedError::id("noExactFloatEquality")],
            ),
            InvalidCase::ts(
                r"
            const expectedTotal = 0.1 + 0.2;
            if (actualTotal === expectedTotal) {
              publish(actualTotal);
            }
          ",
                vec![ExpectedError::id("noExactFloatEquality")],
            ),
            InvalidCase::ts(
                r"
            const rawTotal = 0.1 + 0.2;
            const expectedTotal = rawTotal;
            if (actualTotal === expectedTotal) {
              publish(actualTotal);
            }
          ",
                vec![ExpectedError::id("noExactFloatEquality")],
            ),
            InvalidCase::ts(
                r"
            import { expect, test } from 'vitest';
            test('computes a total', () => {
              expect(0.1 + 0.2).toBe(0.3);
            });
          ",
                vec![ExpectedError::id("noExactFloatEquality")],
            ),
            InvalidCase::ts(
                r"
            import { expect, test } from 'vitest';
            test('computes a total', () => {
              expect(0.1 + 0.2).not.toBe(0.4);
            });
          ",
                vec![ExpectedError::id("noExactFloatEquality")],
            ),
            InvalidCase::ts(
                r"
            import assert from 'node:assert/strict';
            assert.strictEqual(taxAmount(1), 1 / 12);
          ",
                vec![ExpectedError::id("noExactFloatEquality")],
            ),
            InvalidCase::ts(
                r"
            import assert from 'node:assert/strict';
            assert.notStrictEqual(taxAmount(1), 1 / 12);
          ",
                vec![ExpectedError::id("noExactFloatEquality")],
            ),
            InvalidCase::ts(
                r"
            import { expect as chaiExpect } from 'chai';
            chaiExpect(0.1 + 0.2).to.equal(0.3);
          ",
                vec![ExpectedError::id("noExactFloatEquality")],
            ),
            InvalidCase::ts(
                r"
            import { assert } from 'chai';
            assert.strictEqual(total, 0.3);
          ",
                vec![ExpectedError::id("noExactFloatEquality")],
            ),
            InvalidCase::ts(
                r"
            import 'cypress';
            cy.wrap(price()).should('equal', 0.3);
          ",
                vec![ExpectedError::id("noExactFloatEquality")],
            ),
            InvalidCase::ts(
                r"
            switch (total) {
              case 0.3:
                publish(total);
                break;
              case 1 / 3:
                retry();
                break;
            }
          ",
                vec![
                    ExpectedError::id("noExactFloatEquality"),
                    ExpectedError::id("noExactFloatEquality"),
                ],
            ),
        ],
    );
}
