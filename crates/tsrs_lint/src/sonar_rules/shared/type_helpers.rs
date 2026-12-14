//! Type-checker helpers ported from `internal/sonar/type.go`.

use tsrs_ast::{Kind, Node};
use tsrs_checker::{Checker, LiteralValue, Signature, Type, TypeFlags};
use tsrs_core::P;

use crate::rule::RuleContext;

use super::ast::get_variable_from_scope;
use super::scope::{get_scope, get_scope_manager};

const TYPED_ARRAY_TYPES: &[&str] = &[
    "Int8Array",
    "Uint8Array",
    "Uint8ClampedArray",
    "Int16Array",
    "Uint16Array",
    "Int32Array",
    "Uint32Array",
    "Float32Array",
    "Float64Array",
    "BigInt64Array",
    "BigUint64Array",
];

/// `isArray(node, services)`.
pub fn is_array(ctx: &mut RuleContext<'_>, node: P<Node>) -> bool {
    let t = get_type_from_tree_node(ctx, node);
    t.symbol().is_some_and(|s| s.name() == "Array")
}

/// `isTypedArray(node, services)`.
pub fn is_typed_array(ctx: &mut RuleContext<'_>, node: P<Node>) -> bool {
    let t = get_type_from_tree_node(ctx, node);
    t.symbol().is_some_and(|s| TYPED_ARRAY_TYPES.contains(&s.name()))
}

/// `isThenable(node, services)`.
pub fn is_thenable(ctx: &mut RuleContext<'_>, node: P<Node>) -> bool {
    let t = ctx.checker.get_type_at_location(node);
    has_then_method(t, ctx.checker)
}

/// `isString(node, services)`.
pub fn is_string(ctx: &mut RuleContext<'_>, node: P<Node>) -> bool {
    ctx.checker.get_type_at_location(node).flags().intersects(TypeFlags::StringLike)
}

/// `isNumber(node, services)`.
pub fn is_number(ctx: &mut RuleContext<'_>, node: P<Node>) -> bool {
    ctx.checker.get_type_at_location(node).flags().intersects(TypeFlags::NumberLike)
}

/// `isBigIntType(type)`.
pub fn is_bigint_type(t: P<Type>) -> bool {
    t.flags().intersects(TypeFlags::BigIntLike)
}

/// `isNumberType(type)`.
pub fn is_number_type(t: P<Type>) -> bool {
    t.flags().intersects(TypeFlags::NumberLike)
}

/// `isStringType(type)`.
pub fn is_string_type(t: P<Type>) -> bool {
    t.flags().intersects(TypeFlags::StringLike)
        || t.symbol().is_some_and(|s| s.name() == "String")
}

/// `isThenableOrThenableUnion(node, services)`.
pub fn is_thenable_or_thenable_union(ctx: &mut RuleContext<'_>, node: P<Node>) -> bool {
    let t = get_type_from_tree_node(ctx, node);
    if t.flags().intersects(TypeFlags::Union) {
        t.types().iter().any(|&member| has_then_method(member, ctx.checker))
    } else {
        has_then_method(t, ctx.checker)
    }
}

/// `hasThenMethod(type, checker)`.
pub fn has_then_method(t: P<Type>, checker: &mut Checker) -> bool {
    let Some(then_prop) = checker.get_property_of_type(t, "then") else {
        return false;
    };
    let then_type = checker.get_type_of_symbol(then_prop);
    !checker.get_call_signatures(then_type).is_empty()
}

/// `isAny(type)`: exact `any`.
pub fn is_any(t: P<Type>) -> bool {
    t.flags() == TypeFlags::Any
}

/// `isAnyOrUnknownType(type)`.
pub fn is_any_or_unknown_type(t: P<Type>) -> bool {
    t.flags().intersects(TypeFlags::Any | TypeFlags::Unknown)
}

/// `getTypeFromTreeNode(node, services)`.
pub fn get_type_from_tree_node(ctx: &mut RuleContext<'_>, node: P<Node>) -> P<Type> {
    ctx.checker.get_type_at_location(node)
}

/// `getTypeAsString(node, services)`.
pub fn get_type_as_string(ctx: &mut RuleContext<'_>, node: P<Node>) -> String {
    let t = get_type_from_tree_node(ctx, node);
    let base = ctx.checker.get_base_type_of_literal_type_exported(t);
    ctx.checker.type_to_string_exported(base)
}

/// `getSignatureFromCallee(node, services)`.
pub fn get_signature_from_callee(ctx: &mut RuleContext<'_>, node: P<Node>) -> P<Signature> {
    ctx.checker.get_resolved_signature_exported(node)
}

fn is_boolean_literal_type(t: P<Type>) -> bool {
    t.flags() == TypeFlags::BooleanLiteral
}

/// `isBooleanTrueType(type)`.
pub fn is_boolean_true_type(t: P<Type>) -> bool {
    if !is_boolean_literal_type(t) {
        return false;
    }
    matches!(t.as_literal_type().value(), Some(LiteralValue::Boolean(true)))
}

/// `isBooleanType(type)`.
pub fn is_boolean_type(t: P<Type>) -> bool {
    t.flags().intersects(TypeFlags::BooleanLike)
}

/// `isTypeAlias(node, context)`: plain identifier `TypeReference` (no type arguments) resolving
/// to a `TypeAliasDeclaration` declared in the file.
pub fn is_type_alias(ctx: &mut RuleContext<'_>, node: P<Node>) -> bool {
    if node.kind() != Kind::TypeReference {
        return false;
    }
    let reference = node.as_type_reference_node();
    if reference.type_name.kind() != Kind::Identifier
        || reference.type_arguments().is_some_and(|args| !args.nodes().is_empty())
    {
        return false;
    }
    let name = reference.type_name.text();
    if is_shadowed_by_type_parameter(node, name) {
        return false;
    }
    let scope_id = get_scope(ctx, node);
    let Some(var_id) = get_variable_from_scope(ctx, scope_id, name) else {
        return false;
    };
    let sm_rc = get_scope_manager(ctx);
    let sm = sm_rc.borrow();
    sm.var(var_id).defs.iter().any(|d| d.node.kind() == Kind::TypeAliasDeclaration)
}

fn is_shadowed_by_type_parameter(node: P<Node>, name: &str) -> bool {
    let mut ancestor = node.parent();
    while let Some(anc) = ancestor {
        if anc.kind() == Kind::MappedType {
            let tp = anc.as_mapped_type_node().type_parameter;
            if tp.name().is_some_and(|n| n.text() == name) {
                return true;
            }
        } else if matches!(
            anc.kind(),
            Kind::ClassDeclaration
                | Kind::ClassExpression
                | Kind::InterfaceDeclaration
                | Kind::TypeAliasDeclaration
        ) || anc.function_like_data().is_some()
        {
            for &param in anc.type_parameters() {
                if param.name().is_some_and(|n| n.text() == name) {
                    return true;
                }
            }
        }
        ancestor = anc.parent();
    }
    false
}
