//! Port of `J-Floor/tsgolint`'s `unicorn_no_unreadable_for_of_expression` tests.

use std::path::Path;

use crate::helpers::{ExpectedError, InvalidCase, ValidCase, run_rule_tester};

struct ValidSpec {
    code: &'static str,
    file_name: &'static str,
    options: Option<&'static str>,
    preserve_filename: bool,
}

struct InvalidSpec {
    code: &'static str,
    file_name: &'static str,
    options: Option<&'static str>,
    preserve_filename: bool,
    errors: &'static [(&'static str, usize, usize)],
}

const VALID_CASES: &[ValidSpec] = &[
    ValidSpec {
        code: "for (const character of `unicorn`) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "for await (const character of ``) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "for (const character of `uni\\u0063orn`) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "for (const [name, score] of Iterator.zip([names, scores])) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "for (const item of combine([first, object.second, getThird(), \"fourth\"])) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "for (const item of combine([])) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "for (const item of items) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "for await (const item of items) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "for (const item of object.items) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "for (const item of this.items) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "class Foo extends Bar { method() { for (const item of super.items) {} } }",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "for (const item of [first, second]) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "for (const [index, item] of [first, second].entries()) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "for (const item of getItems()) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "for (const item of getItems(argument)) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "for (const item of getItems(first, object.second, \"third\")) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "for (const item of getItems(`argument`)) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "for (const item of getItems(createArgument())) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "for (const character of \"abc\") {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "for (const part of \"a,b\".split(\",\")) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "for (const item of getItems(`prefix-${argument}`)) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "for (const element of root.querySelectorAll(`[data-x=${value}]`)) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "for (const item of object.getItems(argument)) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "for (const item of object.getItems()) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "for (const item of Object.keys(object)) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "for (const item of Object.values(object.items)) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "for (const [key, value] of Object.entries(getObject())) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "const Object = {keys: value => value}; for (const item of Object.keys(object)) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: true,
    },
    ValidSpec {
        code: "for (const item of (items)) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "for (const item of ((object.items))) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "for (const item of items.map(item => item.value)) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "for (const item of items.map(callback)) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "for (const item of (items.map(callback))) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "for (const item of items.filter(item => item.isEnabled)) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "for await (const item of items.map(callback)) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "for await (const item of items.filter(callback)) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "const Iterator = {from: value => value}; for (const item of Iterator.from(items).map(callback)) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: true,
    },
    ValidSpec {
        code: "const Iterator = {concat: value => value}; for (const item of Iterator.concat(items).map(callback)) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: true,
    },
    ValidSpec {
        code: "const Iterator = {zip: value => value}; for (const item of Iterator.zip(items).filter(callback)) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: true,
    },
    ValidSpec {
        code: "const Iterator = {zipKeyed: value => value}; for (const item of Iterator.zipKeyed(items).take(1)) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: true,
    },
    ValidSpec {
        code: "for (const item of items as string[]) {}",
        file_name: "file.ts",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "for (const item of (items satisfies Iterable<string>)) {}",
        file_name: "file.ts",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "for (const item of items!) {}",
        file_name: "file.ts",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "for (const item of getItems() as string[]) {}",
        file_name: "file.ts",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "for (const item of items.map(callback) as string[]) {}",
        file_name: "file.ts",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "for (const item of items.filter(callback) as string[]) {}",
        file_name: "file.ts",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "for (const pair of Iterator.zip([names, scores] as const)) {}",
        file_name: "file.ts",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "for (const pair of Iterator.zip([names, scores] satisfies Iterable<unknown>[])) {}",
        file_name: "file.ts",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "for (const pair of Iterator.zip(([names, scores])!)) {}",
        file_name: "file.ts",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "for (const pair of Iterator.zip([names as string[], scores!])) {}",
        file_name: "file.ts",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "class Foo { #items; method() { for (const item of this.#items) {} } }",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "type Iterator = number[]; declare const it: Iterator; for (const x of it.map(f)) {}",
        file_name: "file.ts",
        options: None,
        preserve_filename: true,
    },
];

const INVALID_CASES: &[InvalidSpec] = &[
    InvalidSpec {
        code: "const globalThis = {Iterator}; for (const item of globalThis.Iterator.from(items).map(callback)) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: true,
        errors: &[("no-unreadable-for-of-expression", 1, 51)],
    },
    InvalidSpec {
        code: "for (const pair of Iterator.zip([names, getScores(seed)])) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for (const pair of Iterator.zip([...inputs])) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for (const pair of Iterator.zip([[first], [second]])) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for (const pair of Iterator.zip([first, , second])) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for (const item of getItems(createArgument(seed))) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for (const item of getItems(argument || fallback)) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for (const item of Object.keys({a: 1})) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for (const item of (header || \"\").split(\",\")) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for (const item of (condition ? first : second).values()) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for (const item of items[method]()) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for (const item of items[index]) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for (const item of items?.values()) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for (const item of condition ? first : second) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for (const item of first || second) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for (const item of new Set(items)) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for (const item of tag`items`) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for (const item of Object.keys(Object.fromEntries(entries))) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for (const item of Object.values(items.filter(item => item.isEnabled))) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for (const item of items?.map(item => item.value)) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for (const item of items?.map(callback)) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for (const item of items.filter?.(item => item.isEnabled)) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for (const item of items.filter?.(callback)) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for (const item of globalThis.Iterator.from(items).map(callback)) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for (const item of (globalThis).Iterator.from(items).map(callback)) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for (const item of (Iterator).from(items).map(callback)) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for (const item of Iterator.from(items).map(item => item.value)) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for (const item of Iterator.from(items).map(callback)) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for (const item of Iterator.from(items).filter(item => item.isEnabled)) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for (const item of Iterator.from(items).filter(callback)) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for (const item of Iterator.from(items).take(1)) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for (const item of Iterator.from(items).drop(1)) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for (const item of Iterator.from(items).flatMap(callback)) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for (const item of Iterator.concat(first, second).map(callback)) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for (const item of Iterator.zip(iterables).filter(callback)) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for (const item of Iterator.zipKeyed(iterables).take(1)) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for (const item of Iterator.from(items).take(1).map(callback)) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for (const item of items.values().map(item => item.value)) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for (const item of items.values().map(callback)) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for (const item of items.values().filter(callback)) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for (const item of items.values().take(1)) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for (const item of items.values().take(1).map(callback)) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for (const item of items.keys().map(callback)) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for (const item of items.entries().filter(callback)) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for (const item of items.matchAll(pattern).map(callback)) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for await (const item of getItems(createArgument(seed))) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 26)],
    },
    InvalidSpec {
        code: "for (const item of getItems(createArgument(seed)) as string[]) {}",
        file_name: "file.ts",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for (const item of (Iterator as typeof Iterator).from(items).map(callback)) {}",
        file_name: "file.ts",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for (const item of (Iterator.from(items) as Iterator<string>).map(callback)) {}",
        file_name: "file.ts",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for (const item of Iterator.from(items).take(1) as Iterator<string>) {}",
        file_name: "file.ts",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for (const item of (items[index] satisfies Iterable<string>)) {}",
        file_name: "file.ts",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 21)],
    },
    InvalidSpec {
        code: "for (const pair of Iterator.zip([names, getScores(seed)] as const)) {}",
        file_name: "file.ts",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for (const pair of Iterator.zip([[names], [scores]] as const)) {}",
        file_name: "file.ts",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for (const pair of Iterator.zip([getNames(seed) as string[], scores])) {}",
        file_name: "file.ts",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 1, 20)],
    },
    InvalidSpec {
        code: "for (\n\tconst item of getItems(createArgument(seed))\n) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-unreadable-for-of-expression", 2, 16)],
    },
    InvalidSpec {
        code: "const iterator = items.values(); for (const item of iterator.map(callback)) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: true,
        errors: &[("no-unreadable-for-of-expression", 1, 53)],
    },
    InvalidSpec {
        code: "function * generate() { yield 1; } for (const item of generate().filter(callback)) {}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: true,
        errors: &[("no-unreadable-for-of-expression", 1, 55)],
    },
];

#[test]
fn unicorn_no_unreadable_for_of_expression_matches_go_tests() {
    let fixture_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/minimal");
    let valid: Vec<ValidCase> = VALID_CASES
        .iter()
        .map(|spec| {
            let mut case = ValidCase::new(spec.code, spec.file_name);
            if let Some(options) = spec.options {
                case = case.with_options(options);
            }
            if spec.preserve_filename {
                case = case.preserve_filename();
            }
            case
        })
        .collect();
    let invalid: Vec<InvalidCase> = INVALID_CASES
        .iter()
        .map(|spec| {
            let errors = spec
                .errors
                .iter()
                .map(|&(id, line, col)| ExpectedError::at(id, line, col))
                .collect();
            let mut case = InvalidCase::new(spec.code, spec.file_name, errors);
            if let Some(options) = spec.options {
                case = case.with_options(options);
            }
            if spec.preserve_filename {
                case = case.preserve_filename();
            }
            case
        })
        .collect();
    run_rule_tester(&fixture_dir, "unicorn-no-unreadable-for-of-expression", &valid, &invalid);
}
