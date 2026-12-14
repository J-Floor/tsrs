//! Port of `SonarJS` rule `index-of-compare-to-positive-number` (S2692) from
//! `internal/rules/index_of_compare_to_positive_number`.

use tsrs_ast::{Kind, Node};
use tsrs_core::{P, jsnum};

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};
use crate::sonar_rules::shared as sonar;

fn build_consider_includes_message() -> RuleMessage {
    RuleMessage {
        id: "considerIncludes".into(),
        description:
            "This check ignores index 0; consider using 'includes' method to make this check safe and explicit."
                .into(),
        help: String::new(),
    }
}

#[derive(Default)]
pub struct IndexOfCompareToPositiveNumber;

impl Rule for IndexOfCompareToPositiveNumber {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(listener, Listener::Enter(Kind::BinaryExpression))
    }

    fn visit(&mut self, _listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        if !sonar::is_required_parser_services(ctx) {
            return;
        }
        let expr = node.as_binary_expression();
        if expr.operator_token.kind() == Kind::GreaterThanToken
            && is_zero(sonar::unparen(expr.right()))
            && is_array_index_of_call(ctx, sonar::unparen(expr.left))
        {
            ctx.report_node(node, build_consider_includes_message());
        }
    }
}

fn is_zero(node: P<Node>) -> bool {
    node.kind() == Kind::NumericLiteral && jsnum::from_string(node.text()).0 == 0.0
}

fn is_array_index_of_call(ctx: &mut RuleContext<'_>, node: P<Node>) -> bool {
    if node.kind() != Kind::CallExpression
        || sonar::has_chain_expression_parent(node)
        || node.expression().is_some_and(|e| e.kind() == Kind::ImportKeyword)
    {
        return false;
    }
    let Some(c) = sonar::callee(node) else {
        return false;
    };
    node.arguments().len() == 1
        && sonar::is_member_expression(c)
        && !sonar::has_chain_expression_parent(c)
        && sonar::is_identifier(sonar::member_property(c), &["indexOf"])
        && sonar::member_object(c).is_some_and(|obj| sonar::is_array(ctx, obj))
}
