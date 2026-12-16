//! JSX adapters and helpers ported from `internal/sonar/jsx/jsx.go`.

use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use super::super::{
    callee, estree_parent, get_static_expression_value, has_chain_expression_parent,
    is_computed_member, is_identifier, is_logical_expression, is_member_expression,
    member_property, unparen, unwrap_typescript_expression,
};
use super::jsx_ast_utils::{
    AttributeValue, AttributeValueKind, Enode, jsx_text_raw, literal_value, view_of,
};
use super::xhtml_entities::unescape_string_literal_text;

// ---------------------------------------------------------------------------
// Adapters (ESTree JSX nodes on tsrs_ast nodes)
// ---------------------------------------------------------------------------

/// `ESTree` `node.type === 'JSXElement'`.
pub fn is_jsx_element(node: P<Node>) -> bool {
    matches!(node.kind(), Kind::JsxElement | Kind::JsxSelfClosingElement)
}

/// `ESTree` `node.type === 'JSXOpeningElement'`.
pub fn is_jsx_opening_element(node: P<Node>) -> bool {
    matches!(node.kind(), Kind::JsxOpeningElement | Kind::JsxSelfClosingElement)
}

/// `ESTree` `JSXElement.openingElement` (the self-closing element itself for `<a />`).
pub fn opening_element(element: P<Node>) -> P<Node> {
    if element.kind() == Kind::JsxElement {
        element.as_jsx_element().opening_element
    } else {
        element
    }
}

/// `ESTree` parent of a `JSXOpeningElement`: the `JSXElement`.
pub fn element_of(opening: P<Node>) -> P<Node> {
    if opening.kind() == Kind::JsxOpeningElement {
        opening.parent().unwrap_or(opening)
    } else {
        opening
    }
}

/// `ESTree` `JSXOpeningElement.attributes`: `JsxAttribute` and `JsxSpreadAttribute` nodes.
pub fn attributes(opening: P<Node>) -> &'static [P<Node>] {
    opening.attributes().map_or(&[], |attrs| attrs.as_jsx_attributes().properties().nodes())
}

/// `ESTree` `children` of a `JSXElement` or `JSXFragment` (`JsxText` nodes, elements, fragments
/// and `JsxExpression` containers; empty for a self-closing element).
pub fn children(node: P<Node>) -> &'static [P<Node>] {
    match node.kind() {
        Kind::JsxElement | Kind::JsxFragment => node.children().nodes(),
        _ => &[],
    }
}

/// `ESTree` `child.type === 'JSXExpressionContainer' && child.expression.type === 'JSXEmptyExpression'`:
/// `{}` or `{/* comment */}`.
pub fn is_jsx_empty_expression(node: P<Node>) -> bool {
    node.kind() == Kind::JsxExpression
        && node.as_jsx_expression().dot_dot_dot_token.is_none()
        && node.as_jsx_expression().expression.is_none()
}

/// `ESTree` `node.type === 'JSXExpressionContainer'` (the spread form `{...x}` is a `JSXSpreadChild`).
pub fn is_jsx_expression_container(node: P<Node>) -> bool {
    node.kind() == Kind::JsxExpression && node.as_jsx_expression().dot_dot_dot_token.is_none()
}

/// `ESTree` `JSXText.value`: the entity-decoded text.
pub fn jsx_text_value(node: P<Node>) -> String {
    unescape_string_literal_text(jsx_text_raw(node))
}

// ---------------------------------------------------------------------------
// helpers/jsx.ts
// ---------------------------------------------------------------------------

/// `getJsxShortCircuitNodes(logicalExpression)`; `None` is TS `null`.
pub fn get_jsx_short_circuit_nodes(logical_expression: P<Node>) -> Option<Vec<P<Node>>> {
    let mut parent = estree_parent(logical_expression);
    while let Some(p) = parent
        && unwrap_typescript_expression(p) == logical_expression
    {
        parent = estree_parent(p);
    }
    if let Some(p) = parent
        && is_jsx_expression_container(p)
    {
        return flatten_jsx_short_circuit_nodes(logical_expression, logical_expression);
    }
    None
}

fn flatten_jsx_short_circuit_nodes(root: P<Node>, node: P<Node>) -> Option<Vec<P<Node>>> {
    let node = unwrap_typescript_expression(node);
    if node.kind() == Kind::ConditionalExpression
        || (is_logical_expression(node)
            && node.as_binary_expression().operator_token.kind()
                != root.as_binary_expression().operator_token.kind())
    {
        return None;
    }
    if is_logical_expression(node) {
        let b = node.as_binary_expression();
        let mut out = flatten_jsx_short_circuit_nodes(root, b.left)?;
        let right_nodes = flatten_jsx_short_circuit_nodes(root, b.right())?;
        out.push(node);
        out.extend(right_nodes);
        return Some(out);
    }
    Some(Vec::new())
}

