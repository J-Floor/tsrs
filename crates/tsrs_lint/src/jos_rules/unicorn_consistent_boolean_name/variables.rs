//! Port of `variables.go` for `unicorn-consistent-boolean-name`.
//!
//! Models `ESLint` scope variables (`defs` and `references`) derived from checker symbols.

use std::rc::Rc;

use tsrs_ast::{self as ast, Kind, Node, SourceFile, Symbol, SymbolFlags};
use tsrs_core::P;

use crate::jos_rules::shared::unicorn_shared;

use super::Runner;
use super::expressions::get_function_value;
use super::is_boolean::generator_token;
use super::jsdoc::{
    JsAnnotation, JsdocTag, has_native_type_assertion, tag_annotation, variable_owners,
};
use super::jsdoc_type::js_callable_return_type;
use super::type_state::{expr_of, init_of};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DefKind {
    Variable,
    Parameter,
    FunctionName,
    Type,
    Other,
}

/// Mirrors an `ESLint` definition. For a `Parameter`, `node` is the function that owns it;
/// for a `Variable`, `node` is the `VariableDeclaration`; for a `FunctionName`, `node` is
/// the `FunctionDeclaration`.
#[derive(Clone, Copy, Debug)]
pub(super) struct Definition {
    pub(super) kind: DefKind,
    pub(super) node: Option<P<Node>>,
    pub(super) name: Option<P<Node>>,
    pub(super) param: Option<P<Node>>,
}

/// Mirrors an `ESLint` reference. `write_expr` is set for writes that carry a value;
/// `is_write` marks every write.
#[derive(Clone, Copy, Debug)]
pub(super) struct Reference {
    pub(super) identifier: P<Node>,
    pub(super) write_expr: Option<P<Node>>,
    pub(super) is_write: bool,
    pub(super) init: bool,
}

/// Identifies a variable: the symbol plus the name it is read under.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct VariableKey {
    pub(super) symbol: P<Symbol>,
    pub(super) name: &'static str,
}

pub(super) struct ScopeVariable {
    pub(super) name: &'static str,
    pub(super) symbol: P<Symbol>,
    pub(super) defs: Vec<Definition>,
    pub(super) refs: Vec<Reference>,
}

impl Runner<'_, '_> {
    /// Builds (or retrieves from cache) the variable of an identifier that names a declaration or reference.
    pub(super) fn variable_of(&mut self, identifier: P<Node>) -> Option<Rc<ScopeVariable>> {
        let symbol = unicorn_shared::symbol_of_identifier(self.ctx.checker, identifier)?;
        let name = identifier.text();
        let key = VariableKey { symbol, name };
        if let Some(cached) = self.cache.variables.get(&key) {
            return Some(Rc::clone(cached));
        }

        let mut defs = Vec::new();
        for &declaration in symbol.declarations() {
            defs.push(definition_of(declaration, name));
        }
        let ref_nodes = self.references(symbol);
        let refs = ref_nodes.into_iter().map(reference_of).collect();

        let variable = Rc::new(ScopeVariable { name, symbol, defs, refs });
        self.cache.variables.insert(key, Rc::clone(&variable));
        Some(variable)
    }

    /// Returns the declarations of the type named by a reference, resolved from `location`.
    /// Only the declaration kinds upstream reads are kept (interfaces, aliases, type parameters).
    pub(super) fn type_definitions(
        &mut self,
        name: &str,
        location: Option<P<Node>>,
    ) -> Vec<P<Node>> {
        let Some(symbol) =
            self.ctx.checker.resolve_name_exported(name, location, SymbolFlags::Type, false)
        else {
            return Vec::new();
        };
        let file = self.file();
        let mut found = Vec::new();
        for &declaration in symbol.declarations() {
            if source_file_of(declaration) != Some(file) {
                continue;
            }
            if matches!(
                declaration.kind(),
                Kind::InterfaceDeclaration | Kind::TypeAliasDeclaration | Kind::TypeParameter
            ) {
                found.push(declaration);
            }
        }
        found
    }

