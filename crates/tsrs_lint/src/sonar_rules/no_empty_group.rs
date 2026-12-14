//! Port of `SonarJS` rule `no-empty-group` (S6331) from `internal/rules/no_empty_group`.

use tsrs_ast::Node;
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};
use crate::sonar_rules::shared::regex::{
    self, NodeId, RegExpVisitor, RegexAst, RegexRuleContext,
};

pub struct NoEmptyGroup;

impl Rule for NoEmptyGroup {
    fn listens_to(&self, listener: Listener) -> bool {
        regex::regexp_rule_listens_to(listener)
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        regex::dispatch_regexp_rule(listener, node, ctx, |target, regex_ast, ctx| {
            let mut re_ctx = RegexRuleContext { ctx, node: target, regex_ast };
            let mut visitor = NoEmptyGroupVisitor { re_ctx: &mut re_ctx };
            regex::visit_regexp_ast(regex_ast, regex_ast.root, &mut visitor);
        });
    }
}

struct NoEmptyGroupVisitor<'a, 'b, 'c> {
    re_ctx: &'a mut RegexRuleContext<'b, 'c>,
}

impl NoEmptyGroupVisitor<'_, '_, '_> {
    fn check_empty_group(&mut self, ast: &RegexAst, group: NodeId) {
        let Some(alternatives) = ast.alternatives(group) else {
            return;
        };
        if alternatives.iter().all(|&alt| ast.alternative_elements(alt).is_empty()) {
            self.re_ctx.report_regexp_node(
                RuleMessage {
                    id: "message".into(),
                    description: "Remove this empty group.".into(),
                    help: String::new(),
                },
                group,
                None,
                [0, 0],
                &[],
            );
        }
    }
}

impl RegExpVisitor for NoEmptyGroupVisitor<'_, '_, '_> {
    fn on_group_enter(&mut self, ast: &RegexAst, id: NodeId) {
        self.check_empty_group(ast, id);
    }

    fn on_capturing_group_enter(&mut self, ast: &RegexAst, id: NodeId) {
        self.check_empty_group(ast, id);
    }
}
