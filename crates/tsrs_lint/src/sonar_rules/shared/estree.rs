//! `ESTree` view over the `tsrs_ast` AST, ported from `internal/sonar/estree.go`.

use tsrs_ast::{self as ast, Kind, Node, NodeFlags};
use tsrs_core::P;

/// Returns `node` with every enclosing `ParenthesizedExpression` removed.
pub fn unparen(node: P<Node>) -> P<Node> {
    ast::skip_parentheses(node)
}

/// Option-safe `unparen`.
pub fn unparen_opt(node: Option<P<Node>>) -> Option<P<Node>> {
    node.map(ast::skip_parentheses)
}

/// Returns `type_node` when `ESTree` has it as a type annotation, `None` otherwise
/// (skips reparsed `JSDoc` `@type` / `@param` types whose `NodeFlags::Reparsed` is set).
pub fn estree_type_annotation(type_node: Option<P<Node>>) -> Option<P<Node>> {
    type_node.filter(|node| !node.flags().intersects(NodeFlags::Reparsed))
}

/// Returns the `ESTree`-equivalent parent: the first ancestor that is not a `ParenthesizedExpression`.
pub fn estree_parent(node: P<Node>) -> Option<P<Node>> {
    let mut parent = node.parent();
    while let Some(p) = parent {
        if p.kind() != Kind::ParenthesizedExpression {
            return Some(p);
        }
        parent = p.parent();
    }
    None
}

/// Reports whether, in `ESTree`, `node` would be the direct child of a `ChainExpression`,
/// i.e. `node` is the outermost link of an optional chain (`a?.b.c` as a whole, `a?.()`).
pub fn has_chain_expression_parent(node: P<Node>) -> bool {
    if !ast::is_optional_chain(node) {
        return false;
    }
    if let Some(parent) = node.parent()
        && ast::is_optional_chain(parent)
        && parent.expression() == Some(node)
    {
        return false;
    }
    true
}

/// `ESTree` `CallExpression.callee` / `NewExpression.callee`.
pub fn callee(call: P<Node>) -> Option<P<Node>> {
    if !matches!(call.kind(), Kind::CallExpression | Kind::NewExpression) {
        return None;
    }
    call.expression().map(unparen)
}

/// `ESTree` `node.type === 'MemberExpression'`.
pub fn is_member_expression(node: P<Node>) -> bool {
    matches!(node.kind(), Kind::PropertyAccessExpression | Kind::ElementAccessExpression)
}

/// `ESTree` `MemberExpression.computed`.
pub fn is_computed_member(member: P<Node>) -> bool {
    member.kind() == Kind::ElementAccessExpression
}

/// `ESTree` `MemberExpression.object`.
pub fn member_object(member: P<Node>) -> Option<P<Node>> {
    if !is_member_expression(member) {
        return None;
    }
    member.expression().map(unparen)
}

/// `ESTree` `MemberExpression.property`: the name (`Identifier` or `PrivateIdentifier`)
/// of a `PropertyAccessExpression`, or the unparenthesised argument of an `ElementAccessExpression`.
pub fn member_property(member: P<Node>) -> Option<P<Node>> {
    match member.kind() {
        Kind::PropertyAccessExpression => member.name(),
        Kind::ElementAccessExpression => {
            Some(unparen(member.as_element_access_expression().argument_expression))
        }
        _ => None,
    }
}

/// `ESTree` `MemberExpression.optional` / `CallExpression.optional`.
pub fn is_optional(node: P<Node>) -> bool {
    match node.kind() {
        Kind::PropertyAccessExpression => {
            node.as_property_access_expression().question_dot_token().is_some()
        }
        Kind::ElementAccessExpression => {
            node.as_element_access_expression().question_dot_token().is_some()
        }
        Kind::CallExpression => node.as_call_expression().question_dot_token().is_some(),
        _ => false,
    }
}

/// `ESTree` `node.type === 'AssignmentExpression'` (`=`, compound, and logical assignment operators).
pub fn is_assignment_expression(node: P<Node>) -> bool {
    node.kind() == Kind::BinaryExpression
        && ast::is_assignment_operator(node.as_binary_expression().operator_token.kind())
}

/// `ESTree` `node.type === 'LogicalExpression'` (`&&`, `||`, `??`).
pub fn is_logical_expression(node: P<Node>) -> bool {
    node.kind() == Kind::BinaryExpression
        && matches!(
            node.as_binary_expression().operator_token.kind(),
            Kind::AmpersandAmpersandToken | Kind::BarBarToken | Kind::QuestionQuestionToken
        )
}

/// `ESTree` `node.type === 'SequenceExpression'` (comma operator).
pub fn is_sequence_expression(node: P<Node>) -> bool {
    node.kind() == Kind::BinaryExpression
        && node.as_binary_expression().operator_token.kind() == Kind::CommaToken
}

/// `ESTree` `node.type === 'BinaryExpression'`: a TS `BinaryExpression` that is neither logical,
/// assignment, nor comma.
pub fn is_estree_binary_expression(node: P<Node>) -> bool {
    node.kind() == Kind::BinaryExpression
        && !is_assignment_expression(node)
        && !is_logical_expression(node)
        && !is_sequence_expression(node)
}

/// `ESTree` `node.type === 'TemplateLiteral'`.
pub fn is_template_literal(node: P<Node>) -> bool {
    matches!(node.kind(), Kind::NoSubstitutionTemplateLiteral | Kind::TemplateExpression)
}

/// `ESTree` `VariableDeclarator.init` for a TS `VariableDeclaration` (parentheses skipped).
pub fn init(node: P<Node>) -> Option<P<Node>> {
    if node.kind() != Kind::VariableDeclaration {
        return None;
    }
    node.as_variable_declaration().initializer().map(unparen)
}

/// Reports whether an `ObjectLiteralExpression` or `ArrayLiteralExpression` is, in `ESTree`,
/// an `ObjectPattern` / `ArrayPattern` (a destructuring assignment target).
pub fn is_destructuring_pattern(node: P<Node>) -> bool {
    if !matches!(node.kind(), Kind::ObjectLiteralExpression | Kind::ArrayLiteralExpression) {
        return false;
    }
    let Some(parent) = node.parent() else {
        return false;
    };
    match parent.kind() {
        Kind::BinaryExpression => {
            let expr = parent.as_binary_expression();
            expr.operator_token.kind() == Kind::EqualsToken && expr.left == node
        }
        Kind::ForInStatement | Kind::ForOfStatement => {
            parent.as_for_in_or_of_statement().initializer() == node
        }
        Kind::ArrayLiteralExpression => is_destructuring_pattern(parent),
        Kind::SpreadElement => parent
            .parent()
            .is_some_and(|gp| gp.kind() == Kind::ArrayLiteralExpression && is_destructuring_pattern(gp)),
        Kind::PropertyAssignment => {
            parent.as_property_assignment().initializer.get() == node
                && parent.parent().is_some_and(is_destructuring_pattern)
        }
        Kind::SpreadAssignment => parent.parent().is_some_and(is_destructuring_pattern),
        _ => false,
    }
}
