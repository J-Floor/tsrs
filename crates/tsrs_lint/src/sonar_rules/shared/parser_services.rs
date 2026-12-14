//! Parser services guard ported from `internal/sonar/parser_services.go`.

use crate::rule::RuleContext;

/// Always true in `tsrs_lint` (every `RuleContext` carries `program` and `checker`).
/// Kept so ported Sonar rules keep identical control flow to Go / TS.
pub fn is_required_parser_services(_ctx: &RuleContext<'_>) -> bool {
    true
}
