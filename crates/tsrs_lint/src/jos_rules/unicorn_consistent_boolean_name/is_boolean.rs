//! Port of `is_boolean.go` for `unicorn-consistent-boolean-name`.
//!
//! Port of `utils/is-boolean.js` mapped to native `tsrs_ast` kinds and `tsrs_checker` types.

use rustc_hash::FxHashSet;
use tsrs_ast::{Kind, Node, NodeFlags, Symbol, SymbolFlags};
use tsrs_checker::{Type, TypeFlags};
use tsrs_core::P;

use crate::jos_rules::shared::unicorn_shared;
use crate::utils::union_type_parts;

use super::checks::ExprKind;
use super::expressions::{StaticValue, declared_type_of_name, format_number_key, static_value_of};
use super::jsdoc::{JsAnnotation, has_native_type_assertion, tag_annotation};
use super::jsdoc_type::{js_boolean_state, js_callable_return_type};
use super::node_types::STRING_SPEC;
use super::type_state::{
    expr_of, get_type_name, init_of, members_of, modifier_nodes, nullish_type_annotation,
    type_members,
};
use super::variables::{
    DefKind, Definition, ScopeVariable, is_assignment_operator, is_update_operator, reference_of,
    source_file_of, variable_scope_node,
};
use super::{BooleanState, Runner};

/// Upstream `booleanBinaryOperators`.
fn is_boolean_binary_operator(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::GreaterThanToken
            | Kind::GreaterThanEqualsToken
            | Kind::LessThanToken
            | Kind::LessThanEqualsToken
            | Kind::EqualsEqualsToken
            | Kind::EqualsEqualsEqualsToken
            | Kind::ExclamationEqualsToken
            | Kind::ExclamationEqualsEqualsToken
            | Kind::InKeyword
            | Kind::InstanceOfKeyword
    )
}

/// Upstream `unwrapTypeScriptExpression`: TS-only wrappers (`as`, `<T>`, `satisfies`, `!`) and parens.
pub(super) fn unwrap_type_script_expression(mut node: Option<P<Node>>) -> Option<P<Node>> {
    while let Some(current) = node {
        match current.kind() {
            Kind::AsExpression
            | Kind::TypeAssertionExpression
            | Kind::SatisfiesExpression
            | Kind::NonNullExpression
            | Kind::ParenthesizedExpression => {
                node = expr_of(current);
            }
            _ => return Some(current),
        }
    }
    None
}

/// `ESTree`'s `ChainExpression`: the outermost node of an optional chain.
fn is_chain_expression(node: P<Node>) -> bool {
    if !matches!(
        node.kind(),
        Kind::PropertyAccessExpression | Kind::ElementAccessExpression | Kind::CallExpression
    ) {
        return false;
    }
    if !node.flags().intersects(NodeFlags::OptionalChain) {
        return false;
    }
    let Some(parent) = node.parent() else {
        return true;
    };
    if matches!(
        parent.kind(),
        Kind::PropertyAccessExpression | Kind::ElementAccessExpression | Kind::CallExpression
    ) {
        return expr_of(parent) != Some(node)
            || !parent.flags().intersects(NodeFlags::OptionalChain);
    }
    true
}

/// Upstream `unwrapChainAndTypeScriptExpression`.
fn unwrap_chain_and_type_script_expression(node: Option<P<Node>>) -> Option<P<Node>> {
    unwrap_type_script_expression(node)
}

/// `ESTree` `node.typeAnnotation`: a declared binding's type, or an assertion's type.
pub(super) fn type_annotation_of(node: P<Node>) -> Option<P<Node>> {
    match node.kind() {
        Kind::AsExpression | Kind::TypeAssertionExpression | Kind::SatisfiesExpression => {
            node.type_node()
        }
        Kind::Identifier => {
            let parent = node.parent()?;
            if matches!(
                parent.kind(),
                Kind::VariableDeclaration | Kind::Parameter | Kind::PropertyDeclaration
            ) && parent.name() == Some(node)
            {
                return parent.type_node();
            }
            None
        }
        _ => None,
    }
}

pub(super) fn is_logical_operator(kind: Kind) -> bool {
    matches!(kind, Kind::AmpersandAmpersandToken | Kind::BarBarToken | Kind::QuestionQuestionToken)
}

/// Upstream `getStablePropertyName` for a non-computed name or a static computed key.
fn stable_property_name(node: P<Node>, runner: &mut Runner<'_, '_>) -> String {
    if node.kind() == Kind::PropertyAccessExpression {
        return node.as_property_access_expression().name().text().to_owned();
    }
    if node.kind() != Kind::ElementAccessExpression {
        return String::new();
    }
    let arg = node.as_element_access_expression().argument_expression;
    let Some(value) = static_value_of(Some(arg), &mut FxHashSet::default(), runner) else {
        return String::new();
    };
    match value {
        StaticValue::String(s) => s,
        StaticValue::Number(n) => format_number_key(n),
        StaticValue::Bool(_) | StaticValue::Null => String::new(),
    }
}

/// Upstream `isFunctionTypeAnnotation`.
pub(super) fn is_function_type_annotation(
    node: Option<P<Node>>,
    runner: &mut Runner<'_, '_>,
) -> bool {
    let mut visited = FxHashSet::default();
    is_function_type_annotation_visited(node, runner, &mut visited)
}