    /// Upstream `getTypeDefinitions(name, scope).length === 0`.
    pub(super) fn is_global_type_reference_name(&mut self, name: &str, location: P<Node>) -> bool {
        self.type_definitions(name, Some(location)).is_empty()
    }

    /// Upstream `getInterfaceDefinitions`.
    pub(super) fn interface_definitions(&mut self, name: &str, location: P<Node>) -> Vec<P<Node>> {
        self.type_definitions(name, Some(location))
            .into_iter()
            .filter(|&decl| decl.kind() == Kind::InterfaceDeclaration)
            .collect()
    }

    /// Upstream `getJSDocumentTypeAnnotation` for a definition's name: the `@type` tag of
    /// the declaration, or the `@param` tag of a parameter.
    pub(super) fn definition_type_tag(&self, def: Definition) -> Option<JsAnnotation> {
        match def.kind {
            DefKind::Variable => {
                let decl = def.node?;
                if decl.type_node().is_some() || has_native_type_assertion(init_of(decl)) {
                    return None;
                }
                let owners = variable_owners(decl);
                tag_annotation(&self.documentation_tags(&owners), is_type_tag)
            }
            DefKind::Parameter => {
                let param = def.param?;
                if param.type_node().is_some() {
                    return None;
                }
                self.parameter_annotation(param)
            }
            DefKind::FunctionName => {
                let decl = def.node?;
                tag_annotation(&self.documentation_tags(&[decl]), is_type_tag)
            }
            DefKind::Type | DefKind::Other => None,
        }
    }

    /// Upstream `getJSDocumentValueTypeAnnotation`: the definition's type tag, unless its
    /// function value declares a return type or is a generator.
    pub(super) fn definition_value_tag(&self, def: Definition) -> Option<JsAnnotation> {
        let annotation = self.definition_type_tag(def)?;
        if def.kind != DefKind::Variable {
            return Some(annotation);
        }
        let decl = def.node?;
        if let Some(function_node) = get_function_value(init_of(decl))
            && (generator_token(function_node).is_some() || function_node.type_node().is_some())
            && annotation.typ.as_ref().and_then(js_callable_return_type).is_some()
        {
            return None;
        }
        Some(annotation)
    }
}

fn is_type_tag(tag: &JsdocTag) -> bool {
    tag.name == "type"
}

/// Maps a declaration to an `ESLint`-style definition.
fn definition_of(declaration: P<Node>, name: &str) -> Definition {
    let name_node = declaration.name();
    match declaration.kind() {
        Kind::VariableDeclaration => {
            if declaration.parent().is_some_and(|p| p.kind() == Kind::CatchClause) {
                return Definition { kind: DefKind::Other, node: None, name: None, param: None };
            }
            let Some(ident) = name_node else {
                return Definition { kind: DefKind::Other, node: None, name: None, param: None };
            };
            if ident.kind() != Kind::Identifier || ident.text() != name {
                return Definition { kind: DefKind::Other, node: None, name: None, param: None };
            }
            Definition {
                kind: DefKind::Variable,
                node: Some(declaration),
                name: Some(ident),
                param: None,
            }
        }
        Kind::Parameter => {
            let Some(ident) = name_node else {
                return Definition { kind: DefKind::Other, node: None, name: None, param: None };
            };
            if ident.kind() != Kind::Identifier || ident.text() != name {
                return Definition { kind: DefKind::Other, node: None, name: None, param: None };
            }
            Definition {
                kind: DefKind::Parameter,
                node: declaration.parent(),
                name: Some(ident),
                param: Some(declaration),
            }
        }
        Kind::FunctionDeclaration => Definition {
            kind: DefKind::FunctionName,
            node: Some(declaration),
            name: name_node,
            param: None,
        },
        Kind::InterfaceDeclaration | Kind::TypeAliasDeclaration | Kind::TypeParameter => {
            Definition {
                kind: DefKind::Type,
                node: Some(declaration),
                name: name_node,
                param: None,
            }
        }
        _ => Definition {
            kind: DefKind::Other,
            node: Some(declaration),
            name: name_node,
            param: None,
        },
    }
}

