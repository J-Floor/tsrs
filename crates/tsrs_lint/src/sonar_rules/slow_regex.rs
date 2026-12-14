//! Port of `SonarJS` rule `slow-regex` (S5852) from `internal/rules/slow_regex`.

use tsrs_ast::Node;
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};
use crate::sonar_rules::shared::regex::{
    self, NodeId, RegExpVisitor, RegexAst, RegexRuleContext,
};
use crate::sonar_rules::shared::scslre::{self, AnalysisOptions};

const MESSAGE: &str = "Fix this regular expression that is vulnerable to exponential backtracking, as it can lead to denial of service.";

pub struct SlowRegex;

impl Rule for SlowRegex {
    fn listens_to(&self, listener: Listener) -> bool {
        regex::regexp_rule_listens_to(listener)
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        regex::dispatch_regexp_rule(listener, node, ctx, |target, regex_ast, ctx| {
            let mut re_ctx = RegexRuleContext { ctx, node: target, regex_ast };
            let mut visitor = SlowRegexVisitor { re_ctx: &mut re_ctx };
            regex::visit_regexp_ast(regex_ast, regex_ast.root, &mut visitor);
        });
    }
}

struct SlowRegexVisitor<'a, 'b, 'c> {
    re_ctx: &'a mut RegexRuleContext<'b, 'c>,
}

impl RegExpVisitor for SlowRegexVisitor<'_, '_, '_> {
    fn on_regexp_literal_enter(&mut self, ast: &RegexAst, _id: NodeId) {
        let Ok(result) = scslre::analyse(ast, AnalysisOptions::default()) else {
            return;
        };
        if result.reports.iter().any(|r| r.exponential) {
            self.re_ctx.ctx.report_node(
                self.re_ctx.node,
                RuleMessage {
                    id: "message".into(),
                    description: MESSAGE.into(),
                    help: String::new(),
                },
            );
        }
    }
}
