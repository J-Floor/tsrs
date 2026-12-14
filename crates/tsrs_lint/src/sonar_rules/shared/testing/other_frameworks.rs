//! Port of `aws_cdk_assertions.go`, `chai_framework.go`, `cypress_framework.go`,
//! `playwright.go`, `sinon.go`, `uvu.go`, and `vitest.go`.

use rustc_hash::FxHashSet;
use tsrs_ast::{FunctionFlags, Node};
use tsrs_core::P;

use crate::rule::RuleContext;
use crate::sonar_rules::shared as sonar;

use super::ava::{resolve_local_helper, resolve_single_write_expression};
use super::expect_call_chain::{is_call_node, is_member_expression, part_at};

// ---- AWS CDK Assertions ----

const AWS_CDK_TEMPLATE_METHODS: &[&str] = &[
    "resourceCountIs",
    "resourcePropertiesCountIs",
    "hasResourceProperties",
    "hasResource",
    "allResources",
    "allResourcesProperties",
    "hasParameter",
    "hasOutput",
    "hasMapping",
    "hasCondition",
    "templateMatches",
];

const AWS_CDK_ANNOTATIONS_METHODS: &[&str] =
    &["hasError", "hasNoError", "hasWarning", "hasNoWarning", "hasInfo", "hasNoInfo"];

const AWS_CDK_TAGS_METHODS: &[&str] = &["hasValues", "hasNone"];

pub fn aws_cdk_is_assertion(ctx: &mut RuleContext<'_>, node: P<Node>) -> bool {
    if !is_call_node(Some(node)) {
        return false;
    }
    let Some(fqn) = sonar::get_fully_qualified_name(ctx, node) else {
        return false;
    };
    is_aws_cdk_fqn_assertion(&fqn)
}

fn is_aws_cdk_fqn_assertion(fqn: &str) -> bool {
    let normalized = fqn.replace('/', ".");
    let Some(last_dot) = normalized.rfind('.') else {
        return false;
    };
    let factory = &normalized[..last_dot];
    let method = &normalized[last_dot + 1..];
    let allowed: &[&str] = match factory {
        "aws-cdk-lib.assertions.Template.fromStack"
        | "aws-cdk-lib.assertions.Template.fromJSON"
        | "aws-cdk-lib.assertions.Template.fromString" => AWS_CDK_TEMPLATE_METHODS,
        "aws-cdk-lib.assertions.Annotations.fromStack" => AWS_CDK_ANNOTATIONS_METHODS,
        "aws-cdk-lib.assertions.Tags.fromStack" => AWS_CDK_TAGS_METHODS,
        _ => return false,
    };
    allowed.contains(&method)
}

// ---- Chai Framework ----

pub fn chai_is_assertion(ctx: &mut RuleContext<'_>, node: P<Node>) -> bool {
    chai_is_assert_usage(ctx, node)
        || chai_is_expect_usage(ctx, node)
        || chai_is_should_usage(node)
}

fn chai_is_assert_usage(ctx: &mut RuleContext<'_>, node: P<Node>) -> bool {
    let Some(fqn) = chai_fqn_for_call_expression(ctx, node) else {
        return false;
    };
    if fqn.is_empty() {
        return false;
    }
    let mut parts = fqn.split('.');
    parts.next() == Some("chai") && parts.next() == Some("assert")
}

fn chai_is_expect_usage(ctx: &mut RuleContext<'_>, node: P<Node>) -> bool {
    chai_fqn_for_call_expression(ctx, node).as_deref() == Some("chai.expect")
}

fn chai_is_should_usage(node: P<Node>) -> bool {
    sonar::is_member_expression(node) && sonar::is_identifier(sonar::member_property(node), &["should"])
}

fn chai_fqn_for_call_expression(ctx: &mut RuleContext<'_>, node: P<Node>) -> Option<String> {
    if !is_call_node(Some(node)) {
        return None;
    }
    sonar::get_fully_qualified_name(ctx, node)
}

// ---- Cypress Framework ----

const CYPRESS_ASSERTION_METHODS: &[&str] = &["should", "and"];

