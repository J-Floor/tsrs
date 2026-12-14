//! Port of `SonarJS` rule `empty-string-repetition` (S5842) from
//! `internal/rules/empty_string_repetition`.

use tsrs_ast::Node;
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};
use crate::sonar_rules::shared::regex::{
    self, NodeId, RegExpVisitor, RegexAst, RegexNodeKind, RegexRuleContext,
};

pub struct EmptyStringRepetition;

impl Rule for EmptyStringRepetition {
    fn listens_to(&self, listener: Listener) -> bool {
        regex::regexp_rule_listens_to(listener)
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        regex::dispatch_regexp_rule(listener, node, ctx, |target, regex_ast, ctx| {
            let mut re_ctx = RegexRuleContext { ctx, node: target, regex_ast };
            let mut visitor = EmptyStringRepetitionVisitor { re_ctx: &mut re_ctx };
            regex::visit_regexp_ast(regex_ast, regex_ast.root, &mut visitor);
        });
    }
}

struct EmptyStringRepetitionVisitor<'a, 'b, 'c> {
    re_ctx: &'a mut RegexRuleContext<'b, 'c>,
}

impl RegExpVisitor for EmptyStringRepetitionVisitor<'_, '_, '_> {
    fn on_quantifier_enter(&mut self, ast: &RegexAst, id: NodeId) {
        let RegexNodeKind::Quantifier { element, .. } = *ast.kind(id) else {
            return;
        };
        if match_empty_string(ast, element) {
            self.re_ctx.report_regexp_node(
                RuleMessage {
                    id: "message".into(),
                    description: "Rework this part of the regex to not match the empty string."
                        .into(),
                    help: String::new(),
                },
                element,
                Some(self.re_ctx.node),
                [0, 0],
                &[],
            );
        }
    }
}

fn match_empty_string(ast: &RegexAst, node: NodeId) -> bool {
    match ast.kind(node) {
        RegexNodeKind::Alternative { elements } => {
            elements.iter().all(|&e| match_empty_string(ast, e))
        }
        RegexNodeKind::Assertion { .. } => true,
        RegexNodeKind::CapturingGroup { alternatives, .. }
        | RegexNodeKind::Group { alternatives, .. }
        | RegexNodeKind::Pattern { alternatives } => {
            alternatives.iter().any(|&a| match_empty_string(ast, a))
        }
        RegexNodeKind::Quantifier { min, .. } => *min == 0.0,
        _ => false,
    }
}