fn is_function_type_annotation_visited(
    node: Option<P<Node>>,
    runner: &mut Runner<'_, '_>,
    visited: &mut FxHashSet<P<Symbol>>,
) -> bool {
    let Some(node) = node else {
        return false;
    };
    match node.kind() {
        Kind::ParenthesizedType => {
            is_function_type_annotation_visited(node.type_node(), runner, visited)
        }
        Kind::FunctionType => true,
        Kind::TypeLiteral => members_of(node).iter().any(|m| m.kind() == Kind::CallSignature),
        Kind::TypeReference => runner.is_function_type_reference(node, visited),
        Kind::UnionType => {
            let members: Vec<P<Node>> = type_members(node)
                .iter()
                .copied()
                .filter(|&m| !nullish_type_annotation(m))
                .collect();
            if members.is_empty() {
                return false;
            }
            members
                .into_iter()
                .all(|member| is_function_type_annotation_visited(Some(member), runner, visited))
        }
        _ => false,
    }
}

/// Upstream `getFunctionReturnExpression` (`utils/function-body.js`).
pub(super) fn function_return_expression(node: P<Node>) -> Option<P<Node>> {
    let body = node.body()?;
    if body.kind() != Kind::Block {
        return Some(body);
    }
    let statements = body.statements();
    if statements.len() == 1 && statements[0].kind() == Kind::ReturnStatement {
        return expr_of(statements[0]);
    }
    None
}

pub(super) fn has_async_modifier(node: P<Node>) -> bool {
    modifier_nodes(node).iter().any(|m| m.kind() == Kind::AsyncKeyword)
}

/// Upstream `getDefinitionInitializer` (`type-helpers.js`).
fn definition_initializer(definition: Definition) -> Option<P<Node>> {
    match definition.kind {
        DefKind::Variable => definition.node.and_then(init_of),
        DefKind::Parameter => {
            let param = definition.param?;
            param.parent()?;
            init_of(param)
        }
        DefKind::FunctionName | DefKind::Type | DefKind::Other => None,
    }
}

/// `variable.references.every(reference => !reference.isWrite() || reference.init)`.
fn all_references_writes_init(variable: &ScopeVariable) -> bool {
    variable.refs.iter().all(|r| !r.is_write || r.init)
}

fn all_references_not_write(variable: &ScopeVariable) -> bool {
    variable.refs.iter().all(|r| !r.is_write)
}

/// A `"use strict"` string statement leads the body.
fn has_use_strict_directive(node: P<Node>) -> bool {
    let statements = match node.kind() {
        Kind::SourceFile => node.as_source_file().statements.nodes(),
        Kind::Block => node.statements(),
        _ => match node.body() {
            Some(body) if body.kind() == Kind::Block => body.statements(),
            _ => return false,
        },
    };
    for &statement in statements {
        if statement.kind() != Kind::ExpressionStatement {
            return false;
        }
        let Some(expression) = expr_of(statement) else {
            return false;
        };
        if expression.kind() != Kind::StringLiteral {
            return false;
        }
        if expression.text() == "use strict" {
            return true;
        }
    }
    false
}

fn optional_binding(name: P<Node>) -> bool {
    name.parent().is_some_and(|parent| parent.question_token().is_some())
}

/// Upstream `isSimpleConstVariableDefinition`: a `const` declaration whose name is `definition.name`.
pub(super) fn is_simple_const_variable_definition(definition: Definition) -> bool {
    definition.kind == DefKind::Variable
        && definition.node.is_some_and(|decl| {
            decl.parent().is_some_and(|list| list.flags().intersects(NodeFlags::Const))
                && decl.name() == definition.name
        })
}

/// Upstream `getKnownLiteralExpressionKind`.
fn get_known_literal_expression_kind(node: P<Node>) -> ExprKind {
    match node.kind() {
        Kind::StringLiteral | Kind::NoSubstitutionTemplateLiteral => ExprKind::String,
        Kind::RegularExpressionLiteral => ExprKind::Regexp,
        _ => ExprKind::None,
    }
}

/// `typedArray.includes(name)` (`shared/typed-array.js`).
pub(super) fn typed_array_name(name: &str) -> bool {
    matches!(
        name,
        "Int8Array"
            | "Uint8Array"
            | "Uint8ClampedArray"
            | "Int16Array"
            | "Uint16Array"
            | "Int32Array"
            | "Uint32Array"
            | "Float32Array"
            | "Float64Array"
            | "BigInt64Array"
            | "BigUint64Array"
            | "Float16Array"
    )
}

fn is_ecma_script_builtin_global(name: &str) -> bool {
    matches!(
        name,
        "Array"
            | "ArrayBuffer"
            | "Atomics"
            | "Boolean"
            | "Error"
            | "Number"
            | "Object"
            | "Reflect"
            | "globalThis"
            | "isFinite"
            | "isNaN"
    )
}

/// `ESTree` `callee.object` for a member callee.
fn callee_object(callee: P<Node>) -> Option<P<Node>> {
    if matches!(callee.kind(), Kind::PropertyAccessExpression | Kind::ElementAccessExpression) {
        expr_of(callee)
    } else {
        None
    }
}

/// `ESTree` `node.generator` as the asterisk token: function declarations, expressions, and methods.
pub(super) fn generator_token(node: P<Node>) -> Option<P<Node>> {
    match node.kind() {
        Kind::FunctionDeclaration => node.as_function_declaration().asterisk_token(),
        Kind::FunctionExpression => node.as_function_expression().asterisk_token(),
        Kind::MethodDeclaration => node.as_method_declaration().asterisk_token(),
        _ => None,
    }
}

impl Runner<'_, '_> {
    /// Upstream `getJSDocumentTypeAnnotation` for a node.
    fn jsdoc_type_annotation(&mut self, node: P<Node>) -> Option<JsAnnotation> {
        if node.kind() == Kind::Identifier {
            return self.jsdoc_declaration_annotation(Some(node));
        }
        tag_annotation(&self.documentation_tags(&[node]), |tag| tag.name == "type")
    }

