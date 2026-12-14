//! Port of `internal/sonar/testing/assertions_chai.go` and `assertions_chai_common.go`.

use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use crate::rule::RuleContext;
use crate::sonar_rules::shared as sonar;

use super::assertions::{
    Assertion, AssertionComparison, AssertionKind, AssertionPredicate, AssertionStyle,
};
use super::expect_call_chain::{
    get_argument_at_index, is_call_expression, is_call_node, is_member_expression,
};

#[derive(Clone, Copy)]
pub(crate) struct ChaiPredicate {
    pub predicate: AssertionPredicate,
    pub negated: bool,
}

pub(crate) fn get_chai_property_predicate(name: &str) -> Option<ChaiPredicate> {
    match name {
        "ok" => Some(ChaiPredicate { predicate: AssertionPredicate::Truthy, negated: false }),
        "true" => Some(ChaiPredicate { predicate: AssertionPredicate::True, negated: false }),
        "false" => Some(ChaiPredicate { predicate: AssertionPredicate::False, negated: false }),
        "null" => Some(ChaiPredicate { predicate: AssertionPredicate::Null, negated: false }),
        "undefined" => {
            Some(ChaiPredicate { predicate: AssertionPredicate::Undefined, negated: false })
        }
        "exist" | "exists" => {
            Some(ChaiPredicate { predicate: AssertionPredicate::Exists, negated: false })
        }
        _ => None,
    }
}

pub(crate) fn extract_chai_assertion(
    ctx: &mut RuleContext<'_>,
    node: P<Node>,
    allow_global: bool,
) -> Option<Assertion> {
    if is_call_node(Some(node)) {
        if let Some(a) = extract_chai_assert_assertion(ctx, node, allow_global) {
            return Some(a);
        }
        if let Some(a) = extract_chai_expect_call_assertion(ctx, node, allow_global) {
            return Some(a);
        }
        return extract_chai_should_call_assertion(node);
    }

    if sonar::is_member_expression(node) {
        if let Some(a) = extract_chai_expect_property_assertion(ctx, node, allow_global) {
            return Some(a);
        }
        return extract_chai_should_property_assertion(node);
    }

    None
}

fn extract_chai_assert_assertion(
    ctx: &mut RuleContext<'_>,
    node: P<Node>,
    allow_global: bool,
) -> Option<Assertion> {
    let assert_call = get_chai_assert_call(ctx, node, allow_global)?;

    if let Some(predicate) = get_chai_assert_predicate(assert_call.method) {
        let actual = get_argument_at_index(node, 0)?;
        return Some(Assertion {
            style: AssertionStyle::ChaiAssert,
            kind: AssertionKind::Predicate,
            predicate: Some(predicate.predicate),
            comparison: None,
            actual,
            expected: None,
            negated: predicate.negated,
            node,
            report_node: actual,
        });
    }

    let actual = get_argument_at_index(node, 0)?;
    let expected = get_argument_at_index(node, 1)?;

    Some(Assertion {
        style: AssertionStyle::ChaiAssert,
        kind: AssertionKind::Comparison,
        predicate: None,
        comparison: Some(get_chai_assert_comparison(assert_call.method)),
        actual,
        expected: Some(expected),
        negated: assert_call.method.starts_with("not"),
        node,
        report_node: assert_call.report_node,
    })
}

fn get_chai_assert_comparison(method: &str) -> AssertionComparison {
    match method {
        "equal" | "notEqual" => AssertionComparison::Loose,
        "deepEqual" | "notDeepEqual" => AssertionComparison::Deep,
        _ => AssertionComparison::Strict,
    }
}

struct ChaiAssertCall {
    method: &'static str,
    report_node: P<Node>,
}

fn get_chai_assert_call(
    ctx: &mut RuleContext<'_>,
    node: P<Node>,
    allow_global: bool,
) -> Option<ChaiAssertCall> {
    let callee = sonar::callee(node)?;
    let fqn = sonar::get_fully_qualified_name(ctx, callee);
    if let Some(fqn_method) = get_chai_assert_method_from_fqn(fqn.as_deref()) {
        return Some(ChaiAssertCall { method: fqn_method, report_node: callee });
    }

    if allow_global
        && sonar::is_identifier(Some(callee), &["assert"])
        && is_global_assert_reference(ctx, node)
    {
        return Some(ChaiAssertCall { method: "assert", report_node: callee });
    }

    if allow_global
        && sonar::is_method_call(node)
        && sonar::is_identifier(sonar::member_object(callee), &["assert"])
        && is_global_assert_reference(ctx, node)
    {
        let property = sonar::member_property(callee)?;
        if let Some(method) = get_chai_assert_method_from_name(property.text()) {
            return Some(ChaiAssertCall { method, report_node: property });
        }
    }

    None
}

