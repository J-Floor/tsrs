//! `ESTree` view of the `tsrs_ast` tree for the `solid-reactivity` rule.
//!
//! Port of `J-Floor/tsgolint`'s `internal/rules/solid_reactivity/esview.go`.
//! `eslint-plugin-solid`'s rule reads `ESTree`: parentheses do not exist, a method
//! is a `FunctionExpression` under a `Property` or `MethodDefinition`, and wrappers
//! such as `JSXAttributes`, `TemplateSpan`, and `VariableDeclarationList` are absent.
//! These helpers answer the upstream questions in `ESTree` terms so the control
//! flow of the port reads like the original.

use std::sync::LazyLock;

use regex::Regex;
use tsrs_ast::{self as ast, Kind, ModifierFlags, Node, SourceFile};
use tsrs_core::P;

use super::sync::open_paren_of_params;
use crate::jos_rules::shared::solid_shared;
use crate::protocol::Range;

/// Skips parentheses, which `ESTree` does not have.
pub(super) fn unparen(node: P<Node>) -> P<Node> {
    solid_shared::unparen(node)
}

/// Optional variant of [`unparen`].
pub(super) fn unparen_opt(node: Option<P<Node>>) -> Option<P<Node>> {
    node.map(solid_shared::unparen)
}

/// The `ESTree` parent: parentheses, `JsxAttributes`, `TemplateSpan`,
/// `VariableDeclarationList`, and `Parameter` are skipped.
pub(super) fn es_parent(node: P<Node>) -> Option<P<Node>> {
    let mut parent = node.parent();
    while let Some(p) = parent {
        if !is_ts_only_wrapper(p.kind()) {
            return Some(p);
        }
        parent = p.parent();
    }
    None
}

fn is_ts_only_wrapper(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::ParenthesizedExpression
            | Kind::JsxAttributes
            | Kind::TemplateSpan
            | Kind::VariableDeclarationList
            | Kind::Parameter
    )
}

/// The operator of a prefix or postfix unary expression.
pub(super) fn unary_operator(node: P<Node>) -> Kind {
    if node.kind() == Kind::PostfixUnaryExpression {
        node.as_postfix_unary_expression().operator
    } else {
        node.as_prefix_unary_expression().operator
    }
}

/// The bracketed expression of an element access.
pub(super) fn argument_expression(member: P<Node>) -> Option<P<Node>> {
    if member.kind() != Kind::ElementAccessExpression {
        return None;
    }
    Some(member.as_element_access_expression().argument_expression)
}

