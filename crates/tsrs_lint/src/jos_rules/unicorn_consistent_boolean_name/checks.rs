//! Port of `checks.go` for `unicorn-consistent-boolean-name`.
//!
//! Core `check_variable`, React hook / `useRef` and Vue `ref`/`computed` helpers,
//! reference-function checks, and `is_autofixable`.

use std::sync::LazyLock;

use regex::Regex;
use rustc_hash::FxHashSet;
use tsrs_ast::{Kind, Node, NodeFlags};
use tsrs_core::P;

use crate::jos_rules::shared::unicorn_shared;
use crate::protocol::RuleMessage;

use super::expressions::{
    declared_type_of_name, get_function_definitions, get_function_value,
    get_supported_variable_definition, has_generator_function_implementation, is_function_value,
};
use super::is_boolean::{generator_token, has_async_modifier};
use super::jsdoc::JsMatch;
use super::jsdoc_type::{JsTypeOptions, js_boolean_state, js_document_type};
use super::type_state::{TypeState, expr_of, init_of};
use super::variables::{DefKind, Definition, ScopeVariable};
use super::{
    BooleanState, CheckMode, MESSAGE_ID_NON_BOOLEAN, Runner, boolean_prefix,
    is_export_specifier_local, is_exported_declaration, is_react_hook_name, is_screaming_case,
    is_underscore_checked_parameter, lower_first, name_range, strip_leading_underscores,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ExprKind {
    None,
    Array,
    Keyed,
    Regexp,
    Set,
    String,
    WeakSet,
}

static STABLE_REFERENCE_SUFFIX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?:Ref|Reference)$").expect("valid stableReferenceSuffix regex"));

fn has_react_reference_suffix(name: &str) -> bool {
    STABLE_REFERENCE_SUFFIX.is_match(strip_leading_underscores(name))
}

/// Upstream `isInDeclareContext`: TypeScript marks nodes of an ambient (`declare`) context
/// with `NodeFlags::Ambient`.
fn is_in_declare_context(node: P<Node>) -> bool {
    let mut current = Some(node);
    while let Some(n) = current {
        if n.flags().intersects(NodeFlags::Ambient) {
            return true;
        }
        current = n.parent();
    }
    false
}

/// Upstream `hasWriteAfterInitialization`.
fn has_write_after_initialization(variable: &ScopeVariable) -> bool {
    variable.refs.iter().any(|r| !r.init && r.is_write)
}

/// Upstream `isReactUseReferenceCall`.
fn is_react_use_reference_call(node: Option<P<Node>>) -> bool {
    let Some(node) = node else {
        return false;
    };
    if node.kind() != Kind::CallExpression {
        return false;
    }
    let callee = node.as_call_expression().expression;
    if callee.kind() == Kind::Identifier {
        return callee.text() == "useRef";
    }
    if callee.kind() == Kind::PropertyAccessExpression {
        let access = callee.as_property_access_expression();
        return access.expression.kind() == Kind::Identifier
            && access.expression.text() == "React"
            && access.name().text() == "useRef";
    }
    false
}

/// Upstream `unwrapVueComputedGetter`.
fn unwrap_vue_computed_getter(mut node: Option<P<Node>>) -> Option<P<Node>> {
    while let Some(current) = node {
        if !matches!(
            current.kind(),
            Kind::ParenthesizedExpression
                | Kind::NonNullExpression
                | Kind::AsExpression
                | Kind::TypeAssertionExpression
                | Kind::SatisfiesExpression
        ) {
            break;
        }
        node = expr_of(current);
    }
    node
}

