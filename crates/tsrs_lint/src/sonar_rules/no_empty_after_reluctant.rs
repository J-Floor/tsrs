//! Port of `SonarJS` rule `no-empty-after-reluctant` (S6019) from
//! `internal/rules/no_empty_after_reluctant`.

use tsrs_ast::Node;
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};
use crate::sonar_rules::shared::regex::{
    self, AssertionKind, NodeId, RegExpVisitor, RegexAst, RegexNodeKind, RegexRuleContext,
};

pub struct NoEmptyAfterReluctant;

impl Rule for NoEmptyAfterReluctant {
    fn listens_to(&self, listener: Listener) -> bool {
        regex::regexp_rule_listens_to(listener)
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        regex::dispatch_regexp_rule(listener, node, ctx, |target, regex_ast, ctx| {
            let mut re_ctx = RegexRuleContext { ctx, node: target, regex_ast };
            let mut visitor = NoEmptyAfterReluctantVisitor { re_ctx: &mut re_ctx };
            regex::visit_regexp_ast(regex_ast, regex_ast.root, &mut visitor);
        });
    }
}

struct NoEmptyAfterReluctantVisitor<'a, 'b, 'c> {
    re_ctx: &'a mut RegexRuleContext<'b, 'c>,
}

impl NoEmptyAfterReluctantVisitor<'_, '_, '_> {
    fn report_quantifier(&mut self, quantifier: NodeId, min: f64) {
        #[expect(clippy::float_cmp, reason = "exact integer check matching Go quantifier.Min == 1")]
        let ending = if min == 1.0 { "" } else { "s" };
        let min_str = format_float_fixed(min);
        let message = format!(
            "Fix this reluctant quantifier that will only ever match {min_str} repetition{ending}."
        );
        self.re_ctx.report_regexp_node(
            RuleMessage {
                id: "fixReluctantQuantifier".into(),
                description: message,
                help: String::new(),
            },
            quantifier,
            None,
            [0, 0],
            &[],
        );
    }

    fn check_elements(&mut self, ast: &RegexAst, elements: &[NodeId]) {
        let Some(&last_element) = elements.last() else {
            return;
        };
        if let RegexNodeKind::Quantifier { min, greedy: false, .. } = *ast.kind(last_element) {
            self.report_quantifier(last_element, min);
            return;
        }
        if elements.len() == 1 {
            return;
        }
        let last_but_one = elements[elements.len() - 2];
        if let RegexNodeKind::Quantifier { min, greedy: false, .. } = *ast.kind(last_but_one) {
            match *ast.kind(last_element) {
                RegexNodeKind::Assertion { kind: AssertionKind::End, .. } => {
                    self.re_ctx.report_regexp_node(
                        RuleMessage {
                            id: "removeReluctance".into(),
                            description:
                                "Remove the '?' from this unnecessarily reluctant quantifier."
                                    .into(),
                            help: String::new(),
                        },
                        last_but_one,
                        None,
                        [0, 0],
                        &[],
                    );
                }
                RegexNodeKind::Quantifier { min: 0.0, .. } => {
                    self.report_quantifier(last_but_one, min);
                }
                _ => {}
            }
        }
    }
}

impl RegExpVisitor for NoEmptyAfterReluctantVisitor<'_, '_, '_> {
    fn on_regexp_literal_enter(&mut self, ast: &RegexAst, _id: NodeId) {
        if let Some(alternatives) = ast.alternatives(ast.pattern) {
            for &alt in alternatives {
                self.check_elements(ast, ast.alternative_elements(alt));
            }
        }
    }
}

/// Mirrors Go `strconv.FormatFloat(min, 'f', -1, 64)` for non-negative quantifier bounds.
fn format_float_fixed(v: f64) -> String {
    if v.is_infinite() {
        return "+Inf".to_owned();
    }
    if v.fract() == 0.0 && v.abs() < 1e20 {
        format!("{v:.0}")
    } else {
        format!("{v}")
    }
}