/// The `ESTree` node type name for the kinds the rule inspects. Statement kinds
/// with no `ESTree` rename report their TypeScript `*Statement` kind name so
/// `statement_suffix` matches identically to Go's `node.Kind.String()`.
pub(super) fn es_type(node: Option<P<Node>>) -> &'static str {
    let Some(node) = node else {
        return "";
    };
    match node.kind() {
        Kind::Identifier => "Identifier",
        Kind::PropertyAccessExpression | Kind::ElementAccessExpression => "MemberExpression",
        Kind::CallExpression => "CallExpression",
        Kind::NewExpression => "NewExpression",
        Kind::ArrowFunction => "ArrowFunctionExpression",
        Kind::FunctionExpression
        | Kind::MethodDeclaration
        | Kind::Constructor
        | Kind::GetAccessor
        | Kind::SetAccessor => "FunctionExpression",
        Kind::FunctionDeclaration => "FunctionDeclaration",
        Kind::JsxExpression => "JSXExpressionContainer",
        Kind::JsxAttribute => "JSXAttribute",
        Kind::JsxSpreadAttribute => "JSXSpreadAttribute",
        Kind::JsxOpeningElement | Kind::JsxSelfClosingElement => "JSXOpeningElement",
        Kind::JsxElement => "JSXElement",
        Kind::JsxFragment => "JSXFragment",
        Kind::JsxNamespacedName => "JSXNamespacedName",
        Kind::VariableDeclaration => "VariableDeclarator",
        Kind::VariableStatement => "VariableDeclaration",
        Kind::BinaryExpression => {
            let op = node.as_binary_expression().operator_token.kind();
            if ast::is_assignment_operator(op) {
                "AssignmentExpression"
            } else if matches!(
                op,
                Kind::AmpersandAmpersandToken | Kind::BarBarToken | Kind::QuestionQuestionToken
            ) {
                "LogicalExpression"
            } else if op == Kind::CommaToken {
                "SequenceExpression"
            } else {
                "BinaryExpression"
            }
        }
        Kind::PrefixUnaryExpression | Kind::PostfixUnaryExpression => {
            let op = unary_operator(node);
            if matches!(op, Kind::PlusPlusToken | Kind::MinusMinusToken) {
                "UpdateExpression"
            } else {
                "UnaryExpression"
            }
        }
        Kind::ConditionalExpression => "ConditionalExpression",
        Kind::TaggedTemplateExpression => "TaggedTemplateExpression",
        Kind::TemplateExpression | Kind::NoSubstitutionTemplateLiteral => "TemplateLiteral",
        Kind::ObjectLiteralExpression => "ObjectExpression",
        Kind::ArrayLiteralExpression => "ArrayExpression",
        Kind::PropertyAssignment | Kind::ShorthandPropertyAssignment => "Property",
        Kind::SpreadElement | Kind::SpreadAssignment => "SpreadElement",
        Kind::Block => "BlockStatement",
        Kind::ReturnStatement => "ReturnStatement",
        Kind::ForStatement => "ForStatement",
        Kind::ForInStatement => "ForInStatement",
        Kind::ForOfStatement => "ForOfStatement",
        Kind::WhileStatement => "WhileStatement",
        Kind::DoStatement => "DoWhileStatement",
        Kind::AwaitExpression => "AwaitExpression",
        Kind::YieldExpression => "YieldExpression",
        Kind::AsExpression => "TSAsExpression",
        Kind::NonNullExpression => "TSNonNullExpression",
        Kind::SatisfiesExpression => "TSSatisfiesExpression",
        Kind::TemplateSpan => "TemplateElement",
        Kind::OmittedExpression => "Hole",
        Kind::EmptyStatement => "EmptyStatement",
        Kind::ExpressionStatement => "ExpressionStatement",
        Kind::IfStatement => "IfStatement",
        Kind::ContinueStatement => "ContinueStatement",
        Kind::BreakStatement => "BreakStatement",
        Kind::WithStatement => "WithStatement",
        Kind::SwitchStatement => "SwitchStatement",
        Kind::LabeledStatement => "LabeledStatement",
        Kind::ThrowStatement => "ThrowStatement",
        Kind::TryStatement => "TryStatement",
        Kind::DebuggerStatement => "DebuggerStatement",
        Kind::NotEmittedStatement => "NotEmittedStatement",
        _ => "",
    }
}

/// The `ESTree` parent type and node of a node. A method or accessor of an object
/// literal is a `Property`, so its parent is reported as `"Property"` with the
/// object literal as the node to climb from. A class method is a `MethodDefinition`.
pub(super) fn es_parent_of(node: P<Node>) -> (&'static str, Option<P<Node>>) {
    if is_function_node(node)
        && let Some(parent) = node.parent()
        && matches!(node.kind(), Kind::MethodDeclaration | Kind::GetAccessor | Kind::SetAccessor)
    {
        if parent.kind() == Kind::ObjectLiteralExpression {
            return ("Property", Some(parent));
        }
        if matches!(parent.kind(), Kind::ClassDeclaration | Kind::ClassExpression) {
            return ("MethodDefinition", es_parent(node));
        }
    }
    if node.kind() == Kind::PropertyDeclaration {
        return ("PropertyDefinition", es_parent(node));
    }
    let parent = es_parent(node);
    (es_type(parent), parent)
}