pub fn cypress_is_assertion(ctx: &mut RuleContext<'_>, node: P<Node>) -> bool {
    if !is_call_node(Some(node)) {
        return false;
    }
    let Some(callee) = sonar::callee(node) else {
        return false;
    };
    if !is_member_expression(Some(callee)) || sonar::is_computed_member(callee) {
        return false;
    }
    if !sonar::is_identifier(sonar::member_property(callee), CYPRESS_ASSERTION_METHODS) {
        return false;
    }
    let Some(object) = sonar::member_object(callee) else {
        return false;
    };
    cypress_chain_starts_with_cy(object) || resolves_to_cy(ctx, object, &mut FxHashSet::default())
}

pub fn cypress_chain_starts_with_cy(node: P<Node>) -> bool {
    if sonar::is_identifier(Some(node), &["cy"]) {
        return true;
    }
    if sonar::is_member_expression(node) {
        return sonar::member_object(node).is_some_and(cypress_chain_starts_with_cy);
    }
    if is_call_node(Some(node)) {
        return sonar::callee(node).is_some_and(cypress_chain_starts_with_cy);
    }
    false
}

pub(crate) fn is_async_or_generator(fn_node: P<Node>) -> bool {
    let flags = tsrs_ast::get_function_flags(Some(fn_node));
    flags.intersects(FunctionFlags::Async | FunctionFlags::Generator)
}

fn resolves_to_cy(
    ctx: &mut RuleContext<'_>,
    node: P<Node>,
    visiting: &mut FxHashSet<P<Node>>,
) -> bool {
    let node = resolve_single_write_expression(ctx, node);
    if !visiting.insert(node) {
        return false;
    }
    if sonar::is_identifier(Some(node), &["cy"]) {
        let Some(var_id) = sonar::get_variable_from_name(ctx, node.text(), node) else {
            return true;
        };
        let sm_rc = sonar::get_scope_manager(ctx);
        let sm = sm_rc.borrow();
        return sm.var(var_id).defs.is_empty();
    }
    if sonar::is_member_expression(node) {
        return sonar::member_object(node).is_some_and(|obj| resolves_to_cy(ctx, obj, visiting));
    }
    if !is_call_node(Some(node)) {
        return false;
    }
    let Some(callee) = sonar::callee(node) else {
        return false;
    };
    if sonar::is_member_expression(callee) {
        return sonar::member_object(callee).is_some_and(|obj| resolves_to_cy(ctx, obj, visiting));
    }
    if !sonar::is_identifier(Some(callee), &[]) {
        return false;
    }
    let Some(helper) = resolve_local_helper(ctx, callee) else {
        return false;
    };
    if is_async_or_generator(helper) {
        return false;
    }
    sonar::get_returned_expression(helper).is_some_and(|ret| resolves_to_cy(ctx, ret, visiting))
}

// ---- Playwright ----

const PLAYWRIGHT_DESCRIBE_MODIFIERS: &[&str] = &["parallel", "serial"];
const PLAYWRIGHT_EXPECT_FQN_ROOTS: &[&str] =
    &["@playwright.test.test.expect", "@playwright.test.expect"];

pub fn playwright_is_describe(node: Option<P<Node>>) -> bool {
    let Some(node) = node else {
        return false;
    };
    if !is_member_expression(Some(node)) || sonar::is_computed_member(node) {
        return false;
    }
    let object = sonar::member_object(node);
    let property = sonar::member_property(node);
    (sonar::is_identifier(object, &["test"]) && sonar::is_identifier(property, &["describe"]))
        || (sonar::is_identifier(property, PLAYWRIGHT_DESCRIBE_MODIFIERS)
            && playwright_is_describe(object))
}

pub fn playwright_is_skipped_test(node: P<Node>) -> bool {
    if !has_string_first_argument(node) {
        return false;
    }
    let callee = sonar::callee(node);
    sonar::is_method_invocation(node, "test", "skip", 0)
        || (is_member_expression(callee)
            && callee.is_some_and(|c| {
                !sonar::is_computed_member(c)
                    && sonar::is_identifier(sonar::member_property(c), &["skip"])
                    && playwright_is_describe(sonar::member_object(c))
            }))
}

pub fn playwright_is_expect_fqn(fqn: &str) -> bool {
    if fqn.is_empty() {
        return false;
    }
    let normalized = fqn.replace('/', ".");
    PLAYWRIGHT_EXPECT_FQN_ROOTS.iter().any(|&root| {
        normalized == root
            || (normalized.starts_with(root)
                && normalized.as_bytes().get(root.len()) == Some(&b'.'))
    })
}