fn is_global_assert_reference(ctx: &mut RuleContext<'_>, node: P<Node>) -> bool {
    let Some(var_id) = sonar::get_variable_from_name(ctx, "assert", node) else {
        return true;
    };
    let sm_rc = sonar::get_scope_manager(ctx);
    let sm = sm_rc.borrow();
    sm.var(var_id).defs.is_empty()
}

fn get_chai_assert_method_from_fqn(fqn: Option<&str>) -> Option<&'static str> {
    let fqn = fqn?;
    if !fqn.starts_with("chai.assert") {
        return None;
    }
    let method = fqn.split('.').nth(2).unwrap_or("assert");
    get_chai_assert_method_from_name(method)
}

fn get_chai_assert_method_from_name(name: &str) -> Option<&'static str> {
    match name {
        "assert" => Some("assert"),
        "ok" => Some("ok"),
        "isOk" => Some("isOk"),
        "isNotOk" => Some("isNotOk"),
        "isTrue" => Some("isTrue"),
        "isFalse" => Some("isFalse"),
        "isNull" => Some("isNull"),
        "isNotNull" => Some("isNotNull"),
        "isUndefined" => Some("isUndefined"),
        "isDefined" => Some("isDefined"),
        "exists" => Some("exists"),
        "notExists" => Some("notExists"),
        "equal" => Some("equal"),
        "notEqual" => Some("notEqual"),
        "strictEqual" => Some("strictEqual"),
        "notStrictEqual" => Some("notStrictEqual"),
        "deepEqual" => Some("deepEqual"),
        "notDeepEqual" => Some("notDeepEqual"),
        _ => None,
    }
}

fn get_chai_assert_predicate(method: &str) -> Option<ChaiPredicate> {
    match method {
        "assert" | "ok" | "isOk" => {
            Some(ChaiPredicate { predicate: AssertionPredicate::Truthy, negated: false })
        }
        "isNotOk" => Some(ChaiPredicate { predicate: AssertionPredicate::Truthy, negated: true }),
        "isTrue" => Some(ChaiPredicate { predicate: AssertionPredicate::True, negated: false }),
        "isFalse" => Some(ChaiPredicate { predicate: AssertionPredicate::False, negated: false }),
        "isNull" => Some(ChaiPredicate { predicate: AssertionPredicate::Null, negated: false }),
        "isNotNull" => Some(ChaiPredicate { predicate: AssertionPredicate::Null, negated: true }),
        "isUndefined" => {
            Some(ChaiPredicate { predicate: AssertionPredicate::Undefined, negated: false })
        }
        "isDefined" => {
            Some(ChaiPredicate { predicate: AssertionPredicate::Defined, negated: false })
        }
        "exists" => Some(ChaiPredicate { predicate: AssertionPredicate::Exists, negated: false }),
        "notExists" => Some(ChaiPredicate { predicate: AssertionPredicate::Exists, negated: true }),
        _ => None,
    }
}

fn extract_chai_expect_call_assertion(
    ctx: &mut RuleContext<'_>,
    node: P<Node>,
    allow_global: bool,
) -> Option<Assertion> {
    if !sonar::is_method_call(node) {
        return None;
    }

    let callee = sonar::callee(node)?;
    let property = sonar::member_property(callee)?;
    let obj = sonar::member_object(callee)?;
    let comparison = get_chai_comparison(property.text(), obj)?;
    let chain = extract_chai_expect_chain(ctx, obj, allow_global)?;
    let expected = get_argument_at_index(node, 0)?;

    Some(Assertion {
        style: AssertionStyle::ChaiBDD,
        kind: AssertionKind::Comparison,
        predicate: None,
        comparison: Some(comparison),
        actual: chain.actual,
        expected: Some(expected),
        negated: chain.negated,
        node,
        report_node: property,
    })
}

fn extract_chai_expect_property_assertion(
    ctx: &mut RuleContext<'_>,
    node: P<Node>,
    allow_global: bool,
) -> Option<Assertion> {
    let property = sonar::member_property(node)?;
    if sonar::is_computed_member(node) || property.kind() != Kind::Identifier {
        return None;
    }
    let predicate = get_chai_property_predicate(property.text())?;
    let chain = extract_chai_expect_chain(ctx, sonar::member_object(node)?, allow_global)?;

    Some(Assertion {
        style: AssertionStyle::ChaiBDD,
        kind: AssertionKind::Predicate,
        predicate: Some(predicate.predicate),
        comparison: None,
        actual: chain.actual,
        expected: None,
        negated: chain.negated != predicate.negated,
        node,
        report_node: chain.actual,
    })
}

