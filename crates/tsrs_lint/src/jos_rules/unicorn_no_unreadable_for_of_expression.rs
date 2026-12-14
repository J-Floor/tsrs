//! Port of `J-Floor/tsgolint`'s `internal/rules/unicorn_no_unreadable_for_of_expression/unicorn_no_unreadable_for_of_expression.go`.
//!
//! Disallow unreadable iterable expressions in `for…of` and `for await…of` loop headers.

use tsrs_ast::{self as ast, Kind, Node};
use tsrs_checker::Checker;
use tsrs_core::P;

use super::shared::unicorn_shared::{
    MethodCall, Tri, is_iterator_expression, is_literal, is_method_call, is_template_literal,
    static_string_value, unparen, unwrap_expression,
};
use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};

const MESSAGE_ID: &str = "no-unreadable-for-of-expression";
const ARRAY_ITERATION_METHODS: &[&str] = &["filter", "map"];
const ITERATOR_HELPER_METHODS: &[&str] = &["drop", "filter", "flatMap", "map", "take"];

#[derive(Default)]
pub struct UnicornNoUnreadableForOfExpression;

fn is_simple_property(node: P<Node>) -> bool {
    matches!(node.kind(), Kind::Identifier | Kind::PrivateIdentifier)
}

// `a.b` without `?.` or computed access, over a simple object.
fn is_simple_member_expression(node: P<Node>) -> bool {
    if node.kind() != Kind::PropertyAccessExpression {
        return false;
    }
    let access = node.as_property_access_expression();
    if access.question_dot_token().is_some() {
        return false;
    }
    is_simple_property(access.name()) && is_simple_iterable_expression(access.expression)
}

fn is_simple_argument_expression(node: P<Node>) -> bool {
    let node = unwrap_expression(node);
    if matches!(node.kind(), Kind::Identifier | Kind::ThisKeyword | Kind::SuperKeyword)
        || is_literal(node)
        || is_template_literal(node)
        || is_simple_member_expression(node)
    {
        return true;
    }
    if node.kind() == Kind::CallExpression {
        let call = node.as_call_expression();
        if call.question_dot_token().is_none() && call.arguments.nodes().is_empty() {
            let callee = unparen(call.expression);
            return callee.kind() == Kind::Identifier || is_simple_member_expression(callee);
        }
    }
    false
}

fn should_skip_duplicate_loop_case(node: P<Node>) -> bool {
    is_method_call(
        node,
        &MethodCall {
            methods: ARRAY_ITERATION_METHODS,
            arguments_length: None,
            minimum_arguments: Some(1),
            maximum_arguments: None,
            optional_call: Tri::No,
            optional_member: Tri::No,
            computed: Tri::No,
        },
    )
}

fn is_simple_call_expression(node: P<Node>) -> bool {
    if node.kind() != Kind::CallExpression {
        return false;
    }
    let call = node.as_call_expression();
    if call.question_dot_token().is_some() || should_skip_duplicate_loop_case(node) {
        return false;
    }
    let callee = unparen(call.expression);
    if callee.kind() != Kind::Identifier && !is_simple_member_expression(callee) {
        return false;
    }
    for &raw_argument in call.arguments.nodes() {
        let argument = unwrap_expression(raw_argument);
        if is_simple_argument_expression(argument) {
            continue;
        }
        if argument.kind() != Kind::ArrayLiteralExpression {
            return false;
        }
        for &element in argument.as_array_literal_expression().elements.nodes() {
            if ast::is_omitted_expression(element) || !is_simple_argument_expression(element) {
                return false;
            }
        }
    }
    true
}

// A value that needs no name in the loop header.
fn is_simple_iterable_expression(node: P<Node>) -> bool {
    let node = unwrap_expression(node);
    if matches!(
        node.kind(),
        Kind::Identifier
            | Kind::ThisKeyword
            | Kind::SuperKeyword
            | Kind::ArrayLiteralExpression
    ) || is_literal(node)
        || static_string_value(node).is_some()
    {
        return true;
    }
    is_simple_member_expression(node) || is_simple_call_expression(node)
}

// `iterator.map(fn)` and the other lazy helpers, on an iterator by name or type.
fn is_lazy_iterator_helper_call(checker: &mut Checker, node: P<Node>) -> bool {
    is_method_call(
        node,
        &MethodCall {
            methods: ITERATOR_HELPER_METHODS,
            arguments_length: None,
            minimum_arguments: Some(1),
            maximum_arguments: None,
            optional_call: Tri::No,
            optional_member: Tri::No,
            computed: Tri::No,
        },
    ) && is_iterator_expression(
        checker,
        unparen(node.as_call_expression().expression)
            .as_property_access_expression()
            .expression,
    )
}

fn is_duplicate_loop_case(checker: &mut Checker, node: P<Node>) -> bool {
    should_skip_duplicate_loop_case(node)
        && !is_iterator_expression(
            checker,
            unparen(node.as_call_expression().expression)
                .as_property_access_expression()
                .expression,
        )
}

impl Rule for UnicornNoUnreadableForOfExpression {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(listener, Listener::Enter(Kind::ForOfStatement))
    }

    fn visit(&mut self, _listener: Listener, node: P<Node>, context: &mut RuleContext<'_>) {
        let loop_stmt = node.as_for_in_or_of_statement();
        let right = unwrap_expression(loop_stmt.expression);
        if !is_lazy_iterator_helper_call(context.checker, right)
            && (is_duplicate_loop_case(context.checker, right)
                || is_simple_iterable_expression(right))
        {
            return;
        }
        let loop_kind =
            if loop_stmt.await_modifier.is_some() { "for await…of" } else { "for…of" };
        context.report_node(
            unparen(loop_stmt.expression),
            RuleMessage {
                id: MESSAGE_ID.into(),
                description: format!(
                    "Move the complex iterable expression out of the `{loop_kind}` loop header."
                ),
                help: String::new(),
            },
        );
    }
}