/// Classifies an identifier the way the `ESLint` scope manager does.
pub(super) fn reference_of(identifier: P<Node>) -> Reference {
    let mut reference =
        Reference { identifier, write_expr: None, is_write: false, init: false };
    let Some(parent) = identifier.parent() else {
        return reference;
    };
    match parent.kind() {
        Kind::VariableDeclaration => {
            if parent.name() == Some(identifier)
                && let Some(initializer) = init_of(parent)
            {
                reference.is_write = true;
                reference.init = true;
                reference.write_expr = Some(initializer);
            } else if let Some(for_list) = parent.parent()
                && let Some(for_stmt) = for_list.parent()
                && matches!(for_stmt.kind(), Kind::ForInStatement | Kind::ForOfStatement)
                && init_of(for_stmt) == Some(for_list)
                && let Some(expr) = expr_of(for_stmt)
            {
                reference.is_write = true;
                reference.write_expr = Some(expr);
            }
        }
        Kind::BinaryExpression => {
            let binary = parent.as_binary_expression();
            if binary.left == identifier && is_assignment_operator(binary.operator_token.kind()) {
                reference.is_write = true;
                reference.write_expr = Some(binary.right());
            }
        }
        Kind::ForInStatement | Kind::ForOfStatement => {
            if init_of(parent) == Some(identifier) {
                reference.is_write = true;
                reference.write_expr = expr_of(parent);
            }
        }
        Kind::PrefixUnaryExpression | Kind::PostfixUnaryExpression
            if is_update_operator(parent) =>
        {
            reference.is_write = true;
        }
        _ => {}
    }
    if !reference.is_write && is_destructuring_target(identifier) {
        reference.is_write = true;
        reference.write_expr = Some(identifier);
    }
    reference
}

pub(super) fn is_assignment_operator(kind: Kind) -> bool {
    ast::is_assignment_operator(kind)
}

/// A `++` or `--` expression (`ESTree` `UpdateExpression`).
pub(super) fn is_update_operator(node: P<Node>) -> bool {
    let operator = match node.kind() {
        Kind::PrefixUnaryExpression => node.as_prefix_unary_expression().operator,
        Kind::PostfixUnaryExpression => node.as_postfix_unary_expression().operator,
        _ => return false,
    };
    matches!(operator, Kind::PlusPlusToken | Kind::MinusMinusToken)
}

/// The identifier sits inside the target of a destructuring assignment.
fn is_destructuring_target(identifier: P<Node>) -> bool {
    let mut child = identifier;
    let mut current = identifier.parent();
    while let Some(parent) = current {
        match parent.kind() {
            Kind::ArrayLiteralExpression
            | Kind::ObjectLiteralExpression
            | Kind::SpreadElement
            | Kind::PropertyAssignment
            | Kind::ShorthandPropertyAssignment
            | Kind::BindingElement => {
                child = parent;
                current = parent.parent();
            }
            Kind::BinaryExpression => {
                let binary = parent.as_binary_expression();
                return binary.operator_token.kind() == Kind::EqualsToken && binary.left == child;
            }
            _ => return false,
        }
    }
    false
}

/// The function-like (or source file) that owns a declaration: the `ESLint` `variableScope`.
pub(super) fn variable_scope_node(node: P<Node>) -> Option<P<Node>> {
    let mut current = node.parent();
    while let Some(ancestor) = current {
        if matches!(
            ancestor.kind(),
            Kind::FunctionDeclaration
                | Kind::FunctionExpression
                | Kind::ArrowFunction
                | Kind::MethodDeclaration
                | Kind::Constructor
                | Kind::GetAccessor
                | Kind::SetAccessor
                | Kind::SourceFile
                | Kind::ModuleBlock
        ) {
            return Some(ancestor);
        }
        current = ancestor.parent();
    }
    None
}

/// The source file that contains `node`.
pub(super) fn source_file_of(node: P<Node>) -> Option<P<SourceFile>> {
    ast::get_source_file_of_node(node)
}