    /// Upstream `isBooleanStaticValue`.
    fn is_boolean_static_value(&mut self, node: P<Node>) -> bool {
        match node.kind() {
            Kind::TrueKeyword | Kind::FalseKeyword => return true,
            Kind::ArrayLiteralExpression
            | Kind::ArrowFunction
            | Kind::ClassExpression
            | Kind::FunctionExpression
            | Kind::NewExpression
            | Kind::ObjectLiteralExpression
            | Kind::TaggedTemplateExpression
            | Kind::TemplateExpression
            | Kind::NoSubstitutionTemplateLiteral => return false,
            _ => {}
        }
        matches!(
            static_value_of(Some(node), &mut FxHashSet::default(), self),
            Some(StaticValue::Bool(_))
        )
    }

    /// Upstream `isBooleanTypeScriptType`.
    fn is_boolean_type_script_type(&mut self, t: P<Type>) -> bool {
        if t.is_union() {
            return union_type_parts(&t).iter().all(|&part| self.is_boolean_type_script_type(part));
        }
        if let Some(constraint) = self.ctx.checker.get_base_constraint_of_type(t)
            && constraint != t
        {
            return self.is_boolean_type_script_type(constraint);
        }
        t.flags().intersects(TypeFlags::BooleanLike)
            && matches!(
                self.ctx.checker.type_to_string_exported(t).as_str(),
                "boolean" | "true" | "false"
            )
    }

    /// Upstream `hasStrictNullChecks`, evaluated on the program's effective options.
    fn has_strict_null_checks(&self) -> bool {
        let options = self.ctx.program.options();
        options.get_strict_option_value(options.strict_null_checks)
    }

    /// Upstream `hasBooleanType`.
    fn has_boolean_type(&mut self, node: P<Node>) -> bool {
        let t = self.type_of(node);
        self.is_boolean_type_script_type(t) && !self.is_known_non_boolean(node)
    }

    /// Upstream `isKnownNonBoolean`: the checker type is `Array`, `ReadonlyArray`, `Promise`,
    /// or `PromiseLike`.
    fn is_known_non_boolean(&mut self, node: P<Node>) -> bool {
        let t = self.type_of(node);
        t.symbol().is_some_and(|sym| {
            matches!(sym.name(), "Array" | "ReadonlyArray" | "Promise" | "PromiseLike")
        })
    }

    /// Upstream `isBooleanTypeInformation`.
    fn is_boolean_type_information(&mut self, node: P<Node>) -> bool {
        if !self.has_boolean_type(node) {
            return false;
        }
        let operand =
            if node.kind() == Kind::AwaitExpression { expr_of(node).unwrap_or(node) } else { node };
        let binding = if operand.kind() == Kind::BinaryExpression
            && is_logical_operator(operand.as_binary_expression().operator_token.kind())
        {
            unwrap_chain_and_type_script_expression(Some(operand.as_binary_expression().left))
                .unwrap_or(operand)
        } else {
            operand
        };
        if binding.kind() == Kind::Identifier {
            let symbol = unicorn_shared::symbol_of_identifier(self.ctx.checker, binding);
            // TypeScript can retain a narrowed type across a call that writes to the binding.
            if let Some(sym) = symbol {
                let decl_scope = sym.value_declaration().and_then(variable_scope_node);
                for ref_node in self.references(sym) {
                    if reference_of(ref_node).is_write
                        && variable_scope_node(ref_node) != decl_scope
                    {
                        return false;
                    }
                }
            }
            if binding == operand && !self.has_strict_null_checks() {
                let annotation = self.jsdoc_type_annotation(binding);
                return !self.variable_has_nullable_definition(symbol)
                    && !annotation.as_ref().is_some_and(|ann| {
                        js_boolean_state(ann, true, true) == BooleanState::Boolean
                    });
            }
        }
        if !matches!(binding.kind(), Kind::PropertyAccessExpression | Kind::ElementAccessExpression)
        {
            return true;
        }
        self.has_boolean_property_type(node, binding)
    }

    /// A definition that is optional or annotated with a nullish type.
    fn variable_has_nullable_definition(&mut self, symbol: Option<P<Symbol>>) -> bool {
        let Some(symbol) = symbol else {
            return false;
        };
        for &declaration in symbol.declarations() {
            if declaration.kind() == Kind::Parameter && declaration.question_token().is_some() {
                return true;
            }
            if let Some(type_node) = declaration.type_node()
                && self.has_nullish_type_annotation(Some(type_node), &mut FxHashSet::default())
            {
                return true;
            }
        }
        false
    }

    /// Upstream `hasBooleanPropertyType`.
    fn has_boolean_property_type(&mut self, expression: P<Node>, operand: P<Node>) -> bool {
        let strict = self.has_strict_null_checks();
        let has_fallback = expression.kind() == Kind::BinaryExpression
            && is_logical_operator(expression.as_binary_expression().operator_token.kind());

        let name = stable_property_name(operand, self);
        if name.is_empty() {
            return false;
        }
        let Some(receiver) = unwrap_type_script_expression(expr_of(operand)) else {
            return false;
        };
        if matches!(receiver.kind(), Kind::PropertyAccessExpression | Kind::ElementAccessExpression)
            || is_chain_expression(receiver)
        {
            return false;
        }
        let mut receiver_type = if receiver.kind() == Kind::Identifier {
            unicorn_shared::symbol_of_identifier(self.ctx.checker, receiver)
                .map(|sym| self.ctx.checker.get_type_of_symbol(sym))
        } else {
            None
        }
        .unwrap_or_else(|| self.type_of(receiver));
        if has_fallback {
            receiver_type = self.ctx.checker.get_non_nullable_type(receiver_type);
        }
        receiver_type = self.ctx.checker.get_apparent_type(receiver_type);
        let receiver_types: Vec<P<Type>> = union_type_parts(&receiver_type).to_vec();
        for t in receiver_types {
            let prop = self.ctx.checker.get_property_of_type(t, &name);
            if !self.is_known_boolean_property(prop, expression, strict, has_fallback) {
                return false;
            }
        }
        true
    }

