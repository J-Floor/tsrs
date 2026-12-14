//! Port of `node_types.go` for `unicorn-consistent-boolean-name`.
//!
//! Port of `utils/type-helpers.js` (`getType`) and of the node logic of `utils/is-string.js`
//! and `utils/is-array.js` that the expression-kind checks read.

use rustc_hash::FxHashSet;
use tsrs_ast::{Kind, Node, Symbol};
use tsrs_checker::{Type, TypeFlags};
use tsrs_core::P;

use crate::jos_rules::shared::unicorn_shared::{self, MethodCall, Tri};

use super::Runner;
use super::expressions::{StaticValue, declared_type_of_name, get_function_value, static_value_of};
use super::is_boolean::{
    generator_token, has_async_modifier, is_simple_const_variable_definition, typed_array_name,
};
use super::jsdoc::{JsAnnotation, JsMatch};
use super::jsdoc_type::{
    JsTypeOptions, is_js_primitive_classification_name, js_callable_return_type, js_document_type,
};
use super::type_info::{is_nullish_type, is_unknown_type};
use super::type_state::{expr_of, init_of, type_parameters_of};
use super::variables::DefKind;

/// Mirrors the `createTypeCheckers` options a checker passes to `getType`.
pub(super) struct TypeSpec {
    pub(super) targets: &'static [&'static str],
    pub(super) non_targets: &'static [&'static str],
    pub(super) target_calls: &'static [&'static str],
    pub(super) target_ctors: &'static [&'static str],
    pub(super) is_target_node:
        Option<fn(&mut Runner<'_, '_>, P<Node>, &'static TypeSpec, &mut FxHashSet<P<Symbol>>) -> bool>,
    pub(super) is_non_target: Option<fn(P<Node>) -> bool>,
    pub(super) static_type: Option<fn(&StaticValue, P<Node>) -> JsMatch>,
    pub(super) target_annotation: Option<fn(P<Node>) -> bool>,
}

const fn normalize_type(t: JsMatch) -> JsMatch {
    if matches!(t, JsMatch::Nullish) { JsMatch::NonTarget } else { t }
}

fn combine_union_types(types: &[JsMatch]) -> JsMatch {
    if types.is_empty() {
        return JsMatch::NonTarget;
    }
    let mut all_target = true;
    let mut all_non_target = true;
    for &t in types {
        match normalize_type(t) {
            JsMatch::Target => all_non_target = false,
            JsMatch::NonTarget => all_target = false,
            JsMatch::Unknown | JsMatch::Nullish => {
                all_target = false;
                all_non_target = false;
            }
        }
    }
    if all_target {
        JsMatch::Target
    } else if all_non_target {
        JsMatch::NonTarget
    } else {
        JsMatch::Unknown
    }
}

fn combine_intersection_types(types: &[JsMatch]) -> JsMatch {
    let mut has_unknown = false;
    let mut has_target = false;
    for &t in types {
        match normalize_type(t) {
            JsMatch::Unknown => has_unknown = true,
            JsMatch::Target => has_target = true,
            JsMatch::NonTarget | JsMatch::Nullish => {}
        }
    }
    if has_unknown {
        JsMatch::Unknown
    } else if has_target {
        JsMatch::Target
    } else {
        JsMatch::NonTarget
    }
}

