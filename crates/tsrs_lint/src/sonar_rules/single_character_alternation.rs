//! Port of `SonarJS` rule `single-character-alternation` (S6035) from
//! `internal/rules/single_character_alternation`.

use tsrs_ast::Node;
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};
use crate::sonar_rules::shared::regex::{
    self, NodeId, RegExpVisitor, RegexAst, RegexNodeKind, RegexRuleContext,
};

pub struct SingleCharacterAlternation;

impl Rule for SingleCharacterAlternation {
    fn listens_to(&self, listener: Listener) -> bool {
        regex::regexp_rule_listens_to(listener)
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        regex::dispatch_regexp_rule(listener, node, ctx, |target, regex_ast, ctx| {
            let mut re_ctx = RegexRuleContext { ctx, node: target, regex_ast };
            let mut visitor = SingleCharAltVisitor { re_ctx: &mut re_ctx };
            regex::visit_regexp_ast(regex_ast, regex_ast.root, &mut visitor);
        });
    }
}

struct SingleCharAltVisitor<'a, 'b, 'c> {
    re_ctx: &'a mut RegexRuleContext<'b, 'c>,
}

impl SingleCharAltVisitor<'_, '_, '_> {
    fn check_alternation(&mut self, ast: &RegexAst, alternation: NodeId) {
        let Some(alternatives) = ast.alternatives(alternation) else {
            return;
        };
        if alternatives.len() <= 1 {
            return;
        }
        let all_single_char = alternatives.iter().all(|&alt| {
            let elems = ast.alternative_elements(alt);
            elems.len() == 1 && matches!(ast.kind(elems[0]), RegexNodeKind::Character { .. })
        });
        if all_single_char {
            self.re_ctx.report_regexp_node(
                RuleMessage {
                    id: "message".into(),
                    description: "Replace this alternation with a character class.".into(),
                    help: String::new(),
                },
                alternation,
                None,
                [0, 0],
                &[],
            );
        }
    }
}

impl RegExpVisitor for SingleCharAltVisitor<'_, '_, '_> {
    fn on_pattern_enter(&mut self, ast: &RegexAst, id: NodeId) {
        self.check_alternation(ast, id);
    }

    fn on_group_enter(&mut self, ast: &RegexAst, id: NodeId) {
        self.check_alternation(ast, id);
    }

    fn on_capturing_group_enter(&mut self, ast: &RegexAst, id: NodeId) {
        self.check_alternation(ast, id);
    }

    fn on_assertion_enter(&mut self, ast: &RegexAst, id: NodeId) {
        if let RegexNodeKind::Assertion { kind, .. } = ast.kind(id)
            && kind.is_lookaround()
        {
            self.check_alternation(ast, id);
        }
    }
}
