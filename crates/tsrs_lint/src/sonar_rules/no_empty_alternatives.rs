//! Port of `SonarJS` rule `no-empty-alternatives` (S6323) from
//! `internal/rules/no_empty_alternatives`.

use tsrs_ast::Node;
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};
use crate::sonar_rules::shared::regex::{
    self, NodeId, RegExpVisitor, RegexAst, RegexNodeKind, RegexRuleContext,
};

pub struct NoEmptyAlternatives;

impl Rule for NoEmptyAlternatives {
    fn listens_to(&self, listener: Listener) -> bool {
        regex::regexp_rule_listens_to(listener)
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        regex::dispatch_regexp_rule(listener, node, ctx, |target, regex_ast, ctx| {
            let mut re_ctx = RegexRuleContext { ctx, node: target, regex_ast };
            let mut visitor = NoEmptyAlternativesVisitor { re_ctx: &mut re_ctx };
            regex::visit_regexp_ast(regex_ast, regex_ast.root, &mut visitor);
        });
    }
}

struct NoEmptyAlternativesVisitor<'a, 'b, 'c> {
    re_ctx: &'a mut RegexRuleContext<'b, 'c>,
}

impl NoEmptyAlternativesVisitor<'_, '_, '_> {
    fn check_alternation(&mut self, ast: &RegexAst, alternation: NodeId) {
        let Some(alts) = ast.alternatives(alternation) else {
            return;
        };
        if alts.len() <= 1 {
            return;
        }
        for (i, &alt) in alts.iter().enumerate() {
            if ast.alternative_elements(alt).is_empty() && !is_last_empty_in_group(ast, alt) {
                let offset = if i == alts.len() - 1 { [-1, 0] } else { [0, 1] };
                self.re_ctx.report_regexp_node(
                    RuleMessage {
                        id: "message".into(),
                        description: "Remove this empty alternative.".into(),
                        help: String::new(),
                    },
                    alt,
                    None,
                    offset,
                    &[],
                );
            }
        }
    }
}

impl RegExpVisitor for NoEmptyAlternativesVisitor<'_, '_, '_> {
    fn on_pattern_enter(&mut self, ast: &RegexAst, id: NodeId) {
        self.check_alternation(ast, id);
    }

    fn on_group_enter(&mut self, ast: &RegexAst, id: NodeId) {
        self.check_alternation(ast, id);
    }

    fn on_capturing_group_enter(&mut self, ast: &RegexAst, id: NodeId) {
        self.check_alternation(ast, id);
    }
}

fn is_last_empty_in_group(ast: &RegexAst, alt: NodeId) -> bool {
    let Some(parent) = ast.parent(alt) else {
        return false;
    };
    match ast.kind(parent) {
        RegexNodeKind::Group { alternatives, .. }
        | RegexNodeKind::CapturingGroup { alternatives, .. } => {
            alternatives.last() == Some(&alt)
                && ast
                    .parent(parent)
                    .is_some_and(|gp| !matches!(ast.kind(gp), RegexNodeKind::Quantifier { .. }))
        }
        _ => false,
    }
}