/// Shape of a TypeScript type node under a spec (`type-helpers.js` `getTypeAnnotationType`).
fn annotation_class(node: Option<P<Node>>, spec: &TypeSpec) -> JsMatch {
    let Some(node) = node else {
        return JsMatch::Unknown;
    };
    if let Some(target_ann) = spec.target_annotation
        && target_ann(node)
    {
        return JsMatch::Target;
    }
    let name: Option<&str> = match node.kind() {
        Kind::StringKeyword => Some("string"),
        Kind::NumberKeyword => Some("number"),
        Kind::BooleanKeyword => Some("boolean"),
        Kind::BigIntKeyword => Some("bigint"),
        Kind::SymbolKeyword => Some("symbol"),
        Kind::VoidKeyword => Some("void"),
        Kind::ArrayType
        | Kind::TupleType
        | Kind::TypeLiteral
        | Kind::FunctionType
        | Kind::ConstructorType => return JsMatch::NonTarget,
        Kind::LiteralType => {
            if node.as_literal_type_node().literal.kind() == Kind::StringLiteral {
                Some("string")
            } else {
                None
            }
        }
        Kind::TypeReference => {
            let type_name = node.as_type_reference_node().type_name;
            if type_name.kind() == Kind::Identifier { Some(type_name.text()) } else { None }
        }
        _ => None,
    };
    let Some(name) = name else {
        return JsMatch::Unknown;
    };
    if spec.targets.contains(&name) {
        return JsMatch::Target;
    }
    if spec.non_targets.contains(&name) || is_js_primitive_classification_name(name) {
        return JsMatch::NonTarget;
    }
    JsMatch::Unknown
}

fn call_named(node: P<Node>, names: &[&str]) -> bool {
    if names.is_empty() || node.kind() != Kind::CallExpression {
        return false;
    }
    let callee = node.as_call_expression().expression;
    callee.kind() == Kind::Identifier && names.contains(&callee.text())
}

fn new_named(node: P<Node>, names: &[&str]) -> bool {
    if names.is_empty() || node.kind() != Kind::NewExpression {
        return false;
    }
    let callee = node.as_new_expression().expression;
    callee.kind() == Kind::Identifier && names.contains(&callee.text())
}

const STRING_RETURNING_METHODS: &[&str] = &[
    "charAt",
    "concat",
    "normalize",
    "padEnd",
    "padStart",
    "repeat",
    "slice",
    "substring",
    "toLocaleLowerCase",
    "toLocaleUpperCase",
    "toLowerCase",
    "toString",
    "toUpperCase",
    "toWellFormed",
    "trim",
    "trimEnd",
    "trimStart",
    "valueOf",
];

const DATE_STRING_RETURNING_METHODS: &[&str] = &[
    "toDateString",
    "toISOString",
    "toLocaleDateString",
    "toLocaleString",
    "toLocaleTimeString",
    "toString",
    "toTimeString",
    "toUTCString",
];

fn string_static_type(value: &StaticValue, _node: P<Node>) -> JsMatch {
    if matches!(value, StaticValue::String(_)) { JsMatch::Target } else { JsMatch::Unknown }
}

fn string_target_annotation(node: P<Node>) -> bool {
    node.kind() == Kind::StringKeyword
}

fn string_target_node(
    runner: &mut Runner<'_, '_>,
    node: P<Node>,
    spec: &'static TypeSpec,
    visited: &mut FxHashSet<P<Symbol>>,
) -> bool {
    runner.is_string_node(node, spec, visited)
}

pub(super) const STRING_SPEC: TypeSpec = TypeSpec {
    targets: &["string"],
    non_targets: &[],
    target_calls: &[
        "String",
        "Date",
        "encodeURI",
        "encodeURIComponent",
        "decodeURI",
        "decodeURIComponent",
        "atob",
        "btoa",
    ],
    target_ctors: &[],
    is_target_node: Some(string_target_node),
    is_non_target: None,
    static_type: Some(string_static_type),
    target_annotation: Some(string_target_annotation),
};

const DATE_SPEC: TypeSpec = TypeSpec {
    targets: &["Date"],
    non_targets: &[],
    target_calls: &[],
    target_ctors: &["Date"],
    is_target_node: None,
    is_non_target: None,
    static_type: None,
    target_annotation: None,
};

const REGEXP_SPEC: TypeSpec = TypeSpec {
    targets: &["RegExp"],
    non_targets: &[],
    target_calls: &[],
    target_ctors: &["RegExp"],
    is_target_node: None,
    is_non_target: None,
    static_type: None,
    target_annotation: None,
};