/// An `ESTree` function: a function-like with a body. Overload and abstract
/// signatures have no body and are `TSDeclareFunction` or
/// `TSEmptyBodyFunctionExpression` in `ESTree`.
pub(super) fn is_function_node(node: P<Node>) -> bool {
    if !solid_shared::is_function_like(node) {
        return false;
    }
    matches!(
        node.kind(),
        Kind::ArrowFunction
            | Kind::FunctionExpression
            | Kind::FunctionDeclaration
            | Kind::MethodDeclaration
            | Kind::Constructor
            | Kind::GetAccessor
            | Kind::SetAccessor
    ) && node.body().is_some()
}

/// Optional variant of [`is_function_node`].
pub(super) fn is_function_node_opt(node: Option<P<Node>>) -> bool {
    node.is_some_and(is_function_node)
}

/// The `ESTree` `Program` or a function.
pub(super) fn is_program_or_function_node(node: P<Node>) -> bool {
    node.kind() == Kind::SourceFile || is_function_node(node)
}

/// Walks up the TypeScript parents, starting at `node`'s parent, and returns
/// the first ancestor the predicate accepts.
pub(super) fn find_parent(
    node: P<Node>,
    mut predicate: impl FnMut(P<Node>) -> bool,
) -> Option<P<Node>> {
    let mut cur = node.parent();
    while let Some(n) = cur {
        if predicate(n) {
            return Some(n);
        }
        cur = n.parent();
    }
    None
}

/// `findInScope` from `eslint-plugin-solid`'s utils: the node, or an ancestor
/// up to `scope`, that the predicate accepts, or `None`.
pub(super) fn find_in_scope(
    node: P<Node>,
    scope: P<Node>,
    mut predicate: impl FnMut(P<Node>) -> bool,
) -> Option<P<Node>> {
    let mut cur = Some(node);
    while let Some(n) = cur {
        if n == scope || predicate(n) {
            if n == scope && !predicate(node) {
                return None;
            }
            return Some(n);
        }
        cur = n.parent();
    }
    None
}

/// Skips `as`, `!`, and `satisfies`, and climbs to the parent of them when `up`
/// is set.
pub(super) fn ignore_transparent_wrappers(mut node: Option<P<Node>>, up: bool) -> Option<P<Node>> {
    loop {
        let cur = unparen_opt(node)?;
        match cur.kind() {
            Kind::AsExpression | Kind::NonNullExpression | Kind::SatisfiesExpression => {
                let next = if up { es_parent(cur) } else { cur.expression() };
                let Some(next) = next else {
                    return Some(cur);
                };
                node = Some(next);
            }
            _ => return Some(cur),
        }
    }
}

/// The parameter as an `ESTree` `Identifier`: a plain name with no default value
/// and no rest. Anything else is `None`.
pub(super) fn es_identifier_param(param: P<Node>) -> Option<P<Node>> {
    let decl = param.as_parameter_declaration();
    if decl.dot_dot_dot_token().is_some() || decl.initializer().is_some() {
        return None;
    }
    let name = decl.name();
    if name.kind() == Kind::Identifier { Some(name) } else { None }
}

/// The `ESTree` params of a function, as the plain-identifier view used by the
/// rule: `None` entries stand for patterns and defaults.
pub(super) fn es_params(fn_node: P<Node>) -> Vec<Option<P<Node>>> {
    fn_node.parameters().iter().map(|&p| es_identifier_param(p)).collect()
}

/// Equivalent to `ESTree` `node.async`.
pub(super) fn is_async_function(fn_node: P<Node>) -> bool {
    fn_node.modifier_flags().intersects(ModifierFlags::Async)
}

/// Equivalent to `ESTree` `node.generator`.
pub(super) fn is_generator_function(fn_node: P<Node>) -> bool {
    matches!(
        fn_node.kind(),
        Kind::FunctionDeclaration | Kind::FunctionExpression | Kind::MethodDeclaration
    ) && fn_node.body_data().is_some_and(|b| b.asterisk_token.is_some())
}

