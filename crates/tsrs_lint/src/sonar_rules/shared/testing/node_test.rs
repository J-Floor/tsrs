//! Port of `internal/sonar/testing/node_test_framework.go`.

use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use crate::rule::RuleContext;
use crate::sonar_rules::shared as sonar;

use super::ava::first_parameter_identifier;
use super::expect_call_chain::{is_call_node, is_member_expression};
use super::test_frameworks::SkippedTest;

const NODE_TEST_ROOT: &str = "test";

pub fn node_test_get_skipped_tests(
    ctx: &mut RuleContext<'_>,
    call: P<Node>,
) -> Option<Vec<SkippedTest>> {
    let callee = sonar::callee(call)?;
    if sonar::get_fully_qualified_name(ctx, callee).as_deref() != Some("test") {
        return None;
    }
    let arguments = call.arguments();
    if arguments.len() == 2 {
        return node_test_get_context_skips(ctx, arguments[1]);
    }
    if arguments.len() == 3 {
        let options =
            sonar::get_value_of_expression(ctx, arguments[1], &is_object_expression, false);
        let skip_property = options.and_then(|opts| sonar::get_property(ctx, opts, "skip").0);
        let skip_value = skip_property.and_then(|sp| {
            let pv = sonar::property_value(sp)?;
            sonar::get_value_of_expression(ctx, pv, &sonar::is_literal, false)
        });
        if let (Some(skip_prop), Some(skip_val)) = (skip_property, skip_value)
            && matches!(skip_val.kind(), Kind::TrueKeyword | Kind::StringLiteral)
        {
            return Some(vec![SkippedTest {
                node: skip_prop,
                has_reason: skip_val.kind() == Kind::StringLiteral && !skip_val.text().is_empty(),
                comment_target: None,
            }]);
        }
    }
    None
}

fn is_object_expression(node: P<Node>) -> bool {
    node.kind() == Kind::ObjectLiteralExpression && !sonar::is_destructuring_pattern(node)
}

fn declared_variables(ctx: &mut RuleContext<'_>, fn_node: P<Node>) -> Vec<sonar::VariableId> {
    let sm_rc = sonar::get_scope_manager(ctx);
    let sm = sm_rc.borrow();
    let mut variables = Vec::new();
    for scope in &sm.scopes {
        for &vid in &scope.variables {
            let var = sm.var(vid);
            if var.defs.iter().any(|d| d.node == fn_node) {
                variables.push(vid);
            }
        }
    }
    variables
}

fn node_test_get_context_skips(
    ctx: &mut RuleContext<'_>,
    callback: P<Node>,
) -> Option<Vec<SkippedTest>> {
    let fn_node = sonar::resolve_function(ctx, callback)?;
    let parameter = first_parameter_identifier(fn_node)?;
    let variables = declared_variables(ctx, fn_node);

    let sm_rc = sonar::get_scope_manager(ctx);
    let sm = sm_rc.borrow();
    let var_id = variables.into_iter().find(|&vid| sm.var(vid).name == parameter.text())?;
    let variable = sm.var(var_id);

    let mut skips = Vec::new();
    for &rid in &variable.references {
        let identifier = sm.reference(rid).identifier;
        let call = sonar::estree_parent(identifier).and_then(sonar::estree_parent);
        let Some(call) = call else {
            continue;
        };
        if !is_call_node(Some(call))
            || !sonar::is_method_invocation(call, identifier.text(), "skip", 0)
        {
            continue;
        }
        let reason = call.arguments().first().map(|&a| sonar::unparen(a));
        let Some(callee) = sonar::callee(call) else {
            continue;
        };
        skips.push(SkippedTest {
            node: callee,
            has_reason: reason
                .is_some_and(|r| !(sonar::is_string_literal(r) && r.text().is_empty())),
            comment_target: None,
        });
    }
    Some(skips)
}

pub fn node_test_is_assertion(ctx: &mut RuleContext<'_>, node: P<Node>) -> bool {
    if !is_call_node(Some(node)) {
        return false;
    }
    let Some(callee) = sonar::callee(node) else {
        return false;
    };
    let Some(receiver) = node_test_get_assert_receiver(callee) else {
        return false;
    };
    node_test_is_test_context_parameter(ctx, node, receiver)
}

fn node_test_get_assert_receiver(callee: P<Node>) -> Option<P<Node>> {
    if !is_member_expression(Some(callee)) || sonar::is_computed_member(callee) {
        return None;
    }
    let assert_access = sonar::member_object(callee)?;
    if !is_member_expression(Some(assert_access))
        || sonar::is_computed_member(assert_access)
        || !sonar::is_identifier(sonar::member_property(assert_access), &["assert"])
    {
        return None;
    }
    let obj = sonar::member_object(assert_access)?;
    sonar::is_identifier(Some(obj), &[]).then_some(obj)
}

fn node_test_is_test_context_parameter(
    ctx: &mut RuleContext<'_>,
    node: P<Node>,
    receiver: P<Node>,
) -> bool {
    let recv_scope = sonar::get_scope(ctx, receiver);
    let Some(receiver_variable) = sonar::get_variable_from_scope(ctx, recv_scope, receiver.text())
    else {
        return false;
    };

    let mut enclosing = sonar::estree_parent(node);
    while let Some(enc) = enclosing {
        if sonar::is_function_node(enc)
            && let Some(first) = first_parameter_identifier(enc)
        {
            let first_scope = sonar::get_scope(ctx, first);
            if sonar::get_variable_from_scope(ctx, first_scope, first.text())
                == Some(receiver_variable)
            {
                let Some(parent) = sonar::estree_parent(enc) else {
                    return false;
                };
                return is_call_node(Some(parent))
                    && parent.arguments().iter().any(|&arg| sonar::unparen(arg) == enc)
                    && node_test_is_node_test_call(ctx, parent);
            }
        }
        enclosing = sonar::estree_parent(enc);
    }
    false
}

fn node_test_is_node_test_call(ctx: &mut RuleContext<'_>, call: P<Node>) -> bool {
    let Some(fqn) = sonar::get_fully_qualified_name(ctx, call) else {
        return false;
    };
    let root = fqn.split('.').next().unwrap_or("");
    root == NODE_TEST_ROOT
}