const ARRAY_TARGETS: &[&str] = &[
    "Array",
    "ReadonlyArray",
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
    "Float16Array",
];

const ARRAY_CTORS: &[&str] = &[
    "Array",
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
    "Float16Array",
];

const KNOWN_NON_INDEXED_COLLECTION_TYPE_NAMES: &[&str] = &[
    "Map",
    "ReadonlyMap",
    "WeakMap",
    "Set",
    "ReadonlySet",
    "WeakSet",
    "URLSearchParams",
    "Headers",
    "FormData",
    "CanvasRenderingContext2D",
    "OffscreenCanvasRenderingContext2D",
];

fn array_target_node(
    runner: &mut Runner<'_, '_>,
    node: P<Node>,
    spec: &'static TypeSpec,
    visited: &mut FxHashSet<P<Symbol>>,
) -> bool {
    is_array_node(runner, node, spec, visited) || is_typed_array_factory(node)
}

fn array_non_target(node: P<Node>) -> bool {
    if matches!(
        node.kind(),
        Kind::NewExpression
            | Kind::ObjectLiteralExpression
            | Kind::FunctionExpression
            | Kind::ArrowFunction
            | Kind::ClassExpression
            | Kind::TemplateExpression
    ) {
        return true;
    }
    is_typed_array_factory(node)
}

fn array_static_type(_value: &StaticValue, node: P<Node>) -> JsMatch {
    if matches!(node.kind(), Kind::Identifier | Kind::PropertyAccessExpression) {
        JsMatch::Unknown
    } else {
        JsMatch::NonTarget
    }
}

fn array_target_annotation(node: P<Node>) -> bool {
    matches!(node.kind(), Kind::ArrayType | Kind::TupleType)
}

const ARRAY_SPEC: TypeSpec = TypeSpec {
    targets: ARRAY_TARGETS,
    non_targets: KNOWN_NON_INDEXED_COLLECTION_TYPE_NAMES,
    target_calls: &["Array"],
    target_ctors: ARRAY_CTORS,
    is_target_node: Some(array_target_node),
    is_non_target: Some(array_non_target),
    static_type: Some(array_static_type),
    target_annotation: Some(array_target_annotation),
};

/// `String.fromCharCode(...)`, `String.fromCodePoint(...)`, `String.raw(...)`.
fn is_string_method_call(node: P<Node>) -> bool {
    if node.kind() != Kind::CallExpression {
        return false;
    }
    let callee = node.as_call_expression().expression;
    if callee.kind() != Kind::PropertyAccessExpression {
        return false;
    }
    let access = callee.as_property_access_expression();
    access.expression.kind() == Kind::Identifier
        && access.expression.text() == "String"
        && matches!(access.name().text(), "fromCharCode" | "fromCodePoint" | "raw")
}

/// `Uint8Array.from(...)` and `Uint8Array.of(...)`.
fn is_typed_array_factory(node: P<Node>) -> bool {
    let matched = unicorn_shared::is_method_call(
        node,
        &MethodCall {
            methods: &["from", "of"],
            optional_call: Tri::No,
            optional_member: Tri::No,
            ..Default::default()
        },
    );
    if !matched {
        return false;
    }
    let callee = unicorn_shared::unparen(node.as_call_expression().expression);
    let Some(receiver) = expr_of(callee) else {
        return false;
    };
    receiver.kind() == Kind::Identifier && typed_array_name(receiver.text())
}