impl Runner<'_, '_> {
    /// Upstream `checkVariable`. `identifier` is the declared name.
    pub(super) fn check_variable(&mut self, identifier: P<Node>, declaration: P<Node>) {
        let Some(variable) = self.variable_of(identifier) else {
            return;
        };
        if variable.defs.is_empty() {
            return;
        }
        if self.ignored_name(variable.name) {
            return;
        }
        if strip_leading_underscores(variable.name).is_empty()
            && !is_underscore_checked_parameter(declaration)
        {
            return;
        }

        let option = self.variable_option(&variable);
        if matches!(option, CheckMode::Never | CheckMode::None) {
            return;
        }

        let name_for_prefix_check = self.get_name_for_prefix_check(&variable);
        if let Some(prefix) = boolean_prefix(&name_for_prefix_check, &self.options.prefixes) {
            let prefix = prefix.to_owned();
            if self.get_variable_boolean_state(&variable, &mut FxHashSet::default(), true)
                == BooleanState::NonBoolean
                && !self.is_boolean_react_reference_variable(&variable)
                && !self.is_boolean_vue_reference_variable(&variable)
            {
                let range = name_range(self.file(), identifier);
                self.ctx.report_range(
                    range,
                    RuleMessage {
                        id: MESSAGE_ID_NON_BOOLEAN.into(),
                        description: format!(
                            "`{name_for_prefix_check}` starts with `{prefix}`, so it should be boolean."
                        ),
                        help: String::new(),
                    },
                );
            }
            return;
        }

        // For names without a boolean prefix, only structurally boolean values are reported.
        if option != CheckMode::Always {
            return;
        }
        if !self.is_boolean_variable(&variable, &mut FxHashSet::default())
            || self.get_variable_boolean_state(&variable, &mut FxHashSet::default(), true)
                == BooleanState::NonBoolean
        {
            return;
        }
        let init = if declaration.kind() == Kind::VariableDeclaration {
            init_of(declaration)
        } else {
            None
        };
        self.report_rename(identifier, variable.name, &name_for_prefix_check, declaration, init);
    }

    /// Upstream `getVariableOption`.
    fn variable_option(&self, variable: &ScopeVariable) -> CheckMode {
        if get_function_definitions(variable).is_some() {
            return self.options.check_functions;
        }
        let Some(definition) = get_supported_variable_definition(variable) else {
            return CheckMode::None;
        };
        match definition.kind {
            DefKind::Variable => self.options.check_variables,
            DefKind::Parameter => self.options.check_arguments,
            DefKind::FunctionName => self.options.check_functions,
            DefKind::Type | DefKind::Other => CheckMode::None,
        }
    }

    /// Upstream `isReactHookFunctionBinding`.
    fn is_react_hook_function_binding(&mut self, variable: &ScopeVariable) -> bool {
        if variable.name == "use" || !is_react_hook_name(variable.name) {
            return false;
        }
        if get_function_definitions(variable).is_some() {
            return true;
        }
        let definition = get_supported_variable_definition(variable);
        if let Some(def) = definition
            && def.kind == DefKind::FunctionName
        {
            return is_function_value(def.node);
        }
        let Some(definition) = definition else {
            return false;
        };
        if definition.kind != DefKind::Variable {
            return false;
        }
        let init = definition.node.and_then(init_of);
        if get_function_value(init).is_some()
            || self.is_boolean_function_reference(init, &mut FxHashSet::default())
            || self.is_boolean_returning_function_reference(init)
        {
            return true;
        }
        if self.is_callable_type_annotation(
            declared_type_of_name(definition.name),
            &TypeState::new(),
            &FxHashSet::default(),
        ) {
            return true;
        }
        if let Some(annotation) = self.definition_type_tag(definition)
            && js_document_type(
                &annotation,
                JsTypeOptions {
                    allow_nullish_in_mixed_union: true,
                    is_target_function: true,
                    ..Default::default()
                },
            ) == JsMatch::Target
        {
            return true;
        }
        definition.name.is_some_and(|n| self.type_information_has_call_signatures(n))
    }

    /// Upstream `getNameForPrefixCheck`.
    fn get_name_for_prefix_check(&mut self, variable: &ScopeVariable) -> String {
        if !self.is_react_hook_function_binding(variable) {
            return variable.name.to_owned();
        }
        let hook_name = &variable.name[3..];
        if is_screaming_case(hook_name) {
            hook_name.to_owned()
        } else {
            lower_first(hook_name)
        }
    }