    fn is_known_boolean_property(
        &mut self,
        property: Option<P<Symbol>>,
        expression: P<Node>,
        strict: bool,
        has_fallback: bool,
    ) -> bool {
        let Some(property) = property else {
            return false;
        };
        if !has_fallback && property.flags().intersects(SymbolFlags::Optional) {
            return false;
        }
        if strict {
            let t = self.ctx.checker.get_type_of_symbol(property);
            let t = if expression.kind() == Kind::AwaitExpression {
                let Some(promised) = self.promised_type_of(t) else {
                    return false;
                };
                promised
            } else if has_fallback {
                self.ctx.checker.get_non_nullable_type(t)
            } else {
                t
            };
            return self.is_boolean_type_script_type(t);
        }
        let Some(declaration) = property.value_declaration() else {
            return false;
        };
        let Some(type_node) = declaration.type_node() else {
            return false;
        };
        if source_file_of(declaration) != Some(self.file()) {
            return false;
        }
        self.is_boolean_type_annotation(Some(type_node), &mut FxHashSet::default())
    }

    /// Upstream `isBooleanTypeAnnotation`.
    pub(super) fn is_boolean_type_annotation(
        &mut self,
        node: Option<P<Node>>,
        visited: &mut FxHashSet<P<Symbol>>,
    ) -> bool {
        let Some(node) = node else {
            return false;
        };
        match node.kind() {
            Kind::ParenthesizedType => self.is_boolean_type_annotation(node.type_node(), visited),
            Kind::BooleanKeyword => true,
            Kind::LiteralType => matches!(
                node.as_literal_type_node().literal.kind(),
                Kind::TrueKeyword | Kind::FalseKeyword
            ),
            Kind::TypeReference => self.is_boolean_type_reference(node, visited),
            Kind::TypePredicate => node.as_type_predicate_node().asserts_modifier.is_none(),
            Kind::UnionType => type_members(node)
                .iter()
                .all(|&member| self.is_boolean_type_annotation(Some(member), visited)),
            _ => false,
        }
    }

    /// Upstream `isTypeReference`: the first type definition of a plain identifier reference is
    /// judged by `predicate`. `visited` breaks cycles between aliases.
    fn is_type_reference(
        &mut self,
        node: P<Node>,
        visited: &mut FxHashSet<P<Symbol>>,
        predicate: impl FnOnce(&mut Self, P<Node>, &mut FxHashSet<P<Symbol>>) -> bool,
    ) -> bool {
        if node.kind() != Kind::TypeReference {
            return false;
        }
        let type_name = node.as_type_reference_node().type_name;
        if type_name.kind() != Kind::Identifier {
            return false;
        }
        let name = get_type_name(Some(type_name));
        let Some(symbol) =
            self.ctx.checker.resolve_name_exported(&name, Some(node), SymbolFlags::Type, false)
        else {
            return false;
        };
        if !visited.insert(symbol) {
            return false;
        }
        let definitions = self.type_definitions(&name, Some(node));
        let result = definitions
            .first()
            .copied()
            .is_some_and(|definition| predicate(self, definition, visited));
        visited.remove(&symbol);
        result
    }

    /// Alias branch of upstream `isBooleanTypeReference`.
    fn is_boolean_type_reference(
        &mut self,
        node: P<Node>,
        visited: &mut FxHashSet<P<Symbol>>,
    ) -> bool {
        self.is_type_reference(node, visited, |runner, definition, visited| {
            definition.kind() == Kind::TypeAliasDeclaration
                && runner.is_boolean_type_annotation(definition.type_node(), visited)
        })
    }

    /// Upstream `hasNullishTypeAnnotation`.
    fn has_nullish_type_annotation(
        &mut self,
        node: Option<P<Node>>,
        visited: &mut FxHashSet<P<Symbol>>,
    ) -> bool {
        let Some(node) = node else {
            return false;
        };
        match node.kind() {
            Kind::ParenthesizedType => self.has_nullish_type_annotation(node.type_node(), visited),
            Kind::UnionType => type_members(node)
                .iter()
                .any(|&member| self.has_nullish_type_annotation(Some(member), visited)),
            Kind::TypeReference => self.is_type_reference(node, visited, |runner, def, visited| {
                def.kind() == Kind::TypeAliasDeclaration
                    && runner.has_nullish_type_annotation(def.type_node(), visited)
            }),
            Kind::LiteralType => node.as_literal_type_node().literal.kind() == Kind::NullKeyword,
            _ => nullish_type_annotation(node) || node.kind() == Kind::VoidKeyword,
        }
    }

    /// Upstream `isFunctionTypeReference`.
    fn is_function_type_reference(
        &mut self,
        node: P<Node>,
        visited: &mut FxHashSet<P<Symbol>>,
    ) -> bool {
        self.is_type_reference(node, visited, |runner, definition, visited| {
            if definition.kind() == Kind::TypeAliasDeclaration {
                return is_function_type_annotation_visited(
                    definition.type_node(),
                    runner,
                    visited,
                );
            }
            if definition.kind() == Kind::InterfaceDeclaration {
                return members_of(definition).iter().any(|m| m.kind() == Kind::CallSignature);
            }
            false
        })
    }