/// `someRenderedJsxDescendant(element, predicate, shouldPrune)`: whether a JSX element has a
/// matching descendant in a rendered child position. `element` is a `JSXElement`.
pub fn some_rendered_jsx_descendant(
    element: P<Node>,
    mut predicate: impl FnMut(P<Node>) -> bool,
    mut should_prune: impl FnMut(P<Node>) -> bool,
) -> bool {
    let mut pending = rendered_child_positions(view_of(Some(element)));
    let mut i = 0;
    while i < pending.len() {
        let current = pending[i];
        i += 1;
        if !current.chain
            && !current.empty
            && let Some(n) = current.n
            && is_jsx_element(n)
        {
            if predicate(n) {
                return true;
            }
            if should_prune(n) {
                continue;
            }
        }
        pending.extend(rendered_child_positions(current));
    }
    false
}

fn views_of(nodes: &[P<Node>]) -> Vec<Enode> {
    nodes.iter().copied().map(|n| view_of(Some(n))).collect()
}

fn rendered_child_positions(e: Enode) -> Vec<Enode> {
    if e.empty {
        return Vec::new();
    }
    if e.chain {
        // case 'ChainExpression': return [node.expression]
        return vec![Enode { n: e.n, chain: false, empty: false }];
    }
    let Some(node) = e.n else {
        return Vec::new();
    };
    let unwrapped = unwrap_typescript_expression(node);
    if unwrapped != node {
        return vec![view_of(Some(unwrapped))];
    }

    match node.kind() {
        Kind::JsxElement | Kind::JsxFragment => {
            children(node).iter().copied().map(jsx_child_view).collect()
        }
        Kind::JsxExpression => {
            let expr = node.as_jsx_expression();
            if expr.dot_dot_dot_token.is_some() {
                return Vec::new();
            }
            expr.expression.map_or_else(Vec::new, |inner| vec![view_of(Some(inner))])
        }
        Kind::ConditionalExpression | Kind::IfStatement => exclusive_branches_of(e),
        Kind::BinaryExpression if is_logical_expression(node) => exclusive_branches_of(e),
        Kind::SwitchStatement => {
            let mut out = Vec::new();
            for &switch_case in
                node.as_switch_statement().case_block.as_case_block().clauses.nodes()
            {
                out.extend(views_of(switch_case.statements()));
            }
            out
        }
        Kind::ArrayLiteralExpression => node
            .as_array_literal_expression()
            .elements
            .nodes()
            .iter()
            .copied()
            .filter(|&element| element.kind() != Kind::OmittedExpression)
            .map(|element| view_of(Some(element)))
            .collect(),
        Kind::CallExpression => {
            if !is_rendering_array_mapping_call(node) {
                return Vec::new();
            }
            node.arguments()
                .iter()
                .copied()
                .filter(|&argument| is_rendering_callback(unparen(argument)))
                .map(|argument| view_of(Some(argument)))
                .collect()
        }
        Kind::ArrowFunction | Kind::FunctionExpression => {
            // Only a function that something invokes renders; a bare `{() => <B />}` does not.
            if is_argument_of_rendering_call(node) {
                node.body().map_or_else(Vec::new, |body| vec![view_of(Some(body))])
            } else {
                Vec::new()
            }
        }
        Kind::Block => views_of(node.as_block().statements.nodes()),
        Kind::ReturnStatement => {
            node.expression().map_or_else(Vec::new, |expr| vec![view_of(Some(expr))])
        }
        _ => Vec::new(),
    }
}

/// An `ESTree` JSX child as a position: a `JsxExpression` container keeps its kind.
fn jsx_child_view(child: P<Node>) -> Enode {
    Enode { n: Some(child), chain: false, empty: false }
}

fn exclusive_branches_of(e: Enode) -> Vec<Enode> {
    let Some(node) = e.n else {
        return Vec::new();
    };
    if node.kind() == Kind::ConditionalExpression {
        let c = node.as_conditional_expression();
        return vec![view_of(Some(c.when_true)), view_of(Some(c.when_false))];
    }
    if is_logical_expression(node) {
        return rendered_logical_expression_positions(node);
    }
    if node.kind() == Kind::IfStatement {
        let s = node.as_if_statement();
        return match s.else_statement {
            None => vec![view_of(Some(s.then_statement))],
            Some(else_stmt) => vec![view_of(Some(s.then_statement)), view_of(Some(else_stmt))],
        };
    }
    Vec::new()
}

