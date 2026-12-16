//! Port of `SonarJS` rule `no-inverted-boolean-check` (S1940) from
//! `internal/rules/no_inverted_boolean_check`.

use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use crate::protocol::{RuleMessage, Suggestion};
use crate::rule::{Listener, Rule, RuleContext, replace_node};
use crate::sonar_rules::shared as sonar;

fn inverted_operator(kind: Kind) -> Option<&'static str> {
    match kind {
        Kind::EqualsEqualsToken => Some("!="),
        Kind::ExclamationEqualsToken => Some("=="),
        Kind::EqualsEqualsEqualsToken => Some("!=="),
        Kind::ExclamationEqualsEqualsToken => Some("==="),
        Kind::GreaterThanToken => Some("<="),
        Kind::LessThanToken => Some(">="),
        Kind::GreaterThanEqualsToken => Some("<"),
        Kind::LessThanEqualsToken => Some(">"),
        _ => None,
    }
}

fn build_use_opposite_operator_message(inverted: &str) -> RuleMessage {
    RuleMessage {
        id: "useOppositeOperator".into(),
        description: format!("Use the opposite operator ({inverted}) instead."),
        help: String::new(),
    }
}

fn build_suggest_operation_inversion_message() -> RuleMessage {
    RuleMessage {
        id: "suggestOperationInversion".into(),
        description: "Invert inner operation (apply if NaN is not expected)".into(),
        help: String::new(),
    }
}

fn is_estree_unary_expression(node: P<Node>) -> bool {
    match node.kind() {
        Kind::PrefixUnaryExpression => !matches!(
            node.as_prefix_unary_expression().operator,
            Kind::PlusPlusToken | Kind::MinusMinusToken
        ),
        Kind::TypeOfExpression | Kind::VoidExpression | Kind::DeleteExpression => true,
        _ => false,
    }
}

#[derive(Default)]
pub struct NoInvertedBooleanCheck;

impl Rule for NoInvertedBooleanCheck {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(listener, Listener::Enter(Kind::PrefixUnaryExpression))
    }

    fn visit(&mut self, _listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        let unary = node.as_prefix_unary_expression();
        if unary.operator != Kind::ExclamationToken {
            return;
        }
        let condition = sonar::unparen(unary.operand);
        if !sonar::is_estree_binary_expression(condition) {
            return;
        }
        let binary = condition.as_binary_expression();
        let Some(inverted) = inverted_operator(binary.operator_token.kind()) else {
            return;
        };
        let file = ctx.source_file;
        let left = tsrs_scanner::get_source_text_of_node_from_source_file(
            file,
            sonar::unparen(binary.left),
            false,
        );
        let right = tsrs_scanner::get_source_text_of_node_from_source_file(
            file,
            sonar::unparen(binary.right()),
            false,
        );
        let (start, end) = if sonar::get_parent(node).is_some_and(is_estree_unary_expression) {
            ("(", ")")
        } else {
            ("", "")
        };
        ctx.report_node_with_suggestions(
            node,
            build_use_opposite_operator_message(inverted),
            || {
                vec![Suggestion {
                    message: build_suggest_operation_inversion_message(),
                    fixes: vec![replace_node(
                        file,
                        node,
                        format!("{start}{left} {inverted} {right}{end}"),
                    )],
                }]
            },
        );
    }
}