    /// Upstream `isBooleanFunctionTypeAnnotation`.
    pub(super) fn is_boolean_function_type_annotation(
        &mut self,
        node: Option<P<Node>>,
        visited: &mut FxHashSet<P<Symbol>>,
    ) -> bool {
        let Some(node) = node else {
            return false;
        };
        match node.kind() {
            Kind::ParenthesizedType => {
                self.is_boolean_function_type_annotation(node.type_node(), visited)
            }
            Kind::FunctionType => self.is_boolean_type_annotation(node.type_node(), visited),
            Kind::TypeLiteral => self.is_boolean_call_signature_members(members_of(node), visited),
            Kind::TypeReference => self.is_type_reference(node, visited, |runner, def, visited| {
                if def.kind() == Kind::TypeAliasDeclaration {
                    return runner.is_boolean_function_type_annotation(def.type_node(), visited);
                }
                def.kind() == Kind::InterfaceDeclaration
                    && runner.is_boolean_call_signature_members(members_of(def), visited)
            }),
            Kind::UnionType => type_members(node)
                .iter()
                .all(|&member| self.is_boolean_function_type_annotation(Some(member), visited)),
            _ => false,
        }
    }

    /// Upstream `isBooleanCallSignatureMembers`.
    fn is_boolean_call_signature_members(
        &mut self,
        members: &[P<Node>],
        visited: &mut FxHashSet<P<Symbol>>,
    ) -> bool {
        let mut count = 0usize;
        for &member in members {
            if member.kind() != Kind::CallSignature {
                continue;
            }
            count += 1;
            if !self.is_boolean_type_annotation(member.type_node(), visited) {
                return false;
            }
        }
        count > 0
    }

    /// Upstream `isBooleanFunction` (function-level).
    pub(super) fn is_boolean_function(
        &mut self,
        node: P<Node>,
        visited: &mut FxHashSet<P<Symbol>>,
    ) -> bool {
        if generator_token(node).is_some() || has_async_modifier(node) {
            return false;
        }
        if let Some(annotation) = self.jsdoc_return_annotation(node) {
            return js_boolean_state(&annotation, false, false) == BooleanState::Boolean;
        }
        if self.is_boolean_type_annotation(node.type_node(), visited) {
            return true;
        }
        if node.body().is_none() {
            return false;
        }
        self.is_boolean_expression(function_return_expression(node), visited)
    }

    fn jsdoc_return_annotation(&self, node: P<Node>) -> Option<JsAnnotation> {
        self.return_annotation(node)
    }

    /// Upstream `isBooleanFunctionReference`.
    pub(super) fn is_boolean_function_reference(
        &mut self,
        node: Option<P<Node>>,
        visited: &mut FxHashSet<P<Symbol>>,
    ) -> bool {
        let Some(node) = node else {
            return false;
        };
        if node.kind() != Kind::Identifier {
            return false;
        }
        let Some(variable) = self.variable_of(node) else {
            return false;
        };
        if !visited.insert(variable.symbol) {
            return false;
        }

        let is_boolean = if variable.defs.len() > 1
            && self.has_stable_function_name_definitions(&variable)
        {
            let overloads: Vec<Definition> = variable
                .defs
                .iter()
                .copied()
                .filter(|d| {
                    d.node.is_some_and(|n| {
                        n.kind() == Kind::FunctionDeclaration && n.body().is_none()
                    })
                })
                .collect();
            let function_definitions =
                if overloads.is_empty() { variable.defs.as_slice() } else { overloads.as_slice() };
            all_references_not_write(&variable)
                && function_definitions
                    .iter()
                    .all(|d| d.node.is_some_and(|n| self.is_boolean_function(n, visited)))
        } else if variable.defs.len() == 1 {
            self.is_boolean_function_reference_single(variable.defs[0], &variable, visited)
        } else {
            false
        };

        visited.remove(&variable.symbol);
        is_boolean
    }

    /// Single-definition branch of upstream `isBooleanFunctionReference`.
    fn is_boolean_function_reference_single(
        &mut self,
        definition: Definition,
        variable: &ScopeVariable,
        visited: &mut FxHashSet<P<Symbol>>,
    ) -> bool {
        if let Some(annotation) = self.definition_type_tag(definition) {
            let initializer = definition_initializer(definition);
            let value = unwrap_type_script_expression(initializer);
            let return_type = annotation.typ.as_ref().and_then(js_callable_return_type);
            if value.is_some_and(|v| generator_token(v).is_some() || has_async_modifier(v)) {
                return false;
            }
            if definition.kind == DefKind::Parameter
                && value.is_some_and(|v| {
                    v.type_node().is_some() || has_native_type_assertion(initializer)
                })
            {
                return false;
            }
            if !all_references_writes_init(variable) {
                return false;
            }
            if let Some(val_type) = value.and_then(|v| v.type_node()) {
                return self.is_boolean_type_annotation(Some(val_type), &mut FxHashSet::default());
            }
            return !annotation.optional
                && return_type.is_some()
                && js_boolean_state(
                    &JsAnnotation { typ: return_type, optional: false, name_range: None },
                    false,
                    false,
                ) == BooleanState::Boolean;
        }
        if let Some(type_node) = declared_type_of_name(definition.name) {
            return self
                .is_boolean_function_type_annotation(Some(type_node), &mut FxHashSet::default());
        }
        let mut function_node = None;
        if self.has_stable_function_name_definitions(variable) {
            if all_references_not_write(variable) {
                function_node = definition.node;
            }
        } else if definition.kind == DefKind::Variable
            && let Some(decl_node) = definition.node
            && decl_node.name() == definition.name
            && all_references_writes_init(variable)
        {
            let mut initializer = init_of(decl_node);
            while let Some(init) = initializer {
                if !matches!(init.kind(), Kind::SatisfiesExpression | Kind::NonNullExpression) {
                    break;
                }
                initializer = expr_of(init);
            }
            if let Some(init) = initializer
                && matches!(init.kind(), Kind::ArrowFunction | Kind::FunctionExpression)
            {
                function_node = Some(init);
            }
        }
        let Some(function_node) = function_node else {
            return false;
        };
        (function_node.type_node().is_none()
            || self
                .is_boolean_type_annotation(function_node.type_node(), &mut FxHashSet::default()))
            && self.is_boolean_function(function_node, visited)
    }

