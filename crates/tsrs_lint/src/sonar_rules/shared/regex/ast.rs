//! AST predicates for `RegExp` constructors and string regex calls,
//! ported from `internal/sonar/regex/ast.go`.

use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use crate::rule::RuleContext;
use crate::sonar_rules::shared as sonar;

/// `RegExp(...)`, `new RegExp(...)`, or `new globalThis.RegExp(...)` with at least one argument.
pub fn is_regexp_constructor(node: P<Node>) -> bool {
    let is_direct = matches!(node.kind(), Kind::CallExpression | Kind::NewExpression)
        && sonar::callee(node)
            .is_some_and(|c| c.kind() == Kind::Identifier && c.text() == "RegExp")
        && !node.arguments().is_empty();
    is_direct || is_regexp_with_global_this(node)
}

/// `str.replace(...)` or `str.replaceAll(...)` with > 1 argument where receiver is a string.
pub fn is_string_replace_call(call: P<Node>, ctx: &mut RuleContext<'_>) -> bool {
    let Some(callee) = sonar::callee(call) else {
        return false;
    };
    sonar::is_member_expression(callee)
        && !sonar::has_chain_expression_parent(callee)
        && sonar::member_property(callee).is_some_and(|p| {
            p.kind() == Kind::Identifier && matches!(p.text(), "replace" | "replaceAll")
        })
        && !sonar::is_computed_member(callee)
        && call.arguments().len() > 1
        && sonar::member_object(callee).is_some_and(|obj| sonar::is_string(ctx, obj))
}

/// `str.match(pat)`, `str.matchAll(pat)`, or `str.search(pat)` where both receiver and arg 0 are strings.
pub fn is_string_regex_method_call(call: P<Node>, ctx: &mut RuleContext<'_>) -> bool {
    let Some(callee) = sonar::callee(call) else {
        return false;
    };
    sonar::is_member_expression(callee)
        && !sonar::has_chain_expression_parent(callee)
        && sonar::member_property(callee).is_some_and(|p| {
            p.kind() == Kind::Identifier && matches!(p.text(), "match" | "matchAll" | "search")
        })
        && !sonar::is_computed_member(callee)
        && !call.arguments().is_empty()
        && sonar::member_object(callee).is_some_and(|obj| sonar::is_string(ctx, obj))
        && sonar::is_string(ctx, sonar::unparen(call.arguments()[0]))
}

fn is_regexp_with_global_this(node: P<Node>) -> bool {
    if node.kind() != Kind::NewExpression {
        return false;
    }
    let Some(callee) = sonar::callee(node) else {
        return false;
    };
    sonar::is_member_expression(callee)
        && !sonar::has_chain_expression_parent(callee)
        && sonar::is_identifier(sonar::member_object(callee), &["globalThis"])
        && sonar::is_identifier(sonar::member_property(callee), &["RegExp"])
        && !node.arguments().is_empty()
}