fn is_array_node(
    runner: &mut Runner<'_, '_>,
    node: P<Node>,
    spec: &'static TypeSpec,
    visited: &mut FxHashSet<P<Symbol>>,
) -> bool {
    if node.kind() == Kind::ArrayLiteralExpression || runner.is_rest_parameter(node) {
        return true;
    }
    if unicorn_shared::is_method_call(
        node,
        &MethodCall {
            methods: &["from", "of"],
            optional_call: Tri::No,
            optional_member: Tri::No,
            ..Default::default()
        },
    ) {
        let callee = unicorn_shared::unparen(node.as_call_expression().expression);
        if let Some(receiver) = expr_of(callee)
            && receiver.kind() == Kind::Identifier
            && receiver.text() == "Array"
        {
            return true;
        }
    }
    if unicorn_shared::is_method_call(
        node,
        &MethodCall {
            methods: &["keys", "values", "entries", "getOwnPropertyNames", "getOwnPropertySymbols"],
            optional_call: Tri::No,
            optional_member: Tri::No,
            ..Default::default()
        },
    ) {
        let callee = unicorn_shared::unparen(node.as_call_expression().expression);
        if let Some(receiver) = expr_of(callee)
            && receiver.kind() == Kind::Identifier
            && receiver.text() == "Object"
        {
            return true;
        }
    }
    if unicorn_shared::is_method_call(
        node,
        &MethodCall {
            methods: &[
                "copyWithin",
                "fill",
                "reverse",
                "sort",
                "toReversed",
                "toSorted",
                "toSpliced",
                "with",
            ],
            optional_call: Tri::No,
            optional_member: Tri::No,
            ..Default::default()
        },
    ) {
        let callee = unicorn_shared::unparen(node.as_call_expression().expression);
        return runner.get_type(expr_of(callee), spec, visited) == JsMatch::Target;
    }
    false
}

impl Runner<'_, '_> {
    /// Upstream `type-helpers.js` `getType`.
    pub(super) fn get_type(
        &mut self,
        node: Option<P<Node>>,
        spec: &'static TypeSpec,
        visited: &mut FxHashSet<P<Symbol>>,
    ) -> JsMatch {
        let Some(node) = node else {
            return JsMatch::Unknown;
        };
        if node.kind() == Kind::SatisfiesExpression {
            return self.get_type(expr_of(node), spec, visited);
        }
        if let Some(annotation) = self.jsdoc_declaration_annotation(Some(node)) {
            let typed = js_document_type(
                &annotation,
                JsTypeOptions {
                    targets: spec.targets,
                    non_targets: spec.non_targets,
                    ..Default::default()
                },
            );
            if typed != JsMatch::Unknown {
                return typed;
            }
            return self.type_information_class(node, spec);
        }
        let from_expr = self.get_type_from_expression(node, spec, visited);
        if from_expr != JsMatch::Unknown {
            return from_expr;
        }
        if node.kind() != Kind::Identifier
            && let Some(static_type_fn) = spec.static_type
            && let Some(value) = static_value_of(Some(node), &mut FxHashSet::default(), self)
            && !self.has_jsdoc_type_reference(Some(node))
        {
            let typed = static_type_fn(&value, node);
            if typed != JsMatch::Unknown {
                return typed;
            }
        }
        if let Some(is_target_node) = spec.is_target_node
            && is_target_node(self, node, spec, visited)
        {
            return JsMatch::Target;
        }
        if call_named(node, spec.target_calls) || new_named(node, spec.target_ctors) {
            return JsMatch::Target;
        }
        let from_info = self.type_information_class(node, spec);
        if from_info != JsMatch::Unknown {
            return from_info;
        }
        if let Some(is_non_target) = spec.is_non_target
            && is_non_target(node)
        {
            return JsMatch::NonTarget;
        }
        JsMatch::Unknown
    }

