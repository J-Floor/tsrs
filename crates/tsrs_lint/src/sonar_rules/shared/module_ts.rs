//! TypeScript-checker FQN helper ported from `internal/sonar/module_ts.go`.

use rustc_hash::FxHashSet;
use tsrs_ast::{Kind, Node, Symbol, SymbolFlags};
use tsrs_core::P;

use crate::rule::RuleContext;

use super::ancestor::is_ts_ancestor;
use super::module::remove_node_prefix_if_exists;

/// `getFullyQualifiedNameTS(services, rootNode)`.
pub fn get_fully_qualified_name_ts(
    ctx: &mut RuleContext<'_>,
    root_node: P<Node>,
) -> Option<String> {
    let mut result: Vec<String> = Vec::new();
    let mut current: Option<P<Node>> = Some(root_node);
    let mut visited = FxHashSet::default();

    let finish = |parts: &mut Vec<String>| -> String {
        parts.reverse();
        remove_node_prefix_if_exists(&parts.join(".")).to_owned()
    };

    while let Some(node) = current {
        if !visited.insert(node) {
            return None;
        }
        match node.kind() {
            Kind::CallExpression => {
                if is_require_call(node) {
                    current = node.arguments().first().copied();
                } else {
                    current = Some(node.as_call_expression().expression);
                }
            }
            Kind::FunctionDeclaration => {
                let name = node.name()?;
                if name.text().is_empty() {
                    return None;
                }
                result.push(name.text().to_owned());
                current = node.parent();
            }
            Kind::PropertyAccessExpression => {
                let name = node.name()?;
                if name.text().is_empty() {
                    return None;
                }
                result.push(name.text().to_owned());
                current = Some(node.as_property_access_expression().expression);
            }
            Kind::ImportSpecifier => {
                let ident = node.property_name_or_name()?;
                if ident.text().is_empty() {
                    return None;
                }
                result.push(ident.text().to_owned());
                current = node.parent();
            }
            Kind::NamespaceImport
            | Kind::ImportClause
            | Kind::ObjectBindingPattern
            | Kind::Block
            | Kind::ExpressionStatement
            | Kind::NamedImports
            | Kind::ModuleBlock => {
                current = node.parent();
            }
            Kind::ImportDeclaration => {
                current = Some(node.as_import_declaration().module_specifier);
            }
            Kind::SourceFile => {
                return None;
            }
            Kind::BindingElement => {
                let identifier = if let Some(prop) = node.property_name()
                    && has_text_property(prop)
                {
                    prop.text()
                } else if let Some(name) = node.name()
                    && has_text_property(name)
                {
                    name.text()
                } else {
                    ""
                };
                if identifier.is_empty() {
                    return None;
                }
                result.push(identifier.to_owned());
                current = node.parent();
            }
            Kind::VariableDeclaration => {
                current = Some(node.as_variable_declaration().initializer()?);
            }
            Kind::Identifier => {
                let identifier_symbol = ctx.checker.get_symbol_at_location_exported(node);
                let declaration =
                    identifier_symbol.and_then(|sym| sym.declarations().first().copied());
                if is_compiler_module(identifier_symbol)
                    || declaration.is_none()
                    || declaration == Some(node)
                    || declaration.is_some_and(|d| is_ts_ancestor(d, root_node))
                {
                    result.push(node.text().to_owned());
                    return Some(finish(&mut result));
                }
                current = declaration;
            }
            Kind::StringLiteral => {
                result.push(node.text().to_owned());
                return Some(finish(&mut result));
            }
            _ => return None,
        }
    }
    None
}

fn has_text_property(node: P<Node>) -> bool {
    matches!(
        node.kind(),
        Kind::Identifier
            | Kind::PrivateIdentifier
            | Kind::StringLiteral
            | Kind::NumericLiteral
            | Kind::BigIntLiteral
            | Kind::NoSubstitutionTemplateLiteral
    )
}

fn is_require_call(call_expression: P<Node>) -> bool {
    let expr = call_expression.as_call_expression().expression;
    expr.kind() == Kind::Identifier
        && expr.text() == "require"
        && call_expression.arguments().len() == 1
}

fn is_compiler_module(symbol: Option<P<Symbol>>) -> bool {
    symbol.is_some_and(|s| {
        s.flags().intersects(SymbolFlags::Module) && s.flags().intersects(SymbolFlags::Assignment)
    })
}
