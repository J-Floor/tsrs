//! Port of `internal/sonar/testing/assertions_cypress.go`.

use tsrs_ast::Node;
use tsrs_core::P;

use crate::sonar_rules::shared as sonar;

use super::assertions::{Assertion, AssertionComparison, AssertionKind, AssertionStyle};
use super::assertions_chai::{ChaiPredicate, get_chai_property_predicate};
use super::expect_call_chain::{
    get_argument_at_index, is_call_expression, is_call_node, is_member_expression, part_at,
};

pub(crate) fn extract_cypress_chain_assertion(node: P<Node>) -> Option<Assertion> {
    if !is_call_node(Some(node)) || !sonar::is_method_call(node) {
        return None;
    }
    let callee = sonar::callee(node)?;
    let property = sonar::member_property(callee)?;
    if !sonar::is_identifier(Some(property), &["should", "and"]) {
        return None;
    }

    let predicate_arg = node.arguments().first().map(|&a| sonar::unparen(a))?;
    if !sonar::is_string_literal(predicate_arg) {
        return None;
    }
    let predicate_value = predicate_arg.text();
    let subject = extract_cy_wrap_subject(sonar::member_object(callee)?)?;

    if let Some(comparison) = parse_cypress_comparison_string(predicate_value) {
        let expected = get_argument_at_index(node, 1)?;
        return Some(Assertion {
            style: AssertionStyle::Cypress,
            kind: AssertionKind::Comparison,
            predicate: None,
            comparison: Some(comparison),
            actual: subject,
            expected: Some(expected),
            negated: predicate_value.split('.').any(|p| p == "not"),
            node,
            report_node: property,
        });
    }

    let parsed = parse_cypress_predicate_string(predicate_value)?;
    Some(Assertion {
        style: AssertionStyle::Cypress,
        kind: AssertionKind::Predicate,
        predicate: Some(parsed.predicate),
        comparison: None,
        actual: subject,
        expected: None,
        negated: parsed.negated,
        node,
        report_node: subject,
    })
}

fn parse_cypress_comparison_string(predicate: &str) -> Option<AssertionComparison> {
    let parts: Vec<&str> = predicate.split('.').collect();
    let mut idx = 0;
    if part_at(&parts, idx) == "not" {
        idx += 1;
    }
    if part_at(&parts, idx) == "deep" && part_at(&parts, idx + 1) == "equal" {
        return Some(AssertionComparison::Deep);
    }
    if part_at(&parts, idx) == "equal" {
        return Some(AssertionComparison::Strict);
    }
    None
}

fn extract_cy_wrap_subject(node: P<Node>) -> Option<P<Node>> {
    if is_call_expression(Some(node)) && sonar::is_method_call(node) {
        let callee = sonar::callee(node)?;
        if sonar::is_identifier(sonar::member_object(callee), &["cy"])
            && sonar::is_identifier(sonar::member_property(callee), &["wrap"])
        {
            return get_argument_at_index(node, 0);
        }
        return extract_cy_wrap_subject(sonar::member_object(callee)?);
    }
    if is_member_expression(Some(node)) && !sonar::is_computed_member(node) {
        return extract_cy_wrap_subject(sonar::member_object(node)?);
    }
    None
}

fn parse_cypress_predicate_string(predicate: &str) -> Option<ChaiPredicate> {
    let parts: Vec<&str> = predicate.split('.').collect();
    let mut idx = 0;
    let negated = part_at(&parts, idx) == "not";
    if negated {
        idx += 1;
    }
    if part_at(&parts, idx) == "be" {
        idx += 1;
    }
    let result = get_chai_property_predicate(part_at(&parts, idx))?;
    Some(ChaiPredicate { predicate: result.predicate, negated })
}