    /// Upstream `isBooleanReactReferenceVariable`.
    fn is_boolean_react_reference_variable(&mut self, variable: &ScopeVariable) -> bool {
        let Some(definition) = get_supported_variable_definition(variable) else {
            return false;
        };
        if definition.kind != DefKind::Variable || has_write_after_initialization(variable) {
            return false;
        }
        let init = definition.node.and_then(init_of);
        if !has_react_reference_suffix(variable.name) || !is_react_use_reference_call(init) {
            return false;
        }
        let Some(call) = init else {
            return false;
        };
        let Some(&first_arg) = call.arguments().first() else {
            return false;
        };
        self.get_expression_boolean_state(Some(first_arg), &mut FxHashSet::default(), false)
            == BooleanState::Boolean
    }

    /// Upstream `isDirectVueFunctionReference`: the callee is `vue`'s own export, or is declared
    /// in an ambient context.
    fn is_direct_vue_function_reference(&mut self, node: P<Node>) -> bool {
        let Some(symbol) = unicorn_shared::symbol_of_identifier(self.ctx.checker, node) else {
            return true;
        };
        for &declaration in symbol.declarations() {
            if is_in_declare_context(declaration) {
                continue;
            }
            if declaration.kind() != Kind::ImportSpecifier {
                return false;
            }
            let Some(import_declaration) =
                declaration.parent().and_then(|p| p.parent()).and_then(|p| p.parent())
            else {
                return false;
            };
            if import_declaration.kind() != Kind::ImportDeclaration
                || import_declaration
                    .module_specifier()
                    .is_none_or(|spec| spec.text() != "vue")
            {
                return false;
            }
            let imported = declaration.property_name().or_else(|| declaration.name());
            if imported.is_none_or(|imp| imp.kind() != Kind::Identifier || imp.text() != node.text())
            {
                return false;
            }
        }
        true
    }

    /// Upstream `isBooleanVueReferenceVariable`.
    fn is_boolean_vue_reference_variable(&mut self, variable: &ScopeVariable) -> bool {
        let Some(definition) = get_supported_variable_definition(variable) else {
            return false;
        };
        if definition.kind != DefKind::Variable {
            return false;
        }
        let Some(call) = definition.node.and_then(init_of) else {
            return false;
        };
        if call.kind() != Kind::CallExpression {
            return false;
        }
        let callee = call.as_call_expression().expression;
        if callee.kind() != Kind::Identifier
            || !self.is_direct_vue_function_reference(callee)
            || has_write_after_initialization(variable)
        {
            return false;
        }
        let argument = call.arguments().first().copied();
        if callee.text() == "ref" {
            return self.get_expression_boolean_state(argument, &mut FxHashSet::default(), false)
                == BooleanState::Boolean;
        }
        let getter = unwrap_vue_computed_getter(argument);
        callee.text() == "computed"
            && (getter.is_some_and(|g| {
                is_function_value(Some(g))
                    && !has_async_modifier(g)
                    && generator_token(g).is_none()
            }) || self.is_boolean_function_reference(getter, &mut FxHashSet::default()))
            && self.get_getter_boolean_state(getter) == BooleanState::Boolean
            && self.get_expression_boolean_state(argument, &mut FxHashSet::default(), true)
                == BooleanState::Boolean
    }

