//! Port of `internal/sonar/equivalence/conditions.go`.

use tsrs_ast::{Kind, Node};
use tsrs_core::P;

/// Collects the statements of an `if - else if - else` chain, and whether the chain ends with an `else`.
pub fn collect_if_branches(node: P<Node>) -> (Vec<P<Node>>, bool) {
    let if_stmt = node.as_if_statement();
    let mut branches = vec![if_stmt.then_statement];
    let mut statement = if_stmt.else_statement;
    let mut ends_with_else = false;

    while let Some(stmt) = statement {
        if stmt.kind() == Kind::IfStatement {
            let nested = stmt.as_if_statement();
            branches.push(nested.then_statement);
            statement = nested.else_statement;
        } else {
            branches.push(stmt);
            ends_with_else = true;
            break;
        }
    }

    (branches, ends_with_else)
}

/// Collects the statement list of every `case` and `default` clause (without its trailing `break`),
/// skipping clauses without statements, except the last one.
pub fn collect_switch_branches(node: P<Node>) -> (Vec<Vec<P<Node>>>, bool) {
    let mut branches = Vec::new();
    let mut ends_with_default = false;
    let cases = node.as_switch_statement().case_block.as_case_block().clauses.nodes();
    let last_idx = cases.len().saturating_sub(1);

    for (index, &clause) in cases.iter().enumerate() {
        if clause.kind() == Kind::DefaultClause {
            ends_with_default = true;
        }
        let consequent = clause.statements();
        let is_last = index == last_idx;
        if is_last || !consequent.is_empty() {
            branches.push(take_without_break(consequent).to_vec());
        }
    }

    (branches, ends_with_default)
}

/// Excludes the trailing `break` statement from the list.
pub fn take_without_break(nodes: &[P<Node>]) -> &[P<Node>] {
    if let Some(&last) = nodes.last()
        && last.kind() == Kind::BreakStatement
    {
        return &nodes[..nodes.len() - 1];
    }
    nodes
}