fn rendered_logical_expression_positions(node: P<Node>) -> Vec<Enode> {
    let b = node.as_binary_expression();
    match b.operator_token.kind() {
        Kind::AmpersandAmpersandToken => vec![view_of(Some(b.right()))],
        Kind::BarBarToken | Kind::QuestionQuestionToken => {
            vec![view_of(Some(b.left)), view_of(Some(b.right()))]
        }
        _ => Vec::new(),
    }
}

/// `getConditionalBranchRoot(parent, child)`: shared conditional root of mutually exclusive branches.
///
/// Returns the conditional root for a ternary/`&&`/`||`/`??` operand, an `if` branch, or a `switch`
/// case body; `None` when `parent` is not a conditional-rendering construct or `child` is not one of
/// its branches. For a switch case parent (`CaseClause` or `DefaultClause`), the root is the
/// `SwitchStatement`.
pub fn get_conditional_branch_root(parent: P<Node>, child: P<Node>) -> Option<P<Node>> {
    let child = unparen(child);
    if matches!(parent.kind(), Kind::ConditionalExpression | Kind::IfStatement)
        || is_logical_expression(parent)
    {
        for branch in exclusive_branches_of(Enode { n: Some(parent), chain: false, empty: false }) {
            if branch.n == Some(child) {
                return Some(parent);
            }
        }
    }
    if matches!(parent.kind(), Kind::CaseClause | Kind::DefaultClause)
        && parent.statements().contains(&child)
    {
        // Every case of the same switch is mutually exclusive with every other, so the whole
        // statement - not the individual case - is the shared root two cases are compared against.
        return parent.parent().and_then(|case_block| case_block.parent()).or(Some(parent));
    }
    None
}

fn is_rendering_callback(node: P<Node>) -> bool {
    matches!(node.kind(), Kind::FunctionExpression | Kind::ArrowFunction)
}

/// `isArgumentOfRenderingCall(node)`: `true` when `node` (a `FunctionExpression` or
/// `ArrowFunction`) is the callback of a rendered `.map()` / `.flatMap()` call, e.g.
/// `items.map(item => <a>...</a>)`.
pub fn is_argument_of_rendering_call(node: P<Node>) -> bool {
    let Some(parent) = estree_parent(node) else {
        return false;
    };
    parent.kind() == Kind::CallExpression
        && parent.arguments().iter().any(|&argument| unparen(argument) == node)
        && is_rendering_array_mapping_call(parent)
}

fn is_rendering_array_mapping_call(node: P<Node>) -> bool {
    if node.kind() != Kind::CallExpression
        || node.expression().is_some_and(|e| e.kind() == Kind::ImportKeyword)
    {
        return false;
    }
    let Some(c) = callee(node) else {
        return false;
    };
    is_member_expression(c)
        && !has_chain_expression_parent(c)
        && !is_computed_member(c)
        && is_identifier(member_property(c), &["map", "flatMap"])
}

/// `isJsxIdentifierNamed(name, ...values)`: a JSX tag name that is a plain identifier, optionally
/// one of `values`. A member (`<Foo.Bar>`) or namespaced (`<svg:rect>`) name never matches.
pub fn is_jsx_identifier_named(name: Option<P<Node>>, values: &[&str]) -> bool {
    let Some(name) = name else {
        return false;
    };
    name.kind() == Kind::Identifier && (values.is_empty() || values.contains(&name.text()))
}

/// `isJsxElementNamed(node, ...tagNames)`: a `JSXElement` whose tag is a plain identifier,
/// optionally one of `tag_names`.
pub fn is_jsx_element_named(node: P<Node>, tag_names: &[&str]) -> bool {
    is_jsx_element(node)
        && is_jsx_identifier_named(Some(opening_element(node).tag_name()), tag_names)
}

/// `getStaticText(value)`: a JSX attribute's static string value, treating a non-string literal or
/// boolean shorthand as empty; `None` (TS `undefined`) when dynamic.
pub fn get_static_text(value: AttributeValue) -> Option<String> {
    match value.kind {
        AttributeValueKind::Null | AttributeValueKind::Element => Some(String::new()),
        AttributeValueKind::Literal => {
            if let Some(node) = value.node
                && node.kind() == Kind::StringLiteral
            {
                let v = literal_value(node);
                if v.is_string() {
                    return Some(v.str_val);
                }
            }
            Some(String::new())
        }
        AttributeValueKind::Expression => {
            let Some(node) = value.node else {
                return Some(String::new()); // JSXEmptyExpression
            };
            if is_identifier(Some(node), &["undefined"]) {
                return Some(String::new());
            }
            get_static_expression_value(node)
        }
    }
}