    /// Upstream `hasStableFunctionNameDefinitions`.
    fn has_stable_function_name_definitions(&self, variable: &ScopeVariable) -> bool {
        if variable.defs.is_empty()
            || !variable.defs.iter().all(|d| d.kind == DefKind::FunctionName)
        {
            return false;
        }
        let Some(declaration) = variable.defs[0].node else {
            return false;
        };
        if declaration.parent().is_some_and(|p| p.kind() == Kind::SourceFile) {
            return true;
        }
        self.is_strict_code(declaration)
    }

    fn is_external_module(&self) -> bool {
        self.file().external_module_indicator().is_some()
    }

    /// The node is in strict mode code: a module, a class body, or under a `"use strict"` directive.
    fn is_strict_code(&self, node: P<Node>) -> bool {
        if self.is_external_module() {
            return true;
        }
        let mut current = node.parent();
        while let Some(ancestor) = current {
            match ancestor.kind() {
                Kind::ClassDeclaration | Kind::ClassExpression => return true,
                Kind::SourceFile
                | Kind::Block
                | Kind::FunctionDeclaration
                | Kind::FunctionExpression
                | Kind::ArrowFunction
                | Kind::MethodDeclaration
                    if has_use_strict_directive(ancestor) =>
                {
                    return true;
                }
                _ => {}
            }
            current = ancestor.parent();
        }
        false
    }

    /// Upstream `isBooleanVariable` (`is-boolean.js`): a variable whose binding value is boolean.
    fn is_boolean_variable_value(
        &mut self,
        variable: Option<&ScopeVariable>,
        visited: &mut FxHashSet<P<Symbol>>,
    ) -> bool {
        let Some(variable) = variable else {
            return false;
        };
        if variable.defs.len() != 1 || !visited.insert(variable.symbol) {
            return false;
        }
        let definition = variable.defs[0];
        let result = if definition.kind == DefKind::Variable
            && let Some(def_name) = definition.name
            && let Some(parent) = def_name.parent()
            && let Some(type_node) = parent.type_node()
        {
            !optional_binding(def_name)
                && self.is_boolean_type_annotation(Some(type_node), &mut FxHashSet::default())
        } else if definition.kind == DefKind::Variable
            && is_simple_const_variable_definition(definition)
        {
            self.is_boolean_expression(definition.node.and_then(init_of), visited)
        } else {
            false
        };
        visited.remove(&variable.symbol);
        result
    }

    /// Upstream `isBooleanIdentifier`.
    fn is_boolean_identifier(&mut self, node: P<Node>, visited: &mut FxHashSet<P<Symbol>>) -> bool {
        let variable = self.variable_of(node);
        self.is_boolean_variable_value(variable.as_deref(), visited)
            || self.is_boolean_type_information(node)
    }

    /// Upstream `isBooleanTypeScriptExpression`.
    fn is_boolean_type_script_expression(
        &mut self,
        node: P<Node>,
        visited: &mut FxHashSet<P<Symbol>>,
    ) -> bool {
        let annotation = type_annotation_of(node);
        if self.is_boolean_type_annotation(annotation, &mut FxHashSet::default()) {
            return true;
        }
        if (node.kind() == Kind::SatisfiesExpression
            || annotation
                .is_some_and(|a| matches!(a.kind(), Kind::AnyKeyword | Kind::UnknownKeyword)))
            && self.is_boolean_expression(expr_of(node), visited)
        {
            return true;
        }
        self.is_boolean_type_information(node)
    }

    /// Upstream `getKnownConstructorExpressionKind`.
    fn get_known_constructor_expression_kind(&mut self, node: P<Node>) -> ExprKind {
        let Some(callee) = expr_of(node) else {
            return ExprKind::None;
        };
        if callee.kind() != Kind::Identifier
            || !unicorn_shared::is_global_reference(self.ctx.checker, callee)
        {
            return ExprKind::None;
        }
        match callee.text() {
            "RegExp" => ExprKind::Regexp,
            name if name == "Array" || typed_array_name(name) => ExprKind::Array,
            "Map" | "WeakMap" | "URLSearchParams" | "Headers" | "FormData" => ExprKind::Keyed,
            "Set" => ExprKind::Set,
            "WeakSet" => ExprKind::WeakSet,
            _ => ExprKind::None,
        }
    }

    /// Upstream `getConstVariableInitializer`: the initializer of an identifier that names a
    /// single `const` variable.
    pub(super) fn const_variable_initializer(&mut self, node: P<Node>) -> Option<P<Node>> {
        if node.kind() != Kind::Identifier {
            return None;
        }
        let variable = self.variable_of(node)?;
        if variable.defs.len() != 1 {
            return None;
        }
        let definition = variable.defs[0];
        if definition.kind != DefKind::Variable {
            return None;
        }
        let decl = definition.node?;
        if !decl.parent().is_some_and(|list| list.flags().intersects(NodeFlags::Const)) {
            return None;
        }
        init_of(decl)
    }

