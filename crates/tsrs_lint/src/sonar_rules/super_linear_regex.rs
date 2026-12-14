//! Port of `SonarJS` rule `super-linear-regex` (S8786) from `internal/rules/super_linear_regex`.

use tsrs_ast::Node;
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};
use crate::sonar_rules::shared::regex::{
    self, NodeId, RegExpVisitor, RegexAst, RegexRuleContext,
};
use crate::sonar_rules::shared::scslre::{self, AnalysisOptions};

const MESSAGE: &str = "Simplify this regular expression to reduce its runtime, as it has super-linear performance due to backtracking.";

pub struct SuperLinearRegex;

impl Rule for SuperLinearRegex {
    fn listens_to(&self, listener: Listener) -> bool {
        regex::regexp_rule_listens_to(listener)
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        regex::dispatch_regexp_rule(listener, node, ctx, |target, regex_ast, ctx| {
            let mut re_ctx = RegexRuleContext { ctx, node: target, regex_ast };
            let mut visitor = SuperLinearRegexVisitor { re_ctx: &mut re_ctx };
            regex::visit_regexp_ast(regex_ast, regex_ast.root, &mut visitor);
        });
    }
}

struct SuperLinearRegexVisitor<'a, 'b, 'c> {
    re_ctx: &'a mut RegexRuleContext<'b, 'c>,
}

impl RegExpVisitor for SuperLinearRegexVisitor<'_, '_, '_> {
    fn on_regexp_literal_enter(&mut self, ast: &RegexAst, _id: NodeId) {
        let Ok(result) = scslre::analyse(ast, AnalysisOptions::default()) else {
            return;
        };
        let mut has_exponential = false;
        let mut has_non_exponential = false;
        for r in &result.reports {
            if r.exponential {
                has_exponential = true;
            } else {
                has_non_exponential = true;
            }
        }
        if has_non_exponential && !has_exponential {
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
