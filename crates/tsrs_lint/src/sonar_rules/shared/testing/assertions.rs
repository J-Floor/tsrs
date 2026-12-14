//! Port of `internal/sonar/testing/assertions.go`.

use tsrs_ast::Node;
use tsrs_core::P;

use crate::rule::RuleContext;
use crate::sonar_rules::shared as sonar;

use super::assertions_chai::extract_chai_assertion;
use super::assertions_cypress::extract_cypress_chain_assertion;
use super::expect_call_chain::{
    get_argument_at_index, is_call_expression, is_call_node, is_member_expression,
};

const JEST_LIKE_MODULES: &[&str] = &["vitest", "bun:test", "@jest/globals"];
const JEST_LIKE_GLOBAL_MODULES: &[&str] = &["jest"];
const JASMINE_MODULES: &[&str] = &["jasmine"];
const JASMINE_GLOBAL_MODULES: &[&str] = &["jasmine", "jasmine-core", "jasmine-node", "karma-jasmine"];
const PLAYWRIGHT_MODULES: &[&str] = &["@playwright/test"];
const CHAI_LIKE_GLOBAL_MODULES: &[&str] = &[
    "chai",
    "chai/register-assert",
    "chai/register-expect",
    "chai/register-should",
    "cypress",
];
const NODE_ASSERT_MODULES: &[&str] = &["assert", "node:assert", "assert/strict", "node:assert/strict"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssertionPredicate {
    Truthy,
    Falsy,
    True,
    False,
    Defined,
    Undefined,
    Null,
    Exists,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssertionStyle {
    JestLike,
    Jasmine,
    ChaiBDD,
    ChaiAssert,
    Cypress,
    Playwright,
    NodeAssert,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssertionKind {
    Predicate,
    Comparison,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssertionComparison {
    Strict,
    Deep,
    Loose,
}

#[derive(Clone, Copy, Debug)]
pub struct Assertion {
    pub style: AssertionStyle,
    pub node: P<Node>,
    pub report_node: P<Node>,
    pub negated: bool,
    pub kind: AssertionKind,
    pub predicate: Option<AssertionPredicate>,
    pub comparison: Option<AssertionComparison>,
    pub actual: P<Node>,
    pub expected: Option<P<Node>>,
}

fn jest_predicate(matcher: &str) -> Option<AssertionPredicate> {
    match matcher {
        "toBeTruthy" => Some(AssertionPredicate::Truthy),
        "toBeFalsy" => Some(AssertionPredicate::Falsy),
        "toBeDefined" => Some(AssertionPredicate::Defined),
        "toBeUndefined" => Some(AssertionPredicate::Undefined),
        "toBeNull" => Some(AssertionPredicate::Null),
        _ => None,
    }
}

struct AssertionLibrary {
    imports: &'static [&'static str],
    dependencies: &'static [&'static str],
    extract: fn(&mut RuleContext<'_>, P<Node>) -> Option<Assertion>,
}

fn extract_jest_like(_ctx: &mut RuleContext<'_>, node: P<Node>) -> Option<Assertion> {
    extract_expect_assertion(node, AssertionStyle::JestLike)
}

fn extract_jasmine(_ctx: &mut RuleContext<'_>, node: P<Node>) -> Option<Assertion> {
    extract_expect_assertion(node, AssertionStyle::Jasmine)
}

fn extract_playwright(_ctx: &mut RuleContext<'_>, node: P<Node>) -> Option<Assertion> {
    extract_expect_assertion(node, AssertionStyle::Playwright)
}

fn extract_chai_or_cypress(ctx: &mut RuleContext<'_>, node: P<Node>) -> Option<Assertion> {
    extract_chai_assertion(ctx, node, true).or_else(|| extract_cypress_chain_assertion(node))
}

const ASSERTION_LIBRARIES: &[AssertionLibrary] = &[
    AssertionLibrary {
        imports: JEST_LIKE_MODULES,
        dependencies: JEST_LIKE_GLOBAL_MODULES,
        extract: extract_jest_like,
    },
    AssertionLibrary {
        imports: JASMINE_MODULES,
        dependencies: JASMINE_GLOBAL_MODULES,
        extract: extract_jasmine,
    },
    AssertionLibrary {
        imports: PLAYWRIGHT_MODULES,
        dependencies: PLAYWRIGHT_MODULES,
        extract: extract_playwright,
    },
    AssertionLibrary {
        imports: CHAI_LIKE_GLOBAL_MODULES,
        dependencies: CHAI_LIKE_GLOBAL_MODULES,
        extract: extract_chai_or_cypress,
    },
];

pub fn extract_test_assertion(ctx: &mut RuleContext<'_>, node: P<Node>) -> Option<Assertion> {
    for library in ASSERTION_LIBRARIES {
        if sonar::imports_module(ctx, library.imports)
            && let Some(assertion) = (library.extract)(ctx, node)
        {
            return Some(assertion);
        }
    }

    for library in ASSERTION_LIBRARIES {
        if sonar::imports_or_depends_on_module(ctx, library.imports, library.dependencies)
            && let Some(assertion) = (library.extract)(ctx, node)
        {
            return Some(assertion);
        }
    }

    if is_call_node(Some(node)) && sonar::imports_module(ctx, NODE_ASSERT_MODULES) {
        return extract_node_js_assertion(ctx, node);
    }

    None
}

fn extract_expect_assertion(expect_call: P<Node>, style: AssertionStyle) -> Option<Assertion> {
    if !is_call_node(Some(expect_call)) || !sonar::is_method_call(expect_call) {
        return None;
    }

    let callee = sonar::callee(expect_call)?;
    let matcher = sonar::member_property(callee)?;
    let chain = extract_expect_chain(sonar::member_object(callee)?)?;
    let actual = get_argument_at_index(chain.expect_call, 0)?;

    if let Some(predicate) = jest_predicate(matcher.text())
        && expect_call.arguments().is_empty()
    {
        return Some(Assertion {
            style,
            kind: AssertionKind::Predicate,
            predicate: Some(predicate),
            comparison: None,
            actual,
            expected: None,
            negated: chain.negated,
            node: expect_call,
            report_node: actual,
        });
    }

    if let Some(comparison) = get_jest_comparison(matcher.text())
        && expect_call.arguments().len() == 1
    {
        let expected = get_argument_at_index(expect_call, 0)?;
        return Some(Assertion {
            style,
            kind: AssertionKind::Comparison,
            predicate: None,
            comparison: Some(comparison),
            actual,
            expected: Some(expected),
            negated: chain.negated,
            node: expect_call,
            report_node: matcher,
        });
    }

    None
}

fn get_jest_comparison(name: &str) -> Option<AssertionComparison> {
    match name {
        "toBe" => Some(AssertionComparison::Strict),
        "toEqual" | "toStrictEqual" => Some(AssertionComparison::Deep),
        _ => None,
    }
}

struct ExpectChain {
    expect_call: P<Node>,
    negated: bool,
}

fn extract_expect_chain(node: P<Node>) -> Option<ExpectChain> {
    let mut current = node;
    let mut negated = false;

    while is_member_expression(Some(current)) && !sonar::is_computed_member(current) {
        if negated || !sonar::is_identifier(sonar::member_property(current), &["not"]) {
            return None;
        }
        negated = true;
        current = sonar::member_object(current)?;
    }

    if !is_call_expression(Some(current))
        || current.arguments().len() != 1
        || !sonar::is_identifier(sonar::callee(current), &["expect"])
    {
        return None;
    }

    Some(ExpectChain { expect_call: current, negated })
}

fn extract_node_js_assertion(ctx: &mut RuleContext<'_>, node: P<Node>) -> Option<Assertion> {
    let assert_call = get_node_js_assert_call(ctx, node)?;

    if assert_call.method == "assert" || assert_call.method == "ok" {
        let actual = get_argument_at_index(node, 0)?;
        return Some(Assertion {
            style: AssertionStyle::NodeAssert,
            kind: AssertionKind::Predicate,
            predicate: Some(AssertionPredicate::Truthy),
            comparison: None,
            actual,
            expected: None,
            negated: false,
            node,
            report_node: actual,
        });
    }

    let actual = get_argument_at_index(node, 0)?;
    let expected = get_argument_at_index(node, 1)?;

    Some(Assertion {
        style: AssertionStyle::NodeAssert,
        kind: AssertionKind::Comparison,
        predicate: None,
        comparison: Some(get_node_js_comparison(assert_call.method)),
        actual,
        expected: Some(expected),
        negated: assert_call.negated,
        node,
        report_node: assert_call.report_node,
    })
}

fn get_node_js_comparison(method: &str) -> AssertionComparison {
    match method {
        "deepStrictEqual" | "notDeepStrictEqual" | "deepEqual" | "notDeepEqual" => {
            AssertionComparison::Deep
        }
        "looseDeepEqual" | "looseNotDeepEqual" => AssertionComparison::Loose,
        _ => AssertionComparison::Strict,
    }
}

struct NodeJsAssertCall {
    method: &'static str,
    negated: bool,
    report_node: P<Node>,
}

fn get_node_js_assert_call(ctx: &mut RuleContext<'_>, node: P<Node>) -> Option<NodeJsAssertCall> {
    let callee = sonar::callee(node)?;
    let fqn = sonar::get_fully_qualified_name(ctx, callee);
    if let Some(fqn_method) = get_node_js_assert_method_from_fqn(fqn.as_deref()) {
        let is_strict = fqn.as_deref().is_some_and(|s| s.starts_with("assert.strict."));
        return Some(NodeJsAssertCall {
            method: normalize_node_js_assert_method(fqn_method, is_strict),
            negated: fqn_method.starts_with("not"),
            report_node: callee,
        });
    }

    if sonar::is_method_call(node) && sonar::is_identifier(sonar::member_object(callee), &["assert"])
    {
        let property = sonar::member_property(callee)?;
        let method = get_node_js_assert_method_from_name(property.text())?;
        if method == "deepEqual" || method == "notDeepEqual" {
            return None;
        }
        return Some(NodeJsAssertCall {
            method: normalize_node_js_assert_method(method, false),
            negated: method.starts_with("not"),
            report_node: property,
        });
    }

    None
}

fn normalize_node_js_assert_method(method: &'static str, is_strict_assert: bool) -> &'static str {
    if method == "deepEqual" {
        return if is_strict_assert { method } else { "looseDeepEqual" };
    }
    if method == "notDeepEqual" {
        return if is_strict_assert { method } else { "looseNotDeepEqual" };
    }
    method
}

fn get_node_js_assert_method_from_fqn(fqn: Option<&str>) -> Option<&'static str> {
    match fqn? {
        "assert" | "assert.strict" => Some("assert"),
        "assert.ok" | "assert.strict.ok" => Some("ok"),
        "assert.deepEqual" | "assert.strict.deepEqual" => Some("deepEqual"),
        "assert.notDeepEqual" | "assert.strict.notDeepEqual" => Some("notDeepEqual"),
        "assert.strictEqual" | "assert.strict.strictEqual" => Some("strictEqual"),
        "assert.notStrictEqual" | "assert.strict.notStrictEqual" => Some("notStrictEqual"),
        "assert.deepStrictEqual" | "assert.strict.deepStrictEqual" => Some("deepStrictEqual"),
        "assert.notDeepStrictEqual" | "assert.strict.notDeepStrictEqual" => {
            Some("notDeepStrictEqual")
        }
        _ => None,
    }
}

fn get_node_js_assert_method_from_name(name: &str) -> Option<&'static str> {
    match name {
        "ok" => Some("ok"),
        "deepEqual" => Some("deepEqual"),
        "notDeepEqual" => Some("notDeepEqual"),
        "strictEqual" => Some("strictEqual"),
        "notStrictEqual" => Some("notStrictEqual"),
        "deepStrictEqual" => Some("deepStrictEqual"),
        "notDeepStrictEqual" => Some("notDeepStrictEqual"),
        _ => None,
    }
}
