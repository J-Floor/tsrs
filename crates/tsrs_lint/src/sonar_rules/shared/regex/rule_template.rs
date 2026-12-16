//! `RegExp` rule template helpers, ported from `internal/sonar/regex/rule_template.go`.

use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use crate::protocol::{Fix, RuleMessage, Suggestion};
use crate::rule::{Listener, RuleContext};
use crate::sonar_rules::shared as sonar;

use super::ast::is_string_regex_method_call;
use super::ast_full::{NodeId, RegexAst};
use super::extract::get_parsed_regex;
use super::location::get_regexp_location;

/// Context for reporting diagnostics on nodes inside a parsed regular expression.
pub struct RegexRuleContext<'a, 'b> {
    pub ctx: &'a mut RuleContext<'b>,
    /// The JS AST node holding the regex (literal or pattern argument).
    pub node: P<Node>,
    pub regex_ast: &'a RegexAst,
}

impl RegexRuleContext<'_, '_> {
    pub fn report_regexp_node(
        &mut self,
        message: RuleMessage,
        regexp_node: NodeId,
        override_node: Option<P<Node>>,
        offset: [isize; 2],
        secondary_locations: &[sonar::IssueLocation],
    ) {
        let target = override_node.unwrap_or(self.node);
        if let Some(loc) =
            get_regexp_location(target, self.regex_ast, regexp_node, self.ctx, offset)
        {
            sonar::report_range(self.ctx, loc, message, secondary_locations);
        }
    }

    pub fn report_regexp_node_with_fixes(
        &mut self,
        message: RuleMessage,
        regexp_node: NodeId,
        override_node: Option<P<Node>>,
        offset: [isize; 2],
        secondary_locations: &[sonar::IssueLocation],
        fixes: impl FnOnce() -> Vec<Fix>,
    ) {
        let target = override_node.unwrap_or(self.node);
        if let Some(loc) =
            get_regexp_location(target, self.regex_ast, regexp_node, self.ctx, offset)
        {
            sonar::report_range_with_fixes(self.ctx, loc, message, secondary_locations, fixes);
        }
    }

    pub fn report_regexp_node_with_suggestions(
        &mut self,
        message: RuleMessage,
        regexp_node: NodeId,
        override_node: Option<P<Node>>,
        offset: [isize; 2],
        secondary_locations: &[sonar::IssueLocation],
        suggestions: impl FnOnce() -> Vec<Suggestion>,
    ) {
        let target = override_node.unwrap_or(self.node);
        if let Some(loc) =
            get_regexp_location(target, self.regex_ast, regexp_node, self.ctx, offset)
        {
            sonar::report_range_with_suggestions(
                self.ctx,
                loc,
                message,
                secondary_locations,
                suggestions,
            );
        }
    }
}

/// Standard `listens_to` implementation for `createRegExpRule`-based rules.
pub fn regexp_rule_listens_to(listener: Listener) -> bool {
    matches!(
        listener,
        Listener::Enter(
            Kind::RegularExpressionLiteral | Kind::NewExpression | Kind::CallExpression
        )
    )
}

/// Standard `visit` dispatcher for `createRegExpRule`-based rules.
/// Invokes `on_regex(target_node, &regex_ast, ctx)` whenever a valid regular expression is found.
pub fn dispatch_regexp_rule(
    listener: Listener,
    node: P<Node>,
    ctx: &mut RuleContext<'_>,
    on_regex: impl FnOnce(P<Node>, &RegexAst, &mut RuleContext<'_>),
) {
    match listener {
        Listener::Enter(Kind::RegularExpressionLiteral) => {
            if !sonar::is_regex_literal(node) {
                return;
            }
            if let Some(regex_ast) = get_parsed_regex(node, ctx) {
                on_regex(node, &regex_ast, ctx);
            }
        }
        Listener::Enter(Kind::NewExpression | Kind::CallExpression) => {
            if node.kind() == Kind::CallExpression
                && node.expression().is_some_and(|e| e.kind() == Kind::ImportKeyword)
            {
                return;
            }
            let mut parsed = get_parsed_regex(node, ctx);
            let args = node.arguments();
            if parsed.is_none()
                && sonar::is_required_parser_services(ctx)
                && is_string_regex_method_call(node, ctx)
            {
                parsed = get_parsed_regex(args[0], ctx);
            }
            if let Some(regex_ast) = parsed
                && let Some(&first_arg) = args.first()
            {
                on_regex(sonar::unparen(first_arg), &regex_ast, ctx);
            }
        }
        _ => {}
    }
}
