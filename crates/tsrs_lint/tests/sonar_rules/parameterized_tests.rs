use std::collections::BTreeMap;

use tsrs_core::collections::OrderedMap;
use tsrs_core::json::Value;
use tsrs_lint::engine::Options;
use tsrs_lint::headless;
use tsrs_lint::payload::{Config, ConfiguredRule, Payload};
use tsrs_lint::protocol::MessageType;

use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

fn pkg(dir: &str, json: &str) -> BTreeMap<String, String> {
    BTreeMap::from([(format!("{dir}/package.json"), json.to_owned())])
}

#[test]
fn test_parameterized_tests() {
    let dir = minimal_fixture_dir();
    let jest_pkg = r#"{"devDependencies":{"jest":"29.0.0"}}"#;
    let vitest_pkg = r#"{"devDependencies":{"vitest":"1.0.0"}}"#;
    let playwright_pkg = r#"{"devDependencies":{"@playwright/test":"1.0.0"}}"#;
    let no_framework_pkg = r"{}";

    let valid_jest = |code: &str| {
        ValidCase::new(code, "pt_jest/test.ts")
            .preserve_filename()
            .with_extra_files(pkg("pt_jest", jest_pkg))
    };
    let valid_vitest = |code: &str| {
        ValidCase::new(code, "pt_vitest/test.ts")
            .preserve_filename()
            .with_extra_files(pkg("pt_vitest", vitest_pkg))
    };
    let valid_playwright = |code: &str| {
        ValidCase::new(code, "pt_playwright/test.ts")
            .preserve_filename()
            .with_extra_files(pkg("pt_playwright", playwright_pkg))
    };
    let valid_no_fw = |code: &str| {
        ValidCase::new(code, "pt_no_framework/test.ts")
            .preserve_filename()
            .with_extra_files(pkg("pt_no_framework", no_framework_pkg))
    };

    let invalid_jest = |code: &str, errors: Vec<ExpectedError>| {
        InvalidCase::new(code, "pt_jest/test.ts", errors)
            .preserve_filename()
            .with_extra_files(pkg("pt_jest", jest_pkg))
    };
    let invalid_vitest = |code: &str, errors: Vec<ExpectedError>| {
        InvalidCase::new(code, "pt_vitest/test.ts", errors)
            .preserve_filename()
            .with_extra_files(pkg("pt_vitest", vitest_pkg))
    };
    let invalid_playwright = |code: &str, errors: Vec<ExpectedError>| {
        InvalidCase::new(code, "pt_playwright/test.ts", errors)
            .preserve_filename()
            .with_extra_files(pkg("pt_playwright", playwright_pkg))
    };
    let invalid_no_fw = |code: &str, errors: Vec<ExpectedError>| {
        InvalidCase::new(code, "pt_no_framework/test.ts", errors)
            .preserve_filename()
            .with_extra_files(pkg("pt_no_framework", no_framework_pkg))
    };

    run_rule_tester(
        &dir,
        "parameterized-tests",
        &[
            valid_jest(
                r"
test('normalizes a 200 status', () => {
  const status = normalize(200);
  expect(status).toBeGreaterThan(199);
  expect(status).toBeLessThan(300);
});

test('normalizes a 201 status', () => {
  const status = normalize(201);
  expect(status).toBeGreaterThan(199);
  expect(status).toBeLessThan(300);
});
          ",
            ),
            valid_jest(
                r"
test('normalizes a 200 status', () => expect(normalize(200)).toBe(200));
test('normalizes a 201 status', () => expect(normalize(201)).toBe(201));
test('normalizes a 202 status', () => expect(normalize(202)).toBe(202));
          ",
            ),
            valid_jest(
                r"
test('normalizes a status', () => {
  const status = normalize(200);
  expect(status).toBeGreaterThan(199);
  expect(status).toBeLessThan(300);
});

test('normalizes a status', () => {
  const status = normalize(200);
  expect(status).toBeGreaterThan(199);
  expect(status).toBeLessThan(300);
});

test('normalizes a status', () => {
  const status = normalize(200);
  expect(status).toBeGreaterThan(199);
  expect(status).toBeLessThan(300);
});
          ",
            ),
            valid_jest(
                r#"
import { test, expect } from '@jest/globals';

test('normalizes x', () => {
  const result = normalize(f('x'));
  expect(result).toBe(1);
  expect(result.ok).toBe(true);
});

test('normalizes x again', () => {
  const result = normalize(f("x"));
  expect(result).toBe(1.0);
  expect(result.ok).toBe(true);
});

test('normalizes x once more', () => {
  const result = normalize(f('x'));
  expect(result).toBe(1);
  expect(result.ok).toBe(true);
});
          "#,
            ),
            valid_jest(
                r"
test('normalizes a 200 status', () => {
  const status = normalize(200);
  expect(status).toBe(200);
});

test('normalizes a 201 status', () => {
  const status = normalize(201);
  expect(status).toBe(201);
});

test('normalizes a 202 status', () => {
  const status = normalize(202);
  expect(status).toBe(202);
});
          ",
            ),
            valid_jest(
                r"
test('builds case 1', () => {
  const value = build(1);
  expect(value.a).toBe('a');
  expect(value.b).toBe('b');
  expect(value.c).toBe('c');
});

test('builds case 2', () => {
  const value = build(2);
  expect(value.a).toBe('aa');
  expect(value.b).toBe('bb');
  expect(value.c).toBe('cc');
});

test('builds case 3', () => {
  const value = build(3);
  expect(value.a).toBe('aaa');
  expect(value.b).toBe('bbb');
  expect(value.c).toBe('ccc');
});

test('builds case 4', () => {
  const value = build(4);
  expect(value.a).toBe('aaaa');
  expect(value.b).toBe('bbbb');
  expect(value.c).toBe('cccc');
});

test('builds case 5', () => {
  const value = build(5);
  expect(value.a).toBe('aaaaa');
  expect(value.b).toBe('bbbbb');
  expect(value.c).toBe('ccccc');
});
          ",
            ),
            valid_jest(
                r"
test(`normalizes ${status}`, () => {
  const value = normalize(200);
  expect(value).toBeGreaterThan(199);
  expect(value).toBeLessThan(300);
});

test(`normalizes ${otherStatus}`, () => {
  const value = normalize(201);
  expect(value).toBeGreaterThan(199);
  expect(value).toBeLessThan(300);
});

test(`normalizes ${nextStatus}`, () => {
  const value = normalize(202);
  expect(value).toBeGreaterThan(199);
  expect(value).toBeLessThan(300);
});
          ",
            ),
            valid_jest(
                r"
test('handles numeric status', () => {
  const value = normalize(200);
  expect(value).toBeGreaterThan(199);
  expect(value).toBeLessThan(300);
});

test('handles string status', () => {
  const value = normalize('201');
  expect(value).toBeGreaterThan(199);
  expect(value).toBeLessThan(300);
});

test('handles boolean status', () => {
  const value = normalize(true);
  expect(value).toBeGreaterThan(199);
  expect(value).toBeLessThan(300);
});
          ",
            ),
            valid_vitest(
                r"
import { test, expect } from 'vitest';

test('labels 0 degrees as north', () => {
  const heading = formatHeading(0);
  expect(heading).toBe('north');
});

test('labels 90 degrees as east', () => {
  const heading = formatHeading(90);
  expect(heading).toBe('east');
});

test('labels 180 degrees as south', () => {
  const heading = formatHeading(180);
  expect(heading).toBe('south');
});
          ",
            ),
            valid_jest(
                r"
test.each([200, 201, 202])('normalizes %i', status => {
  const value = normalize(status);
  expect(value).toBeGreaterThan(199);
  expect(value).toBeLessThan(300);
});

test.skip('normalizes a 200 status', () => {
  const value = normalize(200);
  expect(value).toBeGreaterThan(199);
  expect(value).toBeLessThan(300);
});

test.skip('normalizes a 201 status', () => {
  const value = normalize(201);
  expect(value).toBeGreaterThan(199);
  expect(value).toBeLessThan(300);
});

test.skip('normalizes a 202 status', () => {
  const value = normalize(202);
  expect(value).toBeGreaterThan(199);
  expect(value).toBeLessThan(300);
});

test.todo('normalizes the next status');
          ",
            ),
            valid_no_fw(
                r"
test('normalizes a 200 status', () => {
  const value = normalize(200);
  expect(value).toBeGreaterThan(199);
  expect(value).toBeLessThan(300);
});

test('normalizes a 201 status', () => {
  const value = normalize(201);
  expect(value).toBeGreaterThan(199);
  expect(value).toBeLessThan(300);
});

test('normalizes a 202 status', () => {
  const value = normalize(202);
  expect(value).toBeGreaterThan(199);
  expect(value).toBeLessThan(300);
});
          ",
            ),
            valid_no_fw(
                r"
import { it } from 'mocha';
it('normalizes a 200 status', () => {
  const value = normalize(200);
  expect(value).toBeGreaterThan(199);
  expect(value).toBeLessThan(300);
});

it('normalizes a 201 status', () => {
  const value = normalize(201);
  expect(value).toBeGreaterThan(199);
  expect(value).toBeLessThan(300);
});

it('normalizes a 202 status', () => {
  const value = normalize(202);
  expect(value).toBeGreaterThan(199);
  expect(value).toBeLessThan(300);
});
          ",
            ),
            valid_playwright(
                r"
import { test } from '@playwright/test';
test.skip('normalizes a 200 status', async () => {
  const value = normalize(200);
  expect(value).toBeGreaterThan(199);
  expect(value).toBeLessThan(300);
});

test.skip('normalizes a 201 status', async () => {
  const value = normalize(201);
  expect(value).toBeGreaterThan(199);
  expect(value).toBeLessThan(300);
});

test.skip('normalizes a 202 status', async () => {
  const value = normalize(202);
  expect(value).toBeGreaterThan(199);
  expect(value).toBeLessThan(300);
});

test.fixme('normalizes the next status');
          ",
            ),
            valid_playwright(
                r"
test('normalizes a 200 status', async () => {
  const value = normalize(200);
  expect(value).toBeGreaterThan(199);
  expect(value).toBeLessThan(300);
});

test('normalizes a 201 status', async () => {
  const value = normalize(201);
  expect(value).toBeGreaterThan(199);
  expect(value).toBeLessThan(300);
});

test('normalizes a 202 status', async () => {
  const value = normalize(202);
  expect(value).toBeGreaterThan(199);
  expect(value).toBeLessThan(300);
});
          ",
            ),
            valid_jest(
                r"
import 'cypress';
test('normalizes a 200 status', () => {
  const value = normalize(200);
  expect(value).toBeGreaterThan(199);
  expect(value).toBeLessThan(300);
});

test('normalizes a 201 status', () => {
  const value = normalize(201);
  expect(value).toBeGreaterThan(199);
  expect(value).toBeLessThan(300);
});

test('normalizes a 202 status', () => {
  const value = normalize(202);
  expect(value).toBeGreaterThan(199);
  expect(value).toBeLessThan(300);
});
          ",
            ),
            valid_jest(
                r"
const cypress = require('cypress');
test('normalizes a 200 status', () => {
  const value = normalize(200);
  expect(value).toBeGreaterThan(199);
  expect(value).toBeLessThan(300);
});

test('normalizes a 201 status', () => {
  const value = normalize(201);
  expect(value).toBeGreaterThan(199);
  expect(value).toBeLessThan(300);
});

test('normalizes a 202 status', () => {
  const value = normalize(202);
  expect(value).toBeGreaterThan(199);
  expect(value).toBeLessThan(300);
});
cypress.run();
          ",
            ),
            valid_vitest(
                r"
import { describe, test } from 'vitest';
describe('outer', () => {
  test('normalizes a 200 status', () => {
    const value = normalize(200);
    expect(value).toBeGreaterThan(199);
    expect(value).toBeLessThan(300);
  });

  describe('inner', () => {
    test('normalizes a 201 status', () => {
      const value = normalize(201);
      expect(value).toBeGreaterThan(199);
      expect(value).toBeLessThan(300);
    });

    test('normalizes a 202 status', () => {
      const value = normalize(202);
      expect(value).toBeGreaterThan(199);
      expect(value).toBeLessThan(300);
    });
  });
});
          ",
            ),
        ],
        &[
            InvalidCase::new(
                r"test('normalizes 200', () => {
  const status = normalize(200);
  expect(status).toBeGreaterThan(199);
  expect(status).toBeLessThan(300);
});

test('normalizes 201', () => {
  const status = normalize(201);
  expect(status).toBeGreaterThan(199);
  expect(status).toBeLessThan(300);
});

test('normalizes 202', () => {
  const status = normalize(202);
  expect(status).toBeGreaterThan(199);
  expect(status).toBeLessThan(300);
});
",
                "pt_jest/app/test.ts",
                vec![
                    ExpectedError::id("replaceWithParameterizedTest")
                        .with_description("Replace these 3 tests with a single Parameterized one."),
                ],
            )
            .preserve_filename()
            .with_extra_files(pkg("pt_jest", jest_pkg)),
            invalid_no_fw(
                r"
import { test, expect } from 'bun:test';

test('normalizes 200', () => {
  const status = normalize(200);
  expect(status).toBe(200);
  expect(status).toBeGreaterThan(199);
});

test('normalizes 201', () => {
  const status = normalize(201);
  expect(status).toBe(201);
  expect(status).toBeGreaterThan(199);
});

test('normalizes 202', () => {
  const status = normalize(202);
  expect(status).toBe(202);
  expect(status).toBeGreaterThan(199);
});
          ",
                vec![ExpectedError::id("replaceWithParameterizedTest")],
            ),
            invalid_jest(
                r"
test('normalizes a 200 status', () => {
  const status = normalize(200);
  expect(status).toBeGreaterThan(199);
  expect(status).toBeLessThan(300);
});

test('normalizes a 201 status', () => {
  const status = normalize(201);
  expect(status).toBeGreaterThan(199);
  expect(status).toBeLessThan(300);
});

test('normalizes a 202 status', () => {
  const status = normalize(202);
  expect(status).toBeGreaterThan(199);
  expect(status).toBeLessThan(300);
});
          ",
                vec![ExpectedError::id("replaceWithParameterizedTest")],
            ),
            invalid_vitest(
                r"
import { it as check } from 'vitest';
check('renders /users', () => {
  const route = buildRoute('/users');
  render(route);
  expect(screen.url()).toContain('/users');
});

check('renders /teams', () => {
  const route = buildRoute('/teams');
  render(route);
  expect(screen.url()).toContain('/teams');
});

check('renders /projects', () => {
  const route = buildRoute('/projects');
  render(route);
  expect(screen.url()).toContain('/projects');
});
          ",
                vec![ExpectedError::id("replaceWithParameterizedTest")],
            ),
            invalid_vitest(
                r"
import 'cypress';
import { test } from 'vitest';
test('renders /users', () => {
  const route = buildRoute('/users');
  render(route);
  expect(screen.url()).toContain('/users');
});

test('renders /teams', () => {
  const route = buildRoute('/teams');
  render(route);
  expect(screen.url()).toContain('/teams');
});

test('renders /projects', () => {
  const route = buildRoute('/projects');
  render(route);
  expect(screen.url()).toContain('/projects');
});
          ",
                vec![ExpectedError::id("replaceWithParameterizedTest")],
            ),
            invalid_jest(
                r"
test('loads /users with admin role', () => {
  const response = request('/users');
  expect(response.status).toBe(200);
  expect(response.role).toBe('admin');
  expect(response.cached).toBe(false);
});

test('loads /teams with member role', () => {
  const response = request('/teams');
  expect(response.status).toBe(201);
  expect(response.role).toBe('member');
  expect(response.cached).toBe(false);
});

test('loads /projects with owner role', () => {
  const response = request('/projects');
  expect(response.status).toBe(202);
  expect(response.role).toBe('owner');
  expect(response.cached).toBe(false);
});

test('loads /tasks with viewer role', () => {
  const response = request('/tasks');
  expect(response.status).toBe(203);
  expect(response.role).toBe('viewer');
  expect(response.cached).toBe(false);
});

test('loads /reports with guest role from cache', () => {
  const response = request('/reports');
  expect(response.status).toBe(204);
  expect(response.role).toBe('guest');
  expect(response.cached).toBe(true);
});
          ",
                vec![
                    ExpectedError::id("replaceWithParameterizedTest")
                        .with_description("Replace these 4 tests with a single Parameterized one."),
                ],
            ),
            invalid_jest(
                r"
import { test, expect } from '@jest/globals';
test('loads the users endpoint', () => {
  const response = request('/users');
  expect(response.status).toBe(200);
  expect(response.path).toBe('/users');
});

test('loads the teams endpoint', () => {
  const response = request('/teams');
  expect(response.status).toBe(200);
  expect(response.path).toBe('/teams');
});

test('loads the projects endpoint', () => {
  const response = request('/projects');
  expect(response.status).toBe(200);
  expect(response.path).toBe('/projects');
});
          ",
                vec![ExpectedError::id("replaceWithParameterizedTest")],
            ),
            invalid_vitest(
                r"
const { test: check } = require('vitest');
check('loads the users endpoint', () => {
  const response = request('/users');
  expect(response.status).toBe(200);
  expect(response.path).toBe('/users');
});

check('loads the teams endpoint', () => {
  const response = request('/teams');
  expect(response.status).toBe(200);
  expect(response.path).toBe('/teams');
});

check('loads the projects endpoint', () => {
  const response = request('/projects');
  expect(response.status).toBe(200);
  expect(response.path).toBe('/projects');
});
          ",
                vec![ExpectedError::id("replaceWithParameterizedTest")],
            ),
            invalid_vitest(
                r"
import { test, expect } from 'vitest';

test('describes Europa', () => {
  const moon = describeMoon('europa');
  expect(moon.kind).toBe('moon');
  expect(moon.planet).toBe('Jupiter');
  expect(moon.label).toBe('Europa');
});

test('describes Io', () => {
  const moon = describeMoon('io');
  expect(moon.kind).toBe('moon');
  expect(moon.planet).toBe('Jupiter');
  expect(moon.label).toBe('Io');
});

test('describes Ganymede', () => {
  const moon = describeMoon('ganymede');
  expect(moon.kind).toBe('moon');
  expect(moon.planet).toBe('Jupiter');
  expect(moon.label).toBe('Ganymede');
});
          ",
                vec![ExpectedError::id("replaceWithParameterizedTest")],
            ),
            invalid_playwright(
                r"
import { test } from '@playwright/test';
test('opens /users', async ({ page }) => {
  await page.goto('/users');
  await page.waitForLoadState('networkidle');
  await expect(page.getByRole('heading', { name: 'Users' })).toBeVisible();
});

test('opens /teams', async ({ page }) => {
  await page.goto('/teams');
  await page.waitForLoadState('networkidle');
  await expect(page.getByRole('heading', { name: 'Teams' })).toBeVisible();
});

test('opens /projects', async ({ page }) => {
  await page.goto('/projects');
  await page.waitForLoadState('networkidle');
  await expect(page.getByRole('heading', { name: 'Projects' })).toBeVisible();
});
          ",
                vec![ExpectedError::id("replaceWithParameterizedTest")],
            ),
            invalid_playwright(
                r"
import { test, expect } from '@playwright/test';

test('opens the planets page', async ({ page }) => {
  await page.goto('/planets');
  await page.waitForLoadState('networkidle');
  await expect(page.getByRole('heading', { name: 'Planets' })).toBeVisible();
});

test('opens the moons page', async ({ page }) => {
  await page.goto('/moons');
  await page.waitForLoadState('networkidle');
  await expect(page.getByRole('heading', { name: 'Moons' })).toBeVisible();
});

test('opens the comets page', async ({ page }) => {
  await page.goto('/comets');
  await page.waitForLoadState('networkidle');
  await expect(page.getByRole('heading', { name: 'Comets' })).toBeVisible();
});
          ",
                vec![ExpectedError::id("replaceWithParameterizedTest")],
            ),
            invalid_playwright(
                r"
import { test as pwTest } from '@playwright/test';
pwTest.only('opens /users', async ({ page }) => {
  await page.goto('/users');
  await page.waitForLoadState('networkidle');
  await expect(page.locator('h1')).toHaveText('Users');
});

pwTest.only('opens /teams', async ({ page }) => {
  await page.goto('/teams');
  await page.waitForLoadState('networkidle');
  await expect(page.locator('h1')).toHaveText('Teams');
});

pwTest.only('opens /projects', async ({ page }) => {
  await page.goto('/projects');
  await page.waitForLoadState('networkidle');
  await expect(page.locator('h1')).toHaveText('Projects');
});
          ",
                vec![ExpectedError::id("replaceWithParameterizedTest")],
            ),
            invalid_playwright(
                r"
const { test: check } = require('@playwright/test');
check.fail('loads /users', async ({ page }) => {
  await page.goto('/users');
  await page.waitForLoadState('networkidle');
  await expect(page.locator('main')).toContainText('Users');
});

check.fail('loads /teams', async ({ page }) => {
  await page.goto('/teams');
  await page.waitForLoadState('networkidle');
  await expect(page.locator('main')).toContainText('Teams');
});

check.fail('loads /projects', async ({ page }) => {
  await page.goto('/projects');
  await page.waitForLoadState('networkidle');
  await expect(page.locator('main')).toContainText('Projects');
});
          ",
                vec![ExpectedError::id("replaceWithParameterizedTest")],
            ),
            invalid_playwright(
                r"
import * as playwright from '@playwright/test';
playwright.test.slow('shows /users', async ({ page }) => {
  await page.goto('/users');
  await page.waitForLoadState('networkidle');
  await playwright.expect(page.locator('main')).toContainText('Users');
});

playwright.test.slow('shows /teams', async ({ page }) => {
  await page.goto('/teams');
  await page.waitForLoadState('networkidle');
  await playwright.expect(page.locator('main')).toContainText('Teams');
});

playwright.test.slow('shows /projects', async ({ page }) => {
  await page.goto('/projects');
  await page.waitForLoadState('networkidle');
  await playwright.expect(page.locator('main')).toContainText('Projects');
});
          ",
                vec![ExpectedError::id("replaceWithParameterizedTest")],
            ),
        ],
    );
}