    /// Upstream `getTypeCheckedExpressionKind`: array, keyed collection, regexp, set, string,
    /// weak set, in that order.
    fn get_type_checked_expression_kind(&mut self, node: P<Node>) -> ExprKind {
        if self.is_indexed_collection_expr(Some(node)) {
            return ExprKind::Array;
        }
        match self.checker_kind(node) {
            kind @ (ExprKind::Keyed | ExprKind::Regexp | ExprKind::Set | ExprKind::WeakSet) => {
                return kind;
            }
            ExprKind::None | ExprKind::Array | ExprKind::String => {}
        }
        let mut visited = FxHashSet::default();
        if self.is_string_with(Some(node), &STRING_SPEC, &mut visited) {
            return ExprKind::String;
        }
        ExprKind::None
    }

    /// Upstream `getKnownIdentifierExpressionKind`.
    fn get_known_identifier_expression_kind(
        &mut self,
        node: P<Node>,
        visited: &mut FxHashSet<P<Symbol>>,
    ) -> ExprKind {
        let kind = self.get_type_checked_expression_kind(node);
        if kind != ExprKind::None {
            return kind;
        }
        if self.jsdoc_type_annotation(node).is_some() {
            return ExprKind::None;
        }
        let Some(variable) = self.variable_of(node) else {
            return ExprKind::None;
        };
        if variable.defs.len() != 1
            || !is_simple_const_variable_definition(variable.defs[0])
            || !visited.insert(variable.symbol)
        {
            return ExprKind::None;
        }
        let result =
            self.get_known_expression_kind(variable.defs[0].node.and_then(init_of), visited);
        visited.remove(&variable.symbol);
        result
    }

    /// Upstream `getKnownExpressionKind`.
    fn get_known_expression_kind(
        &mut self,
        node: Option<P<Node>>,
        visited: &mut FxHashSet<P<Symbol>>,
    ) -> ExprKind {
        let Some(node) = node else {
            return ExprKind::None;
        };
        match node.kind() {
            Kind::ArrayLiteralExpression => ExprKind::Array,
            Kind::StringLiteral
            | Kind::NoSubstitutionTemplateLiteral
            | Kind::RegularExpressionLiteral => get_known_literal_expression_kind(node),
            Kind::TemplateExpression => ExprKind::String,
            Kind::NewExpression => {
                let kind = self.get_known_constructor_expression_kind(node);
                if kind == ExprKind::None {
                    self.get_type_checked_expression_kind(node)
                } else {
                    kind
                }
            }
            Kind::Identifier => self.get_known_identifier_expression_kind(node, visited),
            Kind::ParenthesizedExpression | Kind::NonNullExpression | Kind::SatisfiesExpression => {
                self.get_known_expression_kind(expr_of(node), visited)
            }
            _ => self.get_type_checked_expression_kind(node),
        }
    }

    /// Upstream `isKnownBooleanFunctionReference`.
    fn is_known_boolean_function_reference(&mut self, node: P<Node>) -> bool {
        match node.kind() {
            Kind::Identifier => {
                matches!(node.text(), "Boolean" | "isFinite" | "isNaN")
                    && unicorn_shared::is_global_reference(self.ctx.checker, node)
            }
            Kind::PropertyAccessExpression => {
                let access = node.as_property_access_expression();
                let object = access.expression;
                if object.kind() != Kind::Identifier
                    || !unicorn_shared::is_global_reference(self.ctx.checker, object)
                {
                    return false;
                }
                if unicorn_shared::symbol_of_identifier(self.ctx.checker, object).is_none()
                    && !is_ecma_script_builtin_global(object.text())
                {
                    return false;
                }
                let method = access.name().text();
                match object.text() {
                    "globalThis" => matches!(method, "Boolean" | "isFinite" | "isNaN"),
                    "Array" => method == "isArray",
                    "ArrayBuffer" => method == "isView",
                    "Atomics" => method == "isLockFree",
                    "Error" => method == "isError",
                    "Number" => {
                        matches!(method, "isFinite" | "isInteger" | "isNaN" | "isSafeInteger")
                    }
                    "Object" => {
                        matches!(method, "hasOwn" | "is" | "isExtensible" | "isFrozen" | "isSealed")
                    }
                    "Reflect" => matches!(
                        method,
                        "defineProperty"
                            | "deleteProperty"
                            | "has"
                            | "isExtensible"
                            | "preventExtensions"
                            | "set"
                            | "setPrototypeOf"
                    ),
                    "URL" => method == "canParse",
                    _ => false,
                }
            }
            _ => false,
        }
    }

    /// Upstream `isKnownBooleanInstanceMethodCall`.
    fn is_known_boolean_instance_method_call(
        &mut self,
        callee: P<Node>,
        receiver: Option<P<Node>>,
    ) -> bool {
        if !matches!(callee.kind(), Kind::PropertyAccessExpression | Kind::ElementAccessExpression)
        {
            return false;
        }
        let Some(receiver) = receiver else {
            return false;
        };
        let method = stable_property_name(callee, self);
        if method == "delete" {
            return self.is_mutable_keyed_collection(receiver);
        }
        match self.get_known_expression_kind(Some(receiver), &mut FxHashSet::default()) {
            ExprKind::Array => matches!(method.as_str(), "every" | "includes" | "some"),
            ExprKind::Keyed | ExprKind::WeakSet => method == "has",
            ExprKind::Regexp => method == "test",
            ExprKind::Set => {
                matches!(method.as_str(), "has" | "isDisjointFrom" | "isSubsetOf" | "isSupersetOf")
            }
            ExprKind::String => {
                matches!(method.as_str(), "endsWith" | "includes" | "isWellFormed" | "startsWith")
            }
            ExprKind::None => false,
        }
    }

