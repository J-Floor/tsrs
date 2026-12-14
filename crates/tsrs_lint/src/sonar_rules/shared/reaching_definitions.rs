//! Reaching-definitions helper ported from `internal/sonar/reaching_definitions.go`.

use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use crate::rule::RuleContext;

use super::scope::{ScopeId, VariableId, get_scope_manager};

/// Looks up `identifier` in `scope_id`, then only in `scope.upper` (not the whole chain),
/// matching `getVariableFromIdentifier(identifier, scope)`.
pub fn get_variable_from_identifier(
    ctx: &mut RuleContext<'_>,
    identifier: P<Node>,
    scope_id: ScopeId,
) -> Option<VariableId> {
    if identifier.kind() != Kind::Identifier {
        return None;
    }
    let name = identifier.text();
    let sm_rc = get_scope_manager(ctx);
    let mut sm = sm_rc.borrow_mut();
    let var = sm.find_variable(scope_id, name, ctx.checker);
    if var.is_some() {
        return var;
    }
    let upper = sm.scope(scope_id).upper?;
    sm.find_variable(upper, name, ctx.checker)
}