#[test]
fn test_parameterized_tests_secondary_locations() {
    let dir = minimal_fixture_dir();
    let cwd = dir.to_string_lossy().replace('\\', "/");
    let base = cwd.trim_end_matches('/');
    let code = r"
import { test } from 'vitest';
test('normalizes a 200 status', () => {
  const status = normalize(200);
  expect(status).toBeGreaterThan(199);
  expect(status).toBeLessThan(300);
});

test('normalizes a 201 status', () => {
  const status = normalize(201);
  expect(status).toBeGreaterThan(199);
  expect(status).toBeLessThan(300);
});

test('normalizes a 202 status', () => {
  const status = normalize(202);
  expect(status).toBeGreaterThan(199);
  expect(status).toBeLessThan(300);
});
";
    let path = format!("{base}/pt_sec_check.ts");
    let mut overrides = OrderedMap::default();
    overrides.insert(path.clone(), code.to_owned());
    let payload = Payload {
        configs: vec![Config {
            file_paths: vec![path],
            rules: vec![ConfiguredRule {
                name: "parameterized-tests".into(),
                options: Value::Null,
            }],
        }],
        source_overrides: overrides,
        report_syntactic: false,
        report_semantic: false,
    };
    let frames = headless::run_payload(payload, Options::default(), cwd).expect("engine failed");
    let diags: Vec<Value> = frames
        .into_iter()
        .filter_map(|(mt, v)| (mt == MessageType::Diagnostic).then_some(v))
        .collect();
    assert_eq!(diags.len(), 1);
    let Value::Object(obj) = &diags[0] else {
        panic!("expected diagnostic object");
    };
    let Some(Value::Array(labeled)) = obj.get("labeled_ranges") else {
        panic!("expected labeled_ranges");
    };
    let labels: Vec<&str> = labeled
        .iter()
        .filter_map(|v| match v {
            Value::Object(lo) => match lo.get("label") {
                Some(Value::String(s)) => Some(s.as_str()),
                _ => None,
            },
            _ => None,
        })
        .collect();
    assert_eq!(labels, vec!["Value to parameterize", "Related test", "Related test"]);
}