    /// Upstream `getGetterBooleanState` for function getters.
    fn get_getter_boolean_state(&mut self, node: Option<P<Node>>) -> BooleanState {
        let Some(node) = node else {
            return BooleanState::Unknown;
        };
        if node.kind() == Kind::Identifier {
            let Some(variable) = self.variable_of(node) else {
                return BooleanState::Unknown;
            };
            return self.get_variable_boolean_state(&variable, &mut FxHashSet::default(), true);
        }
        let annotation = self.return_annotation(node);
        let state_from_return = if let Some(ref ann) = annotation {
            js_boolean_state(ann, true, false)
        } else {
            self.get_type_annotation_boolean_state(
                node.type_node(),
                &TypeState::from_flags(Some(false), None),
            )
        };
        if state_from_return != BooleanState::Unknown {
            return state_from_return;
        }
        let signature = self.ctx.checker.get_signature_from_declaration_exported(node);
        let ret_type = self.ctx.checker.get_return_type_of_signature(signature);
        let state = self.get_type_boolean_state(ret_type, &mut FxHashSet::default(), false);
        if state != BooleanState::Unknown {
            return state;
        }
        if annotation.is_some() {
            return BooleanState::Unknown;
        }
        self.get_function_body_boolean_state(node, &mut FxHashSet::default())
    }

    /// Upstream `isBooleanReturningFunctionReference`.
    pub(super) fn is_boolean_returning_function_reference(&mut self, node: Option<P<Node>>) -> bool {
        let Some(node) = node else {
            return false;
        };
        if node.kind() != Kind::Identifier {
            return false;
        }
        let Some(variable) = self.variable_of(node) else {
            return false;
        };
        if has_write_after_initialization(&variable) {
            return false;
        }
        if let Some(function_definitions) = get_function_definitions(&variable) {
            if has_generator_function_implementation(&variable.defs) {
                return false;
            }
            return function_definitions
                .into_iter()
                .all(|def| def.node.is_some_and(|n| self.has_boolean_return_type(n)));
        }
        if variable.defs.len() != 1 {
            return false;
        }
        let definition = variable.defs[0];
        if let Some(type_node) = declared_type_of_name(definition.name) {
            return self.get_function_type_annotation_boolean_state(
                Some(type_node),
                &TypeState::from_flags(Some(true), None),
            ) == BooleanState::Boolean;
        }
        if definition.kind == DefKind::FunctionName {
            return definition
                .node
                .is_some_and(|n| generator_token(n).is_none() && self.has_boolean_return_type(n));
        }
        definition.kind == DefKind::Variable
            && definition
                .node
                .is_some_and(|decl| {
                    decl.parent().is_some_and(|list| list.flags().intersects(NodeFlags::Const))
                        && init_of(decl).is_some_and(|init| {
                            is_function_value(Some(init))
                                && generator_token(init).is_none()
                                && self.has_boolean_return_type(init)
                        })
                })
    }

    /// Upstream `isAutofixableVariable` for a declaration.
    pub(super) fn is_autofixable(&mut self, declaration: P<Node>, init: Option<P<Node>>) -> bool {
        if declaration.kind() != Kind::VariableDeclaration {
            return false;
        }
        if declaration
            .parent()
            .and_then(|p| p.parent())
            .is_some_and(|gp| gp.kind() == Kind::SourceFile)
            && self.file().external_module_indicator().is_none()
        {
            return false;
        }
        if is_in_declare_context(declaration) || get_function_value(init).is_some() {
            return false;
        }
        let Some(name) = declaration.name() else {
            return false;
        };
        if let Some(symbol) = unicorn_shared::symbol_of_identifier(self.ctx.checker, name) {
            for identifier in self.references(symbol) {
                if is_export_specifier_local(identifier)
                    || identifier.parent().is_some_and(|p| p.kind() == Kind::ExportAssignment)
                {
                    return false;
                }
            }
        }
        if is_exported_declaration(declaration) {
            return false;
        }
        if let Some(annotation) = self.definition_type_tag(Definition {
            kind: DefKind::Variable,
            node: Some(declaration),
            name: Some(name),
            param: None,
        }) && js_boolean_state(&annotation, true, true) == BooleanState::Boolean
            && js_boolean_state(&annotation, false, false) != BooleanState::Boolean
        {
            return false;
        }
        !self.is_boolean_function_like_type_annotation(declared_type_of_name(Some(name)))
            && !self.is_boolean_function_reference(init, &mut FxHashSet::default())
            && !self.is_boolean_returning_function_reference(init)
            && self.get_function_return_type_information_boolean_state(init, false)
                != BooleanState::Boolean
    }
}
