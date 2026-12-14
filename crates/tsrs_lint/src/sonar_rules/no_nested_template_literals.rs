//! Port of `SonarJS` rule `no-nested-template-literals` (S4624) from `internal/rules/no_nested_template_literals`.

use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};
use crate::sonar_rules::shared as sonar;

fn build_nested_template_literals_message() -> RuleMessage {
    RuleMessage {
        id: "nestedTemplateLiterals".into(),
        description: "Refactor this code to not use nested template literals.".into(),
        help: String::new(),
    }
}

#[derive(Default)]
pub struct NoNestedTemplateLiterals;

impl Rule for NoNestedTemplateLiterals {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(
            listener,
            Listener::Enter(Kind::NoSubstitutionTemplateLiteral | Kind::TemplateExpression)
        )
    }

    fn visit(&mut self, _listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        if sonar::find_first_matching_ancestor(node, sonar::is_template_literal).is_some()
            && sonar::is_on_enclosing_template_delimiter_line(node)
        {
            ctx.report_node(node, build_nested_template_literals_message());
        }
    }
}