    /// Upstream `type-helpers.js` `getTypeFromExpression`.
    fn get_type_from_expression(
        &mut self,
        node: P<Node>,
        spec: &'static TypeSpec,
        visited: &mut FxHashSet<P<Symbol>>,
    ) -> JsMatch {
        match node.kind() {
            Kind::Identifier => self.get_type_from_variable(node, spec, visited),
            Kind::CallExpression => self.get_type_from_function_call(node, spec),
            Kind::AsExpression | Kind::TypeAssertionExpression => {
                let type_node = node.type_node();
                let typed = annotation_class(type_node, spec);
                if typed == JsMatch::Unknown
                    && type_node.is_some_and(|t| {
                        matches!(t.kind(), Kind::AnyKeyword | Kind::UnknownKeyword)
                    })
                {
                    return self.get_type(expr_of(node), spec, visited);
                }
                typed
            }
            Kind::NonNullExpression | Kind::ParenthesizedExpression => {
                self.get_type(expr_of(node), spec, visited)
            }
            Kind::BinaryExpression => {
                let binary = node.as_binary_expression();
                match binary.operator_token.kind() {
                    Kind::EqualsToken | Kind::CommaToken => {
                        self.get_type(Some(binary.right()), spec, visited)
                    }
                    Kind::AmpersandAmpersandToken
                    | Kind::BarBarToken
                    | Kind::QuestionQuestionToken => {
                        let left = self.get_type(Some(binary.left), spec, visited);
                        let right = self.get_type(Some(binary.right()), spec, visited);
                        combine_union_types(&[left, right])
                    }
                    _ => JsMatch::Unknown,
                }
            }
            Kind::ConditionalExpression => {
                let cond = node.as_conditional_expression();
                let when_true = self.get_type(Some(cond.when_true), spec, visited);
                let when_false = self.get_type(Some(cond.when_false), spec, visited);
                combine_union_types(&[when_true, when_false])
            }
            _ => JsMatch::Unknown,
        }
    }