/// `getFunctionName` from `eslint-plugin-solid`'s utils.
pub(super) fn function_name(fn_node: P<Node>) -> Option<&'static str> {
    if matches!(fn_node.kind(), Kind::FunctionDeclaration | Kind::FunctionExpression)
        && let Some(name) = fn_node.name()
    {
        return Some(name.text());
    }
    let (typ, parent) = es_parent_of(fn_node);
    if typ == "VariableDeclarator"
        && let Some(parent) = parent
        && let Some(name) = parent.name()
        && name.kind() == Kind::Identifier
    {
        return Some(name.text());
    }
    None
}

/// `ESLint`'s `getFunctionHeadLocation`: the `=>` of an arrow; otherwise the head
/// from the function (or its property or method) start up to the opening
/// parenthesis of its parameters.
pub(super) fn function_head_range(file: P<SourceFile>, fn_node: P<Node>) -> Range {
    if fn_node.kind() == Kind::ArrowFunction
        && let Some(arrow) = fn_node.as_arrow_function().equals_greater_than_token
    {
        return solid_shared::range(file, arrow);
    }
    let (typ, parent) = es_parent_of(fn_node);
    let mut start = solid_shared::range(file, fn_node).pos;
    if matches!(typ, "Property" | "MethodDefinition" | "PropertyDefinition") {
        if fn_node.kind() == Kind::FunctionExpression
            && let Some(parent) = parent
        {
            start = solid_shared::range(file, parent).pos;
        } else {
            start = solid_shared::range(file, fn_node).pos;
        }
    }
    let open = open_paren_of_params(file, fn_node);
    Range { pos: start, end: open }
}

static DOM_ELEMENT_REGEX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[a-z]").expect("valid regex"));
static PROPS_REGEX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[pP]rops").expect("valid regex"));

/// A lowercase tag name is a DOM element.
pub(super) fn is_dom_element_name(name: &str) -> bool {
    DOM_ELEMENT_REGEX.is_match(name)
}

/// The name contains `"props"` in some case.
pub(super) fn is_props_by_name(name: &str) -> bool {
    PROPS_REGEX.is_match(name)
}

enum NamePattern {
    Exact(String),
    Regex(Regex),
}

/// `eslint-plugin-solid`'s list matcher: exact names, `*` wildcards, and
/// `/regex/` strings.
pub(super) struct NameMatcher {
    patterns: Vec<NamePattern>,
}

impl NameMatcher {
    pub(super) fn new(entries: &[String]) -> Self {
        let mut patterns = Vec::with_capacity(entries.len());
        for entry in entries {
            if entry.len() > 2 && entry.starts_with('/') && entry.ends_with('/') {
                if let Ok(re) = Regex::new(&entry[1..entry.len() - 1]) {
                    patterns.push(NamePattern::Regex(re));
                } else {
                    patterns.push(NamePattern::Exact(entry.clone()));
                }
                continue;
            }
            if entry.contains('*') {
                let mut pattern = String::from("^");
                for (i, part) in entry.split('*').enumerate() {
                    if i > 0 {
                        pattern.push_str("[a-zA-Z0-9_$]*");
                    }
                    pattern.push_str(&regex::escape(part));
                }
                pattern.push('$');
                patterns.push(NamePattern::Regex(
                    Regex::new(&pattern).expect("escaped wildcard regex"),
                ));
                continue;
            }
            patterns.push(NamePattern::Exact(entry.clone()));
        }
        Self { patterns }
    }

    pub(super) fn matches(&self, name: &str) -> bool {
        for pattern in &self.patterns {
            match pattern {
                NamePattern::Regex(re) => {
                    if re.is_match(name) {
                        return true;
                    }
                }
                NamePattern::Exact(exact) => {
                    if exact == name {
                        return true;
                    }
                }
            }
        }
        false
    }
}
