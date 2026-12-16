//! Ancestor and child traversal helpers ported from `internal/sonar/ancestor.go`.

use tsrs_ast::{self as ast, Kind, Node};
use tsrs_core::P;

use super::ast::is_function_like_boundary;
use super::estree::estree_parent;

/// Walks `ESTree` ancestors of `node` up to the enclosing function-like boundary (included)
/// and returns the first ancestor satisfying `predicate`.
pub fn find_first_matching_local_ancestor(
    node: P<Node>,
    mut predicate: impl FnMut(P<Node>) -> bool,
) -> Option<P<Node>> {
    local_ancestors_chain(node).into_iter().find(|&ancestor| predicate(ancestor))
}

/// Walks `ESTree` ancestors of `node` up to the root and returns the first ancestor
/// satisfying `predicate`.
pub fn find_first_matching_ancestor(
    node: P<Node>,
    mut predicate: impl FnMut(P<Node>) -> bool,
) -> Option<P<Node>> {
    ancestors_chain(node, &[]).into_iter().find(|&ancestor| predicate(ancestor))
}

fn local_ancestors_chain(node: P<Node>) -> Vec<P<Node>> {
    ancestors_chain_until(node, is_function_like_boundary)
}

/// Ancestors of `node` (parentheses skipped), stopping at (and including) the first ancestor
/// whose kind is in `boundary_kinds`, or up to the root when empty.
pub fn ancestors_chain(node: P<Node>, boundary_kinds: &[Kind]) -> Vec<P<Node>> {
    ancestors_chain_until(node, |ancestor| boundary_kinds.contains(&ancestor.kind()))
}

fn ancestors_chain_until(
    node: P<Node>,
    mut is_boundary: impl FnMut(P<Node>) -> bool,
) -> Vec<P<Node>> {
    let mut chain = Vec::new();
    let mut current = estree_parent(node);
    while let Some(curr) = current {
        chain.push(curr);
        if is_boundary(curr) {
            break;
        }
        current = estree_parent(curr);
    }
    chain
}

/// Parent with parentheses skipped (`getParent(context, node)`).
pub fn get_parent(node: P<Node>) -> Option<P<Node>> {
    estree_parent(node)
}

/// Direct children of `node` in `for_each_child` order minus non-`ESTree` punctuation/keyword tokens.
pub fn children_of(node: P<Node>) -> Vec<P<Node>> {
    let mut children = Vec::new();
    node.for_each_child(&mut |child| {
        if !is_non_estree_child(child) {
            children.push(child);
        }
        false
    });
    children
}

fn is_non_estree_child(child: P<Node>) -> bool {
    let kind = child.kind();
    if kind == Kind::EndOfFile || ast::is_punctuation_kind(kind) {
        return true;
    }
    if ast::is_keyword_kind(kind) {
        if matches!(
            kind,
            Kind::ThisKeyword
                | Kind::SuperKeyword
                | Kind::TrueKeyword
                | Kind::FalseKeyword
                | Kind::NullKeyword
        ) {
            return false;
        }
        return !is_keyword_type_kind(kind);
    }
    false
}

fn is_keyword_type_kind(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::AnyKeyword
            | Kind::BigIntKeyword
            | Kind::BooleanKeyword
            | Kind::IntrinsicKeyword
            | Kind::NeverKeyword
            | Kind::NumberKeyword
            | Kind::ObjectKeyword
            | Kind::StringKeyword
            | Kind::SymbolKeyword
            | Kind::UndefinedKeyword
            | Kind::UnknownKeyword
            | Kind::VoidKeyword
    )
}

/// Reports whether `candidate` is a strict TS parent-chain ancestor of `node`.
pub fn is_ts_ancestor(candidate: P<Node>, node: P<Node>) -> bool {
    let mut current = node.parent();
    while let Some(curr) = current {
        if curr == candidate {
            return true;
        }
        current = curr.parent();
    }
    false
}