    /// Upstream `type-helpers.js` `getTypeFromVariable`.
    fn get_type_from_variable(
        &mut self,
        node: P<Node>,
        spec: &'static TypeSpec,
        visited: &mut FxHashSet<P<Symbol>>,
    ) -> JsMatch {
        let Some(variable) = self.variable_of(node) else {
            return JsMatch::Unknown;
        };
        if variable.defs.len() != 1 || !visited.insert(variable.symbol) {
            return JsMatch::Unknown;
        }
        let definition = variable.defs[0];
        let result = 'eval: {
            if let Some(def_name) = definition.name {
                let typed = annotation_class(declared_type_of_name(Some(def_name)), spec);
                if typed != JsMatch::Unknown {
                    break 'eval typed;
                }
            }
            if is_simple_const_variable_definition(definition)
                && let Some(init) = definition.node.and_then(init_of)
            {
                break 'eval self.get_type(Some(init), spec, visited);
            }
            JsMatch::Unknown
        };
        visited.remove(&variable.symbol);
        result
    }

    /// Upstream `type-helpers.js` `getTypeFromFunctionCall` for a call of a local function identifier.
    fn get_type_from_function_call(&mut self, node: P<Node>, spec: &TypeSpec) -> JsMatch {
        let callee = node.as_call_expression().expression;
        if callee.kind() != Kind::Identifier {
            return JsMatch::Unknown;
        }
        let Some(variable) = self.variable_of(callee) else {
            return JsMatch::Unknown;
        };
        if variable.defs.len() != 1 {
            return JsMatch::Unknown;
        }
        if variable.refs.iter().any(|r| r.is_write && !r.init) {
            return JsMatch::Unknown;
        }
        let definition = variable.defs[0];
        if definition.name.and_then(|n| n.type_node()).is_some() {
            return JsMatch::Unknown;
        }
        let function_node = match definition.kind {
            DefKind::FunctionName => definition.node,
            DefKind::Variable => definition
                .node
                .filter(|decl| decl.name() == definition.name)
                .and_then(|decl| get_function_value(init_of(decl))),
            DefKind::Parameter | DefKind::Type | DefKind::Other => return JsMatch::Unknown,
        };
        let Some(function_node) = function_node else {
            return JsMatch::Unknown;
        };
        if has_async_modifier(function_node)
            || generator_token(function_node).is_some()
            || !type_parameters_of(function_node).is_empty()
        {
            return JsMatch::Unknown;
        }
        if let Some(return_type) = function_node.type_node() {
            return annotation_class(Some(return_type), spec);
        }
        if let Some(annotation) = self.jsdoc_declaration_annotation(definition.name) {
            if annotation.optional {
                return JsMatch::Unknown;
            }
            let return_type = annotation.typ.as_ref().and_then(js_callable_return_type);
            return js_document_type(
                &JsAnnotation { typ: return_type, optional: false, name_range: None },
                JsTypeOptions {
                    targets: spec.targets,
                    non_targets: spec.non_targets,
                    ..Default::default()
                },
            );
        }
        let Some(annotation) = self.return_annotation(function_node) else {
            return JsMatch::Unknown;
        };
        js_document_type(
            &annotation,
            JsTypeOptions {
                targets: spec.targets,
                non_targets: spec.non_targets,
                ..Default::default()
            },
        )
    }

    /// Upstream `getTypeFromTypeInformation` with `getTypeScriptType`.
    fn type_information_class(&mut self, node: P<Node>, spec: &TypeSpec) -> JsMatch {
        let t = self.type_of(node);
        Self::type_class_of_checker(t, spec, 0)
    }

    fn type_class_of_checker(t: P<Type>, spec: &TypeSpec, depth: usize) -> JsMatch {
        if depth > 8 || is_unknown_type(t) {
            return JsMatch::Unknown;
        }
        if is_nullish_type(t) {
            return JsMatch::Nullish;
        }
        if t.is_union() {
            let classes: Vec<JsMatch> = t
                .types()
                .iter()
                .map(|&member| Self::type_class_of_checker(member, spec, depth + 1))
                .collect();
            return combine_union_types(&classes);
        }
        if t.is_intersection() {
            let classes: Vec<JsMatch> = t
                .types()
                .iter()
                .map(|&member| Self::type_class_of_checker(member, spec, depth + 1))
                .collect();
            return combine_intersection_types(&classes);
        }
        if spec.targets.contains(&"string") && t.flags().intersects(TypeFlags::StringLike) {
            return JsMatch::Target;
        }
        if t.flags().intersects(
            TypeFlags::StringLike
                | TypeFlags::NumberLike
                | TypeFlags::BooleanLike
                | TypeFlags::BigIntLike
                | TypeFlags::ESSymbolLike
                | TypeFlags::Void
                | TypeFlags::Undefined
                | TypeFlags::Null
                | TypeFlags::Never,
        ) {
            return JsMatch::NonTarget;
        }
        let Some(symbol) = t.symbol() else {
            return JsMatch::Unknown;
        };
        if spec.targets.contains(&symbol.name()) {
            JsMatch::Target
        } else {
            JsMatch::NonTarget
        }
    }

    /// Upstream `is-string.js` `isString`.
    pub(super) fn is_string_with(
        &mut self,
        node: Option<P<Node>>,
        spec: &'static TypeSpec,
        visited: &mut FxHashSet<P<Symbol>>,
    ) -> bool {
        let Some(node) = node else {
            return false;
        };
        if node.kind() == Kind::SatisfiesExpression
            && node.type_node().is_some_and(string_target_annotation)
        {
            return true;
        }
        if self.get_type(Some(node), spec, visited) == JsMatch::Target {
            return true;
        }
        let value = static_value_of(Some(node), &mut FxHashSet::default(), self);
        matches!(value, Some(StaticValue::String(_))) && !self.has_jsdoc_type_reference(Some(node))
    }

    /// Upstream `is-string.js` `isStringNode`.
    fn is_string_node(
        &mut self,
        node: P<Node>,
        spec: &'static TypeSpec,
        visited: &mut FxHashSet<P<Symbol>>,
    ) -> bool {
        match node.kind() {
            Kind::StringLiteral
            | Kind::NoSubstitutionTemplateLiteral
            | Kind::TemplateExpression
            | Kind::TypeOfExpression => true,
            Kind::CallExpression => {
                if call_named(node, &["String"]) || is_string_method_call(node) {
                    return true;
                }
                if unicorn_shared::is_method_call(
                    node,
                    &MethodCall {
                        methods: &["join"],
                        optional_call: Tri::No,
                        optional_member: Tri::No,
                        ..Default::default()
                    },
                ) {
                    let callee = unicorn_shared::unparen(node.as_call_expression().expression);
                    return self.is_indexed_collection_expr(expr_of(callee));
                }
                if unicorn_shared::is_method_call(
                    node,
                    &MethodCall {
                        methods: DATE_STRING_RETURNING_METHODS,
                        optional_call: Tri::No,
                        optional_member: Tri::No,
                        ..Default::default()
                    },
                ) {
                    let callee = unicorn_shared::unparen(node.as_call_expression().expression);
                    if self.get_type(expr_of(callee), &DATE_SPEC, &mut FxHashSet::default())
                        == JsMatch::Target
                    {
                        return true;
                    }
                }
                if unicorn_shared::is_method_call(
                    node,
                    &MethodCall {
                        methods: STRING_RETURNING_METHODS,
                        optional_call: Tri::No,
                        optional_member: Tri::No,
                        ..Default::default()
                    },
                ) {
                    let callee = unicorn_shared::unparen(node.as_call_expression().expression);
                    return self.is_string_with(expr_of(callee), spec, visited);
                }
                false
            }
            Kind::PropertyAccessExpression => {
                let access = node.as_property_access_expression();
                let name = access.name().text();
                (name == "source" || name == "flags") && self.is_regexp_object(access.expression)
            }
            Kind::TaggedTemplateExpression => {
                let tag = node.as_tagged_template_expression().tag;
                if tag.kind() != Kind::PropertyAccessExpression {
                    return false;
                }
                let access = tag.as_property_access_expression();
                access.expression.kind() == Kind::Identifier
                    && access.expression.text() == "String"
                    && access.name().text() == "raw"
            }
            Kind::BinaryExpression => {
                let binary = node.as_binary_expression();
                match binary.operator_token.kind() {
                    Kind::EqualsToken => self.is_string_with(Some(binary.right()), spec, visited),
                    Kind::PlusToken | Kind::PlusEqualsToken => {
                        self.is_string_with(Some(binary.left), spec, visited)
                            || self.is_string_with(Some(binary.right()), spec, visited)
                    }
                    _ => false,
                }
            }
            _ => false,
        }
    }

    /// Upstream `is-reg-exp.js` `isRegExp`.
    fn is_regexp_object(&mut self, node: P<Node>) -> bool {
        if node.kind() == Kind::RegularExpressionLiteral {
            return true;
        }
        self.get_type(Some(node), &REGEXP_SPEC, &mut FxHashSet::default()) == JsMatch::Target
    }

    /// Upstream `is-array.js` `isRestParameter`: a rest binding that is never written.
    fn is_rest_parameter(&mut self, node: P<Node>) -> bool {
        if node.kind() != Kind::Identifier {
            return false;
        }
        let Some(variable) = self.variable_of(node) else {
            return false;
        };
        if variable.defs.len() != 1 {
            return false;
        }
        let definition = variable.defs[0];
        if definition.kind != DefKind::Parameter
            || definition
                .param
                .is_none_or(|p| p.as_parameter_declaration().dot_dot_dot_token().is_none())
        {
            return false;
        }
        !variable.refs.iter().any(|r| r.is_write)
    }

    /// Upstream `isIndexedCollection(node, context)`: the array checker over a node.
    pub(super) fn is_indexed_collection_expr(&mut self, node: Option<P<Node>>) -> bool {
        self.get_type(node, &ARRAY_SPEC, &mut FxHashSet::default()) == JsMatch::Target
    }
}
