//! Type origin classifier ported from `internal/sonar/type_origin.go`.

use tsrs_ast::{self as ast, Kind, Node, Symbol, SymbolFlags};
use tsrs_checker::{Checker, Type};
use tsrs_core::P;

use crate::rule::RuleContext;
use crate::utils::is_source_file_default_library;

/// Syntactic members of a type annotation split into user-writable (`internal`) and
/// `node_modules` / default lib (`external`), in source order.
#[derive(Clone, Debug, Default)]
pub struct TypeOrigin {
    pub internal: Vec<P<Node>>,
    pub external: Vec<P<Node>>,
}

/// `classifyTypesByOrigin(typeNode, services)`.
pub fn classify_types_by_origin(ctx: &mut RuleContext<'_>, type_node: P<Node>) -> TypeOrigin {
    let type_node = ast::skip_type_parentheses(type_node);
    let members: Vec<P<Node>> = if type_node.kind() == Kind::UnionType {
        type_node.as_union_type_node().types().nodes().to_vec()
    } else {
        vec![type_node]
    };
    let mut result = TypeOrigin::default();
    for member in members {
        let member = ast::skip_type_parentheses(member);
        if is_external_member(ctx, member) {
            result.external.push(member);
        } else {
            result.internal.push(member);
        }
    }
    result
}

fn is_external_member(ctx: &mut RuleContext<'_>, member: P<Node>) -> bool {
    let declarations = if member.kind() == Kind::TypeReference {
        let sym =
            ctx.checker.get_symbol_at_location_exported(member.as_type_reference_node().type_name);
        declarations_of_symbol(sym, ctx.checker)
    } else if member.kind() == Kind::IndexedAccessType {
        indexed_access_declarations(member, ctx.checker)
    } else {
        return false;
    };
    if declarations.is_empty() {
        return false;
    }
    for decl in declarations {
        let Some(source_file) = ast::get_source_file_of_node(decl) else {
            return false;
        };
        if !(ctx.program.is_source_file_from_external_library(source_file)
            || is_source_file_default_library(ctx.program, source_file))
        {
            return false;
        }
    }
    true
}

fn declarations_of_symbol(symbol: Option<P<Symbol>>, checker: &mut Checker) -> Vec<P<Node>> {
    let Some(mut sym) = symbol else {
        return Vec::new();
    };
    if sym.flags().intersects(SymbolFlags::Alias) {
        sym = checker.get_aliased_symbol(sym);
    }
    sym.declarations().to_vec()
}

fn indexed_access_declarations(node: P<Node>, checker: &mut Checker) -> Vec<P<Node>> {
    let indexed_access = node.as_indexed_access_type_node();
    if indexed_access.index_type.kind() != Kind::LiteralType {
        return Vec::new();
    }
    let literal = indexed_access.index_type.as_literal_type_node().literal;
    if !ast::is_string_literal_like(literal) && literal.kind() != Kind::NumericLiteral {
        return Vec::new();
    }
    let object_type = checker.get_type_at_location(indexed_access.object_type);
    if let Some(property) = checker.get_property_of_type(object_type, literal.text()) {
        return declarations_of_symbol(Some(property), checker);
    }
    index_signature_declarations(object_type, literal, checker)
}

fn index_signature_declarations(
    object_type: P<Type>,
    literal: P<Node>,
    checker: &mut Checker,
) -> Vec<P<Node>> {
    let key_types: Vec<P<Type>> = if literal.kind() == Kind::NumericLiteral {
        vec![checker.number_type, checker.string_type]
    } else {
        vec![checker.string_type]
    };
    for key_type in key_types {
        if let Some(index_info) = checker.get_index_info_of_type_exported(object_type, key_type) {
            if let Some(declaration) = index_info.declaration() {
                return vec![declaration];
            }
            let symbol =
                object_type.alias().and_then(|a| a.symbol()).or_else(|| object_type.symbol());
            if let Some(sym) = symbol {
                return sym.declarations().to_vec();
            }
            return Vec::new();
        }
    }
    Vec::new()
}
