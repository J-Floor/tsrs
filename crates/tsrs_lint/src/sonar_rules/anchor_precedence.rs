//! Port of `SonarJS` rule `anchor-precedence` (S5850) from `internal/rules/anchor_precedence`.

use tsrs_ast::Node;
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};
use crate::sonar_rules::shared::regex::{
    self, AssertionKind, NodeId, RegExpVisitor, RegexAst, RegexNodeKind, RegexRuleContext,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Position {
    Beginning,
    End,
}

pub struct AnchorPrecedence;

impl Rule for AnchorPrecedence {
    fn listens_to(&self, listener: Listener) -> bool {
        regex::regexp_rule_listens_to(listener)
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        regex::dispatch_regexp_rule(listener, node, ctx, |target, regex_ast, ctx| {
            let mut re_ctx = RegexRuleContext { ctx, node: target, regex_ast };
            let mut visitor = AnchorPrecedenceVisitor { re_ctx: &mut re_ctx };
            regex::visit_regexp_ast(regex_ast, regex_ast.root, &mut visitor);
        });
    }
}

struct AnchorPrecedenceVisitor<'a, 'b, 'c> {
    re_ctx: &'a mut RegexRuleContext<'b, 'c>,
}

impl RegExpVisitor for AnchorPrecedenceVisitor<'_, '_, '_> {
    fn on_pattern_enter(&mut self, ast: &RegexAst, id: NodeId) {
        let Some(alternatives) = ast.alternatives(id) else {
            return;
        };
        if alternatives.len() < 2 {
            return;
        }
        if alternatives.len() == 2
            && is_anchored(ast, alternatives[0], Position::Beginning)
            && is_anchored(ast, alternatives[1], Position::End)
        {
            return;
        }
        if (anchored_at(ast, alternatives, Position::Beginning)
            || anchored_at(ast, alternatives, Position::End))
            && not_anchored_elsewhere(ast, alternatives)
        {
            self.re_ctx.report_regexp_node(
                RuleMessage {
                    id: "message".into(),
                    description: "Group parts of the regex together to make the intended operator precedence explicit.".into(),
                    help: String::new(),
                },
                id,
                None,
                [0, 0],
                &[],
            );
        }
    }
}

fn anchored_at(ast: &RegexAst, alternatives: &[NodeId], pos: Position) -> bool {
    let idx = if pos == Position::Beginning { 0 } else { alternatives.len() - 1 };
    is_anchored(ast, alternatives[idx], pos)
}

fn not_anchored_elsewhere(ast: &RegexAst, alternatives: &[NodeId]) -> bool {
    if is_anchored(ast, alternatives[0], Position::End)
        || is_anchored(ast, alternatives[alternatives.len() - 1], Position::Beginning)
    {
        return false;
    }
    for &alt in &alternatives[1..alternatives.len() - 1] {
        if is_anchored(ast, alt, Position::Beginning) || is_anchored(ast, alt, Position::End) {
            return false;
        }
    }
    true
}

fn is_anchored(ast: &RegexAst, alternative: NodeId, pos: Position) -> bool {
    let elements = ast.alternative_elements(alternative);
    if elements.is_empty() {
        return false;
    }
    let idx = if pos == Position::Beginning { 0 } else { elements.len() - 1 };
    is_anchor(ast, elements[idx])
}

fn is_anchor(ast: &RegexAst, element: NodeId) -> bool {
    matches!(
        ast.kind(element),
        RegexNodeKind::Assertion { kind: AssertionKind::Start | AssertionKind::End, .. }
    )
}