struct ChaiChain {
    actual: P<Node>,
    negated: bool,
}

fn extract_chai_expect_chain(
    ctx: &mut RuleContext<'_>,
    node: P<Node>,
    allow_global: bool,
) -> Option<ChaiChain> {
    let chain = extract_member_chain(node)?;
    if !is_call_expression(Some(chain.base)) || chain.base.arguments().is_empty() {
        return None;
    }
    if !is_chai_expect_call(ctx, chain.base, allow_global) {
        return None;
    }
    let actual = get_argument_at_index(chain.base, 0)?;
    Some(ChaiChain { actual, negated: chain.properties.iter().any(|p| p == "not") })
}

fn is_chai_expect_call(ctx: &mut RuleContext<'_>, node: P<Node>, allow_global: bool) -> bool {
    let Some(callee) = sonar::callee(node) else {
        return false;
    };
    sonar::get_fully_qualified_name(ctx, callee).as_deref() == Some("chai.expect")
        || (allow_global && sonar::is_identifier(Some(callee), &["expect"]))
}

fn extract_chai_should_call_assertion(node: P<Node>) -> Option<Assertion> {
    if !sonar::is_method_call(node) {
        return None;
    }

    let callee = sonar::callee(node)?;
    let property = sonar::member_property(callee)?;
    let obj = sonar::member_object(callee)?;
    let comparison = get_chai_comparison(property.text(), obj)?;
    let chain = extract_chai_should_chain(obj)?;
    let expected = get_argument_at_index(node, 0)?;

    Some(Assertion {
        style: AssertionStyle::ChaiBDD,
        kind: AssertionKind::Comparison,
        predicate: None,
        comparison: Some(comparison),
        actual: chain.actual,
        expected: Some(expected),
        negated: chain.negated,
        node,
        report_node: property,
    })
}

fn extract_chai_should_property_assertion(node: P<Node>) -> Option<Assertion> {
    let property = sonar::member_property(node)?;
    if sonar::is_computed_member(node) || property.kind() != Kind::Identifier {
        return None;
    }
    let predicate = get_chai_property_predicate(property.text())?;
    let chain = extract_chai_should_chain(sonar::member_object(node)?)?;

    Some(Assertion {
        style: AssertionStyle::ChaiBDD,
        kind: AssertionKind::Predicate,
        predicate: Some(predicate.predicate),
        comparison: None,
        actual: chain.actual,
        expected: None,
        negated: chain.negated != predicate.negated,
        node,
        report_node: chain.actual,
    })
}

fn extract_chai_should_chain(node: P<Node>) -> Option<ChaiChain> {
    let mut properties = Vec::new();
    let mut current = node;

    while is_member_expression(Some(current)) && !sonar::is_computed_member(current) {
        let property = sonar::member_property(current)?;
        if property.kind() != Kind::Identifier {
            return None;
        }
        if property.text() == "should" {
            return Some(ChaiChain {
                actual: sonar::member_object(current)?,
                negated: properties.iter().any(|p| p == "not"),
            });
        }
        properties.insert(0, property.text().to_owned());
        current = sonar::member_object(current)?;
    }

    None
}

struct MemberChain {
    base: P<Node>,
    properties: Vec<String>,
}

fn extract_member_chain(node: P<Node>) -> Option<MemberChain> {
    let mut properties = Vec::new();
    let mut current = node;

    while is_member_expression(Some(current)) && !sonar::is_computed_member(current) {
        let property = sonar::member_property(current)?;
        if property.kind() != Kind::Identifier {
            return None;
        }
        properties.insert(0, property.text().to_owned());
        current = sonar::member_object(current)?;
    }

    Some(MemberChain { base: current, properties })
}

fn get_chai_comparison(matcher: &str, chain_node: P<Node>) -> Option<AssertionComparison> {
    if matcher == "eql" || matcher == "eqls" {
        return Some(AssertionComparison::Deep);
    }
    if matches!(matcher, "equal" | "equals" | "eq") {
        if let Some(chain) = extract_member_chain(chain_node)
            && chain.properties.iter().any(|p| p == "deep")
        {
            return Some(AssertionComparison::Deep);
        }
        return Some(AssertionComparison::Strict);
    }
    None
}
