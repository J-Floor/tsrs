//! `RegExp` constructor flags extraction, ported from `internal/sonar/regex/flags.go`.

use tsrs_ast::{Kind, Node, TokenFlags};
use tsrs_core::P;

use crate::rule::RuleContext;
use crate::sonar_rules::shared as sonar;

/// Extracts static flags from the 2nd argument of a `RegExp(...)` call/new expression.
/// Returns `None` if flags cannot be statically determined (TS `null`).
pub fn get_flags(
    call_expr: P<Node>,
    ctx: &mut RuleContext<'_>,
    has_context: bool,
) -> Option<String> {
    let args = call_expr.arguments();
    if args.len() < 2 {
        return Some(String::new());
    }

    let flags = sonar::unparen(args[1]);
    if let Some(static_flags) = get_static_flags_value(flags) {
        return Some(static_flags);
    }

    if flags.kind() == Kind::Identifier && has_context {
        let scope_id = sonar::get_scope(ctx, call_expr);
        let var_id = sonar::get_variable_from_identifier(ctx, flags, scope_id)?;
        let sm_rc = sonar::get_scope_manager(ctx);
        let sm = sm_rc.borrow();
        let ref_node = sonar::get_unique_write_reference(&sm, var_id)?;
        return get_static_flags_value(ref_node);
    }

    None
}

fn get_static_flags_value(flags: P<Node>) -> Option<String> {
    if sonar::is_string_literal(flags) {
        return Some(flags.text().to_owned());
    }
    if sonar::is_static_template_literal(flags)
        && !flags
            .as_no_substitution_template_literal()
            .template_flags()
            .intersects(TokenFlags::ContainsInvalidEscape)
    {
        return Some(flags.text().to_owned());
    }
    if sonar::is_simple_raw_string(flags) {
        return Some(sonar::get_simple_raw_string_value(flags));
    }
    None
}
