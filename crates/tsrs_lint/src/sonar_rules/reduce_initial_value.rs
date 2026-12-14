//! Port of `SonarJS` rule `reduce-initial-value` (S6959) from `internal/rules/reduce_initial_value`.

use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};
use crate::sonar_rules::shared as sonar;

fn build_message() -> RuleMessage {
    RuleMessage {
        id: "message".into(),
        description: r#"Add an initial value to this "reduce()" call."#.into(),
        help: String::new(),
    }
}

fn is_array_expr(ctx: &mut RuleContext<'_>, node: P<Node>) -> bool {
    if sonar::is_required_parser_services(ctx) {
        sonar::is_array(ctx, node)
    } else {
        sonar::is_array_expression(sonar::get_unique_write_usage_or_node(ctx, node, false))
    }
}

#[derive(Default)]
pub struct ReduceInitialValue;

impl Rule for ReduceInitialValue {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(listener, Listener::Enter(Kind::CallExpression))
    }

    fn visit(&mut self, _listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        let Some(c) = sonar::callee(node) else {
            return;
        };
        if sonar::is_calling_method(node, 1, &["reduce"])
            && let Some(obj) = sonar::member_object(c)
            && is_array_expr(ctx, obj)
            && let Some(prop) = sonar::member_property(c)
        {
            ctx.report_node(prop, build_message());
        }
    }
}