    /// Upstream `isMutableKeyedCollection`: `Map`, `Set`, `WeakMap`, `WeakSet` (not readonly).
    fn is_mutable_keyed_collection(&mut self, receiver: P<Node>) -> bool {
        if self.jsdoc_matches(receiver, &["Map", "Set", "WeakMap", "WeakSet"]) {
            return true;
        }
        matches!(self.checker_kind(receiver), ExprKind::Keyed | ExprKind::Set | ExprKind::WeakSet)
    }

    /// Upstream `isKnownBooleanPropertyRead`.
    fn is_known_boolean_property_read(&mut self, node: P<Node>, receiver: Option<P<Node>>) -> bool {
        if !matches!(node.kind(), Kind::PropertyAccessExpression | Kind::ElementAccessExpression) {
            return false;
        }
        let Some(receiver) = receiver else {
            return false;
        };
        if self.get_known_expression_kind(Some(receiver), &mut FxHashSet::default())
            != ExprKind::Regexp
        {
            return false;
        }
        matches!(
            stable_property_name(node, self).as_str(),
            "dotAll"
                | "global"
                | "hasIndices"
                | "ignoreCase"
                | "multiline"
                | "sticky"
                | "unicode"
                | "unicodeSets"
        )
    }

    /// Upstream `isBooleanExpressionBySyntax`. Returns `None` where upstream returns `undefined`.
    fn is_boolean_expression_by_syntax(
        &mut self,
        node: P<Node>,
        visited: &mut FxHashSet<P<Symbol>>,
    ) -> Option<bool> {
        match node.kind() {
            Kind::Identifier => Some(self.is_boolean_identifier(node, visited)),
            Kind::PrefixUnaryExpression => {
                if is_update_operator(node) {
                    return Some(false);
                }
                Some(node.as_prefix_unary_expression().operator == Kind::ExclamationToken)
            }
            Kind::TypeOfExpression | Kind::VoidExpression | Kind::PostfixUnaryExpression => {
                Some(false)
            }
            Kind::DeleteExpression => Some(true),
            Kind::BinaryExpression => {
                let binary = node.as_binary_expression();
                let op = binary.operator_token.kind();
                if is_logical_operator(op) {
                    return Some(
                        self.is_boolean_expression(Some(binary.left), visited)
                            && self.is_boolean_expression(Some(binary.right()), visited),
                    );
                }
                if op == Kind::CommaToken {
                    return Some(self.is_boolean_expression(Some(binary.right()), visited));
                }
                if is_assignment_operator(op) {
                    return Some(
                        op == Kind::EqualsToken
                            && self.is_boolean_expression(Some(binary.right()), visited),
                    );
                }
                Some(is_boolean_binary_operator(op))
            }
            Kind::ConditionalExpression => {
                let cond = node.as_conditional_expression();
                Some(
                    self.is_boolean_expression(Some(cond.when_true), visited)
                        && self.is_boolean_expression(Some(cond.when_false), visited),
                )
            }
            Kind::AsExpression | Kind::TypeAssertionExpression | Kind::SatisfiesExpression => {
                Some(self.is_boolean_type_script_expression(node, visited))
            }
            Kind::CallExpression => {
                let callee = node.as_call_expression().expression;
                Some(
                    self.is_known_boolean_function_reference(callee)
                        || self
                            .is_known_boolean_instance_method_call(callee, callee_object(callee))
                        || self.is_boolean_function_reference(Some(callee), visited)
                        || self.is_boolean_type_information(node),
                )
            }
            Kind::PropertyAccessExpression | Kind::ElementAccessExpression => {
                if self.is_known_boolean_property_read(node, expr_of(node)) {
                    return Some(true);
                }
                None
            }
            _ => self.is_boolean_wrapped_expression(node, visited),
        }
    }

    /// Upstream `isBooleanWrappedExpression`.
    fn is_boolean_wrapped_expression(
        &mut self,
        node: P<Node>,
        visited: &mut FxHashSet<P<Symbol>>,
    ) -> Option<bool> {
        match node.kind() {
            Kind::YieldExpression => {
                if generator_token(node).is_some() {
                    None
                } else {
                    Some(false)
                }
            }
            Kind::AwaitExpression | Kind::NonNullExpression | Kind::ParenthesizedExpression => {
                Some(self.is_boolean_expression(expr_of(node), visited))
            }
            _ => None,
        }
    }

    /// Upstream `isBooleanExpression`.
    pub(super) fn is_boolean_expression(
        &mut self,
        node: Option<P<Node>>,
        visited: &mut FxHashSet<P<Symbol>>,
    ) -> bool {
        let Some(node) = node else {
            return false;
        };
        if unwrap_type_script_expression(Some(node)).is_some_and(is_chain_expression) {
            return self.is_boolean_static_value(node);
        }
        if let Some(annotation) = self.jsdoc_type_annotation(node) {
            return js_boolean_state(&annotation, false, false) == BooleanState::Boolean
                || self.is_boolean_type_information(node);
        }
        if (type_annotation_of(node).is_some_and(|ann| {
            self.is_boolean_type_annotation(Some(ann), &mut FxHashSet::default())
        })) || self.is_boolean_static_value(node)
        {
            return true;
        }
        if let Some(value) = self.is_boolean_expression_by_syntax(node, visited) {
            return value;
        }
        self.is_boolean_type_information(node)
    }
}
