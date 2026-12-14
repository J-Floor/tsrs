//! Port of `internal/sonar/testing/assertion_detection.go`.

use tsrs_ast::Node;
use tsrs_core::P;

use crate::rule::RuleContext;
use crate::sonar_rules::shared as sonar;

use super::expect_call_chain::{is_call_expression, is_call_node, is_member_expression};
use super::other_frameworks::playwright_is_expect_fqn;

const GLOBAL_EXPECT_NAMES: &[&str] =
    &["expect", "expectAsync", "expectObservable", "expectSubscriptions", "expectTypeOf"];

const ASSERTION_DETECTION_NODE_ASSERT_MODULES: &[&str] =
    &["assert", "assert/strict", "node:assert", "node:assert/strict"];

pub fn is_global_expect_assertion(ctx: &mut RuleContext<'_>, node: P<Node>) -> bool {
    let Some(callee) = sonar::callee(node) else {
        return false;
    };
    if !is_member_expression(Some(callee)) {
        return false;
    }

    let mut current = sonar::member_object(callee);
    while is_member_expression(current) {
        current = current.and_then(sonar::member_object);
    }

    if !is_call_expression(current) {
        return false;
    }

    let inner_call = current.expect("checked call");
    let Some(inner_callee) = sonar::callee(inner_call) else {
        return false;
    };
    if sonar::is_identifier(Some(inner_callee), GLOBAL_EXPECT_NAMES) {
        return true;
    }
    sonar::get_fully_qualified_name(ctx, inner_callee)
        .is_some_and(|fqn| playwright_is_expect_fqn(&fqn))
}

pub fn is_node_assert_assertion(ctx: &mut RuleContext<'_>, node: P<Node>) -> bool {
    if !is_call_node(Some(node)) {
        return false;
    }
    if !sonar::imports_module(ctx, ASSERTION_DETECTION_NODE_ASSERT_MODULES) {
        return false;
    }
    let Some(fqn) = sonar::get_fully_qualified_name(ctx, node) else {
        return false;
    };
    fqn.split('.').next() == Some("assert")
}