fn has_string_first_argument(node: P<Node>) -> bool {
    if !is_call_node(Some(node)) {
        return false;
    }
    let Some(&first) = node.arguments().first() else {
        return false;
    };
    let first = sonar::unparen(first);
    sonar::is_string_literal(first) || sonar::is_template_literal(first)
}

// ---- Sinon ----

pub fn sinon_is_assertion(ctx: &mut RuleContext<'_>, node: P<Node>) -> bool {
    if !is_call_node(Some(node)) {
        return false;
    }
    sonar::get_fully_qualified_name(ctx, node).is_some_and(|fqn| is_sinon_fqn_assertion(&fqn))
}

fn is_sinon_fqn_assertion(fqn: &str) -> bool {
    if fqn.is_empty() {
        return false;
    }
    let mut parts = fqn.split('.');
    parts.next() == Some("sinon")
        && parts.next() == Some("assert")
        && parts.next().is_some()
        && parts.next().is_none()
}

// ---- Uvu ----

const UVU_ASSERT_METHOD_NAMES: &[&str] = &[
    "equal",
    "fixture",
    "instance",
    "match",
    "ok",
    "snapshot",
    "throws",
    "type",
    "unreachable",
];

const UVU_NEGATED_ASSERT_METHOD_NAMES: &[&str] =
    &["equal", "fixture", "instance", "match", "ok", "snapshot", "throws", "type"];

pub fn uvu_is_assertion(ctx: &mut RuleContext<'_>, node: P<Node>) -> bool {
    if !is_call_node(Some(node)) {
        return false;
    }
    sonar::get_fully_qualified_name(ctx, node).is_some_and(|fqn| is_uvu_fqn_assertion(&fqn))
}

fn is_uvu_fqn_assertion(fqn: &str) -> bool {
    let normalized = fqn.replace('/', ".");
    let Some(rest) = normalized.strip_prefix("uvu.assert.") else {
        return false;
    };
    let mut parts: Vec<&str> = rest.split('.').collect();
    if parts.first() == Some(&"default") {
        parts.remove(0);
    }
    let first = part_at(&parts, 0);
    if first == "is" {
        return parts.len() == 1 || (parts.len() == 2 && parts[1] == "not");
    }
    if first == "not" {
        return parts.len() == 1
            || (parts.len() == 2 && UVU_NEGATED_ASSERT_METHOD_NAMES.contains(&parts[1]));
    }
    parts.len() == 1 && UVU_ASSERT_METHOD_NAMES.contains(&first)
}

// ---- Vitest ----

const VITEST_SKIP_FUNCTIONS: &[&str] = &["it", "test", "describe", "suite"];

pub const VITEST_TYPE_LEVEL_ROOTS: &[&str] = &["vitest.expectTypeOf", "vitest.assertType"];

const VITEST_ASSERTION_ROOTS: &[&str] =
    &["bun:test.expect", "vitest.expect", "vitest.expectTypeOf", "vitest.assertType"];

const VITEST_NON_ASSERTION_EXPECT_MEMBERS: &[&str] = &[
    "extend",
    "addEqualityTesters",
    "addSnapshotSerializer",
    "getState",
    "setState",
    "assertions",
    "hasAssertions",
];

pub fn vitest_is_skipped_test(node: P<Node>) -> bool {
    VITEST_SKIP_FUNCTIONS.iter().any(|&name| sonar::is_method_invocation(node, name, "skip", 0))
}

pub fn vitest_is_assertion(ctx: &mut RuleContext<'_>, node: P<Node>) -> bool {
    if !is_call_node(Some(node)) {
        return false;
    }
    sonar::get_fully_qualified_name(ctx, node).is_some_and(|fqn| is_vitest_fqn_assertion(&fqn))
}

fn is_vitest_fqn_assertion(fqn: &str) -> bool {
    if fqn.is_empty()
        || !VITEST_ASSERTION_ROOTS.iter().any(|&root| {
            fqn == root || (fqn.starts_with(root) && fqn.as_bytes().get(root.len()) == Some(&b'.'))
        })
    {
        return false;
    }
    let mut parts = fqn.split('.');
    let _first = parts.next();
    let namespace = parts.next().unwrap_or("");
    let member = parts.next().unwrap_or("");
    !(namespace == "expect" && VITEST_NON_ASSERTION_EXPECT_MEMBERS.contains(&member))
}
