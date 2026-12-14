//! Port of `J-Floor/tsgolint`'s `internal/rules/estree_shape/estree_shape.go`.
//!
//! Answers the questions J-OS's `ESLint` selectors ask of the `ESTree` tree on tsrs's AST.
//! `ESTree` drops parentheses, has no `ParenthesizedExpression` node, and wraps a whole optional
//! chain in one `ChainExpression`, so these helpers read the tree the way `ESTree` does.

use tsrs_ast::{Kind, Node, NodeFlags};
use tsrs_core::P;

/// Skips parentheses, which `ESTree` does not have.
pub fn unparen(mut node: P<Node>) -> P<Node> {
    while node.kind() == Kind::ParenthesizedExpression {
        node = node.as_parenthesized_expression().expression();
    }
    node
}

/// Reports whether `node` is an `ESTree` `LogicalExpression`: a binary `&&`, `||`, or `??`.
/// The assignment forms are `AssignmentExpression`s there.
pub fn is_logical(node: P<Node>) -> bool {
    if node.kind() != Kind::BinaryExpression {
        return false;
    }
    matches!(
        node.as_binary_expression().operator_token.kind(),
        Kind::AmpersandAmpersandToken | Kind::BarBarToken | Kind::QuestionQuestionToken
    )
}

/// Reports whether a member or call sits in an optional chain.
/// `ESTree` wraps the chain's outermost node in a `ChainExpression`, which is neither a
/// `MemberExpression` nor a `CallExpression`.
pub fn is_optional_chain_link(node: P<Node>) -> bool {
    node.flags().contains(NodeFlags::OptionalChain)
}

/// Reports whether `node` is an `Identifier` with the given text.
pub fn is_identifier_named(node: Option<P<Node>>, name: &str) -> bool {
    node.is_some_and(|n| n.kind() == Kind::Identifier && n.text() == name)
}

/// The `property.name` an `ESTree` `MemberExpression` carries: the name of a dot access
/// (a private `#x` gives `x`), or the identifier between the brackets of a computed access.
/// Other computed keys have no name.
pub fn member_property_name(node: P<Node>) -> Option<&'static str> {
    match node.kind() {
        Kind::PropertyAccessExpression => {
            let name = node.as_property_access_expression().name();
            match name.kind() {
                Kind::Identifier => Some(name.text()),
                Kind::PrivateIdentifier => name.text().strip_prefix('#'),
                _ => None,
            }
        }
        Kind::ElementAccessExpression => {
            let arg = unparen(node.as_element_access_expression().argument_expression);
            (arg.kind() == Kind::Identifier).then(|| arg.text())
        }
        _ => None,
    }
}

/// The `object` of an `ESTree` `MemberExpression`, parentheses skipped.
pub fn member_object(node: P<Node>) -> Option<P<Node>> {
    match node.kind() {
        Kind::PropertyAccessExpression => {
            Some(unparen(node.as_property_access_expression().expression))
        }
        Kind::ElementAccessExpression => {
            Some(unparen(node.as_element_access_expression().expression))
        }
        _ => None,
    }
}
