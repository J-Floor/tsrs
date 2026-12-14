//! Port of `expressions.go` for `unicorn-consistent-boolean-name`.
//!
//! Expression and variable boolean state evaluation (`getExpressionBooleanState`,
//! `getVariableBooleanState`, `isBooleanVariable`, static evaluation).

use rustc_hash::FxHashSet;
use tsrs_ast::{Kind, Node, Symbol};
use tsrs_checker::TypeFlags;
use tsrs_core::P;

use crate::jos_rules::shared::unicorn_shared;

use super::checks::ExprKind;
use super::is_boolean::{
    function_return_expression, generator_token, has_async_modifier, is_function_type_annotation,
    is_logical_operator, type_annotation_of, typed_array_name,
};
use super::jsdoc::{JsAnnotation, JsMatch};
use super::jsdoc_type::{
    JS_PROMISE_TARGETS, JsTypeOptions, js_boolean_state, js_document_type,
};
use super::type_info::combine_boolean_states;
use super::type_state::{TypeState, expr_of, init_of};
use super::variables::{
    DefKind, Definition, Reference, ScopeVariable, is_assignment_operator, is_update_operator,
};
use super::{BooleanState, Runner};

#[derive(Clone, Debug)]
pub(super) enum StaticValue {
    Bool(bool),
    String(String),
    Number(f64),
    Null,
}

/// Upstream `nonBooleanExpressionTypes`. Logical, assignment, and comma operators are excluded.
fn is_non_boolean_expression_kind(node: P<Node>) -> bool {
    match node.kind() {
        Kind::ArrayLiteralExpression
        | Kind::ObjectLiteralExpression
        | Kind::ClassExpression
        | Kind::NewExpression
        | Kind::TemplateExpression
        | Kind::NoSubstitutionTemplateLiteral
        | Kind::TypeOfExpression
        | Kind::VoidExpression
        | Kind::DeleteExpression
        | Kind::PrefixUnaryExpression
        | Kind::PostfixUnaryExpression => true,
        Kind::BinaryExpression => {
            let kind = node.as_binary_expression().operator_token.kind();
            !is_logical_operator(kind)
                && !is_assignment_operator(kind)
                && kind != Kind::CommaToken
        }
        _ => false,
    }
}

/// Upstream `isFunction`.
pub(super) fn is_function_value(node: Option<P<Node>>) -> bool {
    let Some(node) = node else {
        return false;
    };
    matches!(
        node.kind(),
        Kind::ArrowFunction
            | Kind::FunctionDeclaration
            | Kind::FunctionExpression
            | Kind::MethodDeclaration
            | Kind::Constructor
            | Kind::GetAccessor
            | Kind::SetAccessor
    )
}

/// Upstream `getFunctionValue`: a function through non-null, `satisfies`, and parens.
pub(super) fn get_function_value(mut node: Option<P<Node>>) -> Option<P<Node>> {
    while let Some(current) = node {
        if !matches!(
            current.kind(),
            Kind::NonNullExpression | Kind::SatisfiesExpression | Kind::ParenthesizedExpression
        ) {
            break;
        }
        node = expr_of(current);
    }
    node.filter(|&n| is_function_value(Some(n)))
}

/// Static value of an expression with no side effects (`getStaticValueIfNoSideEffects`).
pub(super) fn static_value_of(
    node: Option<P<Node>>,
    visited: &mut FxHashSet<P<Symbol>>,
    runner: &mut Runner<'_, '_>,
) -> Option<StaticValue> {
    let node = node?;
    match node.kind() {
        Kind::TrueKeyword => Some(StaticValue::Bool(true)),
        Kind::FalseKeyword => Some(StaticValue::Bool(false)),
        Kind::NullKeyword => Some(StaticValue::Null),
        Kind::StringLiteral | Kind::NoSubstitutionTemplateLiteral => {
            Some(StaticValue::String(node.text().to_owned()))
        }
        Kind::NumericLiteral => node.text().parse::<f64>().ok().map(StaticValue::Number),
        Kind::ParenthesizedExpression
        | Kind::AsExpression
        | Kind::TypeAssertionExpression
        | Kind::SatisfiesExpression
        | Kind::NonNullExpression => static_value_of(expr_of(node), visited, runner),
        Kind::PrefixUnaryExpression => {
            let unary = node.as_prefix_unary_expression();
            let value = static_value_of(Some(unary.operand), visited, runner)?;
            match unary.operator {
                Kind::ExclamationToken => Some(StaticValue::Bool(!truthy(&value))),
                Kind::MinusToken => match value {
                    StaticValue::Number(n) => Some(StaticValue::Number(-n)),
                    _ => None,
                },
                _ => None,
            }
        }
        Kind::ConditionalExpression => {
            let cond = node.as_conditional_expression();
            let condition = static_value_of(Some(cond.condition), visited, runner)?;
            if truthy(&condition) {
                static_value_of(Some(cond.when_true), visited, runner)
            } else {
                static_value_of(Some(cond.when_false), visited, runner)
            }
        }
        Kind::BinaryExpression => {
            let binary = node.as_binary_expression();
            let op = binary.operator_token.kind();
            let left = static_value_of(Some(binary.left), visited, runner)?;
            match op {
                Kind::AmpersandAmpersandToken => {
                    if !truthy(&left) {
                        return Some(left);
                    }
                    return static_value_of(Some(binary.right()), visited, runner);
                }
                Kind::BarBarToken => {
                    if truthy(&left) {
                        return Some(left);
                    }
                    return static_value_of(Some(binary.right()), visited, runner);
                }
                _ => {}
            }
            let right = static_value_of(Some(binary.right()), visited, runner)?;
            static_binary(op, &left, &right)
        }
        Kind::Identifier => {
            let initializer = runner.const_variable_initializer(node)?;
            let symbol = unicorn_shared::symbol_of_identifier(runner.ctx.checker, node)?;
            if !visited.insert(symbol) {
                return None;
            }
            let result = static_value_of(Some(initializer), visited, runner);
            visited.remove(&symbol);
            result
        }
        _ => None,
    }
}

fn truthy(value: &StaticValue) -> bool {
    match value {
        StaticValue::Bool(b) => *b,
        StaticValue::String(s) => !s.is_empty(),
        StaticValue::Number(n) => !n.is_nan() && n.abs() > 0.0,
        StaticValue::Null => false,
    }
}

fn static_eq(left: &StaticValue, right: &StaticValue) -> bool {
    match (left, right) {
        (StaticValue::Bool(a), StaticValue::Bool(b)) => a == b,
        (StaticValue::String(a), StaticValue::String(b)) => a == b,
        (StaticValue::Number(a), StaticValue::Number(b)) => a == b,
        (StaticValue::Null, StaticValue::Null) => true,
        _ => false,
    }
}

fn static_binary(kind: Kind, left: &StaticValue, right: &StaticValue) -> Option<StaticValue> {
    match kind {
        Kind::EqualsEqualsEqualsToken => return Some(StaticValue::Bool(static_eq(left, right))),
        Kind::ExclamationEqualsEqualsToken => {
            return Some(StaticValue::Bool(!static_eq(left, right)));
        }
        _ => {}
    }
    if let (StaticValue::Number(l), StaticValue::Number(r)) = (left, right) {
        return match kind {
            Kind::LessThanToken => Some(StaticValue::Bool(l < r)),
            Kind::LessThanEqualsToken => Some(StaticValue::Bool(l <= r)),
            Kind::GreaterThanToken => Some(StaticValue::Bool(l > r)),
            Kind::GreaterThanEqualsToken => Some(StaticValue::Bool(l >= r)),
            Kind::PlusToken => Some(StaticValue::Number(l + r)),
            Kind::MinusToken => Some(StaticValue::Number(l - r)),
            _ => None,
        };
    }
    None
}

/// Property key `String(number)` for a static numeric key.
pub(super) fn format_number_key(value: f64) -> String {
    format!("{value}")
}

fn get_simple_expression_boolean_state(node: P<Node>) -> BooleanState {
    if is_non_boolean_expression_kind(node) {
        BooleanState::NonBoolean
    } else {
        BooleanState::Unknown
    }
}

fn get_wrapped_expression(node: P<Node>) -> Option<P<Node>> {
    match node.kind() {
        Kind::AwaitExpression
        | Kind::NonNullExpression
        | Kind::ParenthesizedExpression
        | Kind::AsExpression
        | Kind::TypeAssertionExpression
        | Kind::SatisfiesExpression => expr_of(node),
        _ => None,
    }
}

/// `ESTree` `name.typeAnnotation` for a binding identifier. A rest parameter's annotation sits on
/// the `RestElement`, not on the identifier, so it is not read.
pub(super) fn declared_type_of_name(name: Option<P<Node>>) -> Option<P<Node>> {
    let name = name?;
    let parent = name.parent()?;
    match parent.kind() {
        Kind::VariableDeclaration | Kind::PropertyDeclaration if parent.name() == Some(name) => {
            parent.type_node()
        }
        Kind::Parameter
            if parent.name() == Some(name)
                && parent.as_parameter_declaration().dot_dot_dot_token().is_none() =>
        {
            parent.type_node()
        }
        _ => None,
    }
}

fn is_logical_assignment(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::AmpersandAmpersandEqualsToken
            | Kind::BarBarEqualsToken
            | Kind::QuestionQuestionEqualsToken
    )
}

/// Upstream `combineVariableBooleanStates`.
fn combine_variable_boolean_states(states: &[BooleanState]) -> BooleanState {
    if states.contains(&BooleanState::NonBoolean) {
        return BooleanState::NonBoolean;
    }
    combine_boolean_states(states)
}

/// Upstream `getSupportedVariableDefinition`.
pub(super) fn get_supported_variable_definition(variable: &ScopeVariable) -> Option<Definition> {
    if variable.defs.len() != 1 {
        return None;
    }
    let definition = variable.defs[0];
    if !matches!(definition.kind, DefKind::Variable | DefKind::Parameter | DefKind::FunctionName) {
        return None;
    }
    let name = definition.name?;
    if name.kind() != Kind::Identifier {
        return None;
    }
    Some(definition)
}

/// Upstream `getFunctionDefinitions`. Overload declarations are the defs whose node is a bodiless
/// function declaration.
pub(super) fn get_function_definitions(variable: &ScopeVariable) -> Option<Vec<Definition>> {
    if variable.defs.len() <= 1 {
        return None;
    }
    if !variable.defs.iter().all(|d| d.kind == DefKind::FunctionName) {
        return None;
    }
    let overloads: Vec<Definition> = variable
        .defs
        .iter()
        .copied()
        .filter(|d| d.node.is_some_and(|n| n.body().is_none()))
        .collect();
    if overloads.is_empty() { Some(variable.defs.clone()) } else { Some(overloads) }
}

/// Upstream `hasGeneratorFunctionImplementation`.
pub(super) fn has_generator_function_implementation(definitions: &[Definition]) -> bool {
    definitions.iter().any(|d| {
        d.node.is_some_and(|n| is_function_value(Some(n)) && generator_token(n).is_some())
    })
}

impl Runner<'_, '_> {
    /// Judges an expression by its `JSDoc` or checker type.
    pub(super) fn checker_kind(&mut self, node: P<Node>) -> ExprKind {
        let kind = self.jsdoc_kind_of(node);
        if kind != ExprKind::None {
            return kind;
        }
        let t = self.type_of(node);
        let name = t.symbol().map_or("", |s| s.name());
        if name == "Array" || name == "ReadonlyArray" || typed_array_name(name) {
            return ExprKind::Array;
        }
        if matches!(
            name,
            "Map" | "ReadonlyMap" | "WeakMap" | "URLSearchParams" | "Headers" | "FormData"
        ) {
            return ExprKind::Keyed;
        }
        if name == "RegExp" {
            return ExprKind::Regexp;
        }
        if matches!(name, "Set" | "ReadonlySet") {
            return ExprKind::Set;
        }
        if t.flags().intersects(TypeFlags::StringLike) {
            return ExprKind::String;
        }
        if name == "WeakSet" {
            return ExprKind::WeakSet;
        }
        ExprKind::None
    }

    /// Upstream `getStaticExpressionBooleanState`.
    fn get_static_expression_boolean_state(&mut self, node: P<Node>) -> BooleanState {
        if node.kind() == Kind::Identifier {
            return BooleanState::Unknown;
        }
        let Some(value) = static_value_of(Some(node), &mut FxHashSet::default(), self) else {
            return BooleanState::Unknown;
        };
        if matches!(value, StaticValue::Null) || self.has_jsdoc_type_reference(Some(node)) {
            return BooleanState::Unknown;
        }
        if matches!(value, StaticValue::Bool(_)) {
            BooleanState::Boolean
        } else {
            BooleanState::NonBoolean
        }
    }

    /// Upstream `hasPotentiallyMutableExpression`.
    fn has_potentially_mutable_expression(&mut self, node: Option<P<Node>>) -> bool {
        let Some(node) = node else {
            return false;
        };
        if node.kind() == Kind::Identifier {
            let Some(variable) = self.variable_of(node) else {
                return false;
            };
            if variable.defs.len() != 1 {
                return false;
            }
            let definition = variable.defs[0];
            if definition.kind != DefKind::Variable {
                return false;
            }
            let Some(init) = definition.node.and_then(init_of) else {
                return false;
            };
            return init.kind() == Kind::PropertyAccessExpression
                && self.has_potentially_mutable_expression(Some(init));
        }
        if !matches!(node.kind(), Kind::PropertyAccessExpression | Kind::ElementAccessExpression) {
            return false;
        }
        let Some(object) = expr_of(node) else {
            return false;
        };
        if object.kind() != Kind::Identifier {
            return false;
        }
        let Some(variable) = self.variable_of(object) else {
            return false;
        };
        if variable.defs.len() != 1 {
            return false;
        }
        let definition = variable.defs[0];
        definition.kind == DefKind::Variable
            && definition
                .node
                .and_then(init_of)
                .is_some_and(|init| init.kind() == Kind::ObjectLiteralExpression)
    }

    /// Upstream `getDerivedExpressionBooleanState`.
    fn get_derived_expression_boolean_state(
        &mut self,
        node: P<Node>,
        visited: &mut FxHashSet<P<Symbol>>,
        function_values_are_boolean: bool,
    ) -> BooleanState {
        if node.kind() == Kind::Identifier {
            return self
                .get_known_identifier_boolean_state(node, visited, function_values_are_boolean)
                .unwrap_or(BooleanState::Unknown);
        }
        if let Some(wrapped) = get_wrapped_expression(node) {
            return self.get_expression_boolean_state(
                Some(wrapped),
                visited,
                function_values_are_boolean,
            );
        }
        match node.kind() {
            Kind::BinaryExpression => {
                let binary = node.as_binary_expression();
                let op = binary.operator_token.kind();
                if op == Kind::EqualsToken || op == Kind::CommaToken {
                    return self.get_expression_boolean_state(
                        Some(binary.right()),
                        visited,
                        function_values_are_boolean,
                    );
                }
                if is_assignment_operator(op) {
                    return BooleanState::Unknown;
                }
            }
            Kind::ConditionalExpression => {
                let cond = node.as_conditional_expression();
                let when_true = self.get_expression_boolean_state(
                    Some(cond.when_true),
                    visited,
                    function_values_are_boolean,
                );
                let when_false = self.get_expression_boolean_state(
                    Some(cond.when_false),
                    visited,
                    function_values_are_boolean,
                );
                return combine_boolean_states(&[when_true, when_false]);
            }
            _ => {}
        }
        BooleanState::Unknown
    }

    /// Upstream `getExpressionBooleanState`.
    pub(super) fn get_expression_boolean_state(
        &mut self,
        node: Option<P<Node>>,
        visited: &mut FxHashSet<P<Symbol>>,
        function_values_are_boolean: bool,
    ) -> BooleanState {
        let Some(node) = node else {
            return BooleanState::Unknown;
        };
        if is_function_value(Some(node)) {
            if function_values_are_boolean {
                return self.get_function_boolean_state(node, visited);
            }
            return BooleanState::NonBoolean;
        }
        if node.kind() == Kind::Identifier
            && (self.has_jsdoc_type_reference(Some(node))
                || self.type_information_has_call_signatures(node))
            && let Some(state) =
                self.get_known_identifier_boolean_state(node, visited, function_values_are_boolean)
        {
            return state;
        }
        let default_state = TypeState::new();
        let annotation = type_annotation_of(node);
        if !self.has_unresolved_type_parameter_reference(
            annotation,
            &default_state,
            Some(node),
            false,
        ) {
            if function_values_are_boolean {
                let state = self.get_function_return_type_information_boolean_state(Some(node), false);
                if state != BooleanState::Unknown {
                    return state;
                }
                if self.get_function_return_type_information_boolean_state(Some(node), true)
                    == BooleanState::Boolean
                {
                    return BooleanState::Unknown;
                }
            }
            let state =
                self.get_type_information_boolean_state(node, function_values_are_boolean, true);
            if state != BooleanState::Unknown {
                return state;
            }
        }
        let state = self.get_direct_type_annotation_boolean_state(
            annotation,
            &TypeState::from_flags(Some(function_values_are_boolean), None),
        );
        if state != BooleanState::Unknown {
            return state;
        }
        if !self.has_potentially_mutable_expression(Some(node))
            && self.is_boolean_expression(Some(node), visited)
        {
            return BooleanState::Boolean;
        }
        let state = self.get_static_expression_boolean_state(node);
        if state != BooleanState::Unknown {
            return state;
        }
        let state = get_simple_expression_boolean_state(node);
        if state != BooleanState::Unknown {
            return state;
        }
        self.get_derived_expression_boolean_state(node, visited, function_values_are_boolean)
    }

    /// Upstream `getKnownIdentifierBooleanState`. Returns `None` where upstream returns `undefined`.
    fn get_known_identifier_boolean_state(
        &mut self,
        node: P<Node>,
        visited: &mut FxHashSet<P<Symbol>>,
        function_values_are_boolean: bool,
    ) -> Option<BooleanState> {
        let variable = self.variable_of(node)?;
        if get_supported_variable_definition(&variable).is_none()
            && get_function_definitions(&variable).is_none()
        {
            return None;
        }
        Some(self.get_variable_boolean_state(&variable, visited, function_values_are_boolean))
    }

    /// Upstream `getFunctionBooleanState`.
    fn get_function_boolean_state(
        &mut self,
        node: P<Node>,
        visited: &mut FxHashSet<P<Symbol>>,
    ) -> BooleanState {
        if generator_token(node).is_some() {
            return BooleanState::NonBoolean;
        }
        let is_async = has_async_modifier(node);
        if let Some(annotation) = self.jsdoc_function_return(node) {
            let state = if is_async {
                BooleanState::Unknown
            } else {
                js_boolean_state(&annotation, true, false)
            };
            if state == BooleanState::Unknown {
                return self.get_function_return_type_information_boolean_state(Some(node), false);
            }
            return state;
        }
        let state_from_return_type = self.get_promised_return_type_boolean_state(node.type_node());
        if state_from_return_type != BooleanState::Unknown {
            return state_from_return_type;
        }
        let empty_state = TypeState::new();
        if self.has_unresolved_type_parameter_reference(
            node.type_node(),
            &empty_state,
            Some(node),
            false,
        ) {
            return self.get_function_return_type_information_boolean_state(Some(node), true);
        }
        self.get_function_boolean_state_rest(node, is_async, visited)
    }

    fn get_function_boolean_state_rest(
        &mut self,
        node: P<Node>,
        is_async: bool,
        visited: &mut FxHashSet<P<Symbol>>,
    ) -> BooleanState {
        let state_from_direct_return = if is_async {
            BooleanState::Unknown
        } else {
            self.get_type_annotation_boolean_state(
                node.type_node(),
                &TypeState::from_flags(Some(false), None),
            )
        };
        if state_from_direct_return == BooleanState::Boolean {
            return BooleanState::Boolean;
        }
        if self.get_promised_type_annotation_boolean_state(
            node.type_node(),
            &TypeState::from_flags(Some(false), None),
        ) == BooleanState::Boolean
        {
            return BooleanState::Unknown;
        }
        let state_from_type_info = if is_async {
            BooleanState::Unknown
        } else {
            self.get_type_information_boolean_state(node, true, true)
        };
        if state_from_type_info == BooleanState::Boolean {
            return BooleanState::Boolean;
        }
        let state = self.get_function_return_type_information_boolean_state(Some(node), false);
        if state != BooleanState::Unknown {
            return state;
        }
        let state = self.get_function_return_type_information_boolean_state(Some(node), true);
        if state != BooleanState::Unknown {
            return if state == BooleanState::NonBoolean {
                BooleanState::NonBoolean
            } else {
                BooleanState::Unknown
            };
        }
        if state_from_direct_return != BooleanState::Unknown {
            return state_from_direct_return;
        }
        if is_async && self.has_nullable_type(Some(node)) {
            return BooleanState::Unknown;
        }
        if state_from_type_info != BooleanState::Unknown {
            return state_from_type_info;
        }
        self.get_function_body_boolean_state(node, visited)
    }

    /// Upstream `getPromisedReturnTypeBooleanState`.
    fn get_promised_return_type_boolean_state(&mut self, type_node: Option<P<Node>>) -> BooleanState {
        let default_state = TypeState::new();
        if self.has_unresolved_type_parameter_reference(type_node, &default_state, type_node, false)
        {
            return BooleanState::Unknown;
        }
        if type_node.is_some()
            && self.is_callable_type_annotation(type_node, &TypeState::new(), &FxHashSet::default())
        {
            return BooleanState::NonBoolean;
        }
        let state = self.get_promised_type_annotation_boolean_state(
            type_node,
            &TypeState::from_flags(Some(false), Some(false)),
        );
        if state != BooleanState::Unknown {
            return state;
        }
        if self.get_promised_type_annotation_boolean_state(
            type_node,
            &TypeState::from_flags(Some(false), None),
        ) == BooleanState::NonBoolean
        {
            return BooleanState::NonBoolean;
        }
        BooleanState::Unknown
    }

    /// Upstream `getFunctionBodyBooleanState`.
    pub(super) fn get_function_body_boolean_state(
        &mut self,
        node: P<Node>,
        visited: &mut FxHashSet<P<Symbol>>,
    ) -> BooleanState {
        let Some(body) = node.body() else {
            return BooleanState::Unknown;
        };
        if let Some(return_expr) = function_return_expression(node) {
            return self.get_expression_boolean_state(Some(return_expr), visited, false);
        }
        if body.kind() != Kind::Block {
            return BooleanState::Unknown;
        }
        let statements = body.statements();
        if statements.is_empty()
            || (statements.len() == 1 && statements[0].kind() == Kind::ReturnStatement)
        {
            return BooleanState::NonBoolean;
        }
        BooleanState::Unknown
    }

    /// Upstream `getDefinitionBooleanState`.
    fn get_definition_boolean_state(
        &mut self,
        definition: Definition,
        visited: &mut FxHashSet<P<Symbol>>,
        function_values_are_boolean: bool,
    ) -> BooleanState {
        if let Some(annotation) = self.definition_value_tag(definition) {
            let state = js_boolean_state(&annotation, true, function_values_are_boolean);
            if state == BooleanState::Unknown {
                return definition.name.map_or(BooleanState::Unknown, |name| {
                    self.get_type_information_boolean_state(name, function_values_are_boolean, true)
                });
            }
            return state;
        }
        let state_from_type_ann = self.get_direct_type_annotation_boolean_state(
            declared_type_of_name(definition.name),
            &TypeState::from_flags(Some(function_values_are_boolean), None),
        );
        if state_from_type_ann != BooleanState::Unknown {
            return state_from_type_ann;
        }
        match definition.kind {
            DefKind::Parameter => {
                return self.get_parameter_boolean_state(
                    definition,
                    visited,
                    function_values_are_boolean,
                );
            }
            DefKind::Variable => {
                if let Some(decl_node) = definition.node {
                    if decl_node
                        .parent()
                        .and_then(|p| p.parent())
                        .is_some_and(|gp| gp.kind() == Kind::ForInStatement)
                    {
                        return BooleanState::NonBoolean;
                    }
                    return self.get_expression_boolean_state(
                        init_of(decl_node),
                        visited,
                        function_values_are_boolean,
                    );
                }
                return BooleanState::Unknown;
            }
            DefKind::FunctionName | DefKind::Type | DefKind::Other => {}
        }
        if function_values_are_boolean
            && let Some(decl_node) = definition.node
        {
            return self.get_function_boolean_state(decl_node, visited);
        }
        BooleanState::NonBoolean
    }

    /// Upstream `getParameterBooleanState`.
    fn get_parameter_boolean_state(
        &mut self,
        definition: Definition,
        visited: &mut FxHashSet<P<Symbol>>,
        function_values_are_boolean: bool,
    ) -> BooleanState {
        if !is_function_value(definition.node) {
            return BooleanState::Unknown;
        }
        let Some(init) = definition.param.and_then(init_of) else {
            return BooleanState::Unknown;
        };
        self.get_expression_boolean_state(Some(init), visited, function_values_are_boolean)
    }

    /// Upstream `getReferenceWriteBooleanState`.
    fn get_reference_write_boolean_state(
        &mut self,
        reference: Reference,
        visited: &mut FxHashSet<P<Symbol>>,
        function_values_are_boolean: bool,
    ) -> BooleanState {
        let Some(parent) = reference.identifier.parent() else {
            return BooleanState::Unknown;
        };
        if parent.kind() == Kind::ForInStatement || is_update_operator(parent) {
            return BooleanState::NonBoolean;
        }
        if parent.kind() == Kind::BinaryExpression {
            let binary = parent.as_binary_expression();
            let op = binary.operator_token.kind();
            if is_assignment_operator(op) && op != Kind::EqualsToken && !is_logical_assignment(op) {
                return BooleanState::NonBoolean;
            }
            if is_assignment_operator(op) && binary.left == reference.identifier {
                return self.get_expression_boolean_state(
                    reference.write_expr,
                    visited,
                    function_values_are_boolean,
                );
            }
        }
        BooleanState::Unknown
    }

    /// Upstream `getVariableBooleanState`.
    pub(super) fn get_variable_boolean_state(
        &mut self,
        variable: &ScopeVariable,
        visited: &mut FxHashSet<P<Symbol>>,
        function_values_are_boolean: bool,
    ) -> BooleanState {
        if !visited.insert(variable.symbol) {
            return BooleanState::Unknown;
        }
        let result = self.get_variable_boolean_state_inner(
            variable,
            visited,
            function_values_are_boolean,
        );
        visited.remove(&variable.symbol);
        result
    }

    fn get_variable_boolean_state_inner(
        &mut self,
        variable: &ScopeVariable,
        visited: &mut FxHashSet<P<Symbol>>,
        function_values_are_boolean: bool,
    ) -> BooleanState {
        let function_definitions = get_function_definitions(variable);
        let definition = get_supported_variable_definition(variable);
        if function_definitions.is_none() && definition.is_none() {
            return BooleanState::Unknown;
        }

        let mut result = match (function_definitions, definition) {
            (Some(_), _) if !function_values_are_boolean => BooleanState::NonBoolean,
            (Some(fn_defs), _) => {
                if has_generator_function_implementation(&variable.defs) {
                    BooleanState::NonBoolean
                } else {
                    let states: Vec<BooleanState> = fn_defs
                        .into_iter()
                        .map(|fn_def| {
                            fn_def.node.map_or(BooleanState::Unknown, |n| {
                                self.get_function_boolean_state(n, visited)
                            })
                        })
                        .collect();
                    combine_boolean_states(&states)
                }
            }
            (None, Some(def)) => {
                self.get_definition_boolean_state(def, visited, function_values_are_boolean)
            }
            (None, None) => BooleanState::Unknown,
        };

        let mut write_states = Vec::new();
        for &reference in &variable.refs {
            let parent_is_write_special = reference.identifier.parent().is_some_and(|p| {
                p.kind() == Kind::ForInStatement || is_update_operator(p)
            });
            if reference.write_expr.is_some() || parent_is_write_special {
                write_states.push(self.get_reference_write_boolean_state(
                    reference,
                    visited,
                    function_values_are_boolean,
                ));
            }
        }
        if !write_states.is_empty() {
            let mut combined = Vec::with_capacity(write_states.len() + 1);
            combined.push(result);
            combined.extend_from_slice(&write_states);
            result = combine_variable_boolean_states(&combined);
        }
        if result == BooleanState::Unknown
            && function_values_are_boolean
            && self.is_boolean_variable(variable, visited)
        {
            result = BooleanState::Boolean;
        }
        result
    }

    /// Upstream `isBooleanVariable`.
    pub(super) fn is_boolean_variable(
        &mut self,
        variable: &ScopeVariable,
        visited: &mut FxHashSet<P<Symbol>>,
    ) -> bool {
        if let Some(function_definitions) = get_function_definitions(variable) {
            if has_generator_function_implementation(&variable.defs) {
                return false;
            }
            return function_definitions
                .into_iter()
                .all(|def| self.is_boolean_function_definition(def));
        }
        let Some(definition) = get_supported_variable_definition(variable) else {
            return false;
        };
        let name = definition.name;
        if declared_type_of_name(name).is_some() || self.definition_value_tag(definition).is_some()
        {
            return self.is_boolean_type_annotated_value(definition);
        }
        if definition.kind == DefKind::Parameter {
            if !is_function_value(definition.node) {
                return false;
            }
            let Some(init) = definition.param.and_then(init_of) else {
                return false;
            };
            return self.is_boolean_expression(Some(init), &mut FxHashSet::default());
        }
        if !self.has_potentially_mutable_expression(name)
            && self.is_boolean_expression(name, &mut FxHashSet::default())
        {
            return true;
        }
        if definition.kind == DefKind::Variable {
            let init = definition.node.and_then(init_of);
            if self.has_potentially_mutable_expression(init) {
                return false;
            }
            return self.is_boolean_value(init, visited);
        }
        definition.kind == DefKind::FunctionName && self.is_boolean_function_definition(definition)
    }

    /// Upstream `isBooleanValue`.
    fn is_boolean_value(
        &mut self,
        node: Option<P<Node>>,
        visited: &mut FxHashSet<P<Symbol>>,
    ) -> bool {
        if let Some(function_node) = get_function_value(node) {
            return self.is_boolean_function_value(function_node);
        }
        ((self.is_boolean_function_reference(node, &mut FxHashSet::default())
            || self.is_boolean_returning_function_reference(node)
            || self.get_function_return_type_information_boolean_state(node, false)
                == BooleanState::Boolean)
            && self.get_expression_boolean_state(node, visited, true) == BooleanState::Boolean)
            || self.is_boolean_expression(node, &mut FxHashSet::default())
    }

    /// Upstream `isBooleanFunctionDefinition`.
    fn is_boolean_function_definition(&mut self, definition: Definition) -> bool {
        definition.kind == DefKind::FunctionName
            && definition
                .node
                .is_some_and(|n| is_function_value(Some(n)) && self.is_boolean_function_value(n))
    }

    /// Upstream `isBooleanFunctionValue`.
    fn is_boolean_function_value(&mut self, node: P<Node>) -> bool {
        if generator_token(node).is_some() {
            return false;
        }
        if let Some(annotation) = self.jsdoc_function_return(node) {
            let state = js_boolean_state(&annotation, false, false);
            return (!has_async_modifier(node) && state == BooleanState::Boolean)
                || (state == BooleanState::Unknown
                    && self.get_function_return_type_information_boolean_state(Some(node), false)
                        == BooleanState::Boolean);
        }
        if self.has_boolean_return_type(node) {
            return true;
        }
        if has_async_modifier(node) {
            return false;
        }
        if node.type_node().is_some()
            && self.get_type_annotation_boolean_state(
                node.type_node(),
                &TypeState::from_flags(Some(false), None),
            ) != BooleanState::Boolean
            && self.get_type_information_boolean_state(node, true, true) != BooleanState::Boolean
        {
            return false;
        }
        self.get_direct_type_annotation_boolean_state(
            node.type_node(),
            &TypeState::from_flags(Some(false), Some(false)),
        ) == BooleanState::Boolean
            || self.is_boolean_function(node, &mut FxHashSet::default())
    }

    /// Upstream `hasBooleanReturnType`.
    pub(super) fn has_boolean_return_type(&mut self, node: P<Node>) -> bool {
        self.get_promised_return_type_boolean_state(node.type_node()) == BooleanState::Boolean
            || self.get_function_return_type_information_boolean_state(Some(node), false)
                == BooleanState::Boolean
    }

    /// Upstream `getJSDocumentFunctionReturnType`.
    fn jsdoc_function_return(&self, node: P<Node>) -> Option<JsAnnotation> {
        let annotation = self.return_annotation(node)?;
        if js_document_type(
            &annotation,
            JsTypeOptions {
                targets: JS_PROMISE_TARGETS,
                treat_mixed_union_as_target: true,
                ..Default::default()
            },
        ) == JsMatch::Target
        {
            return None;
        }
        Some(annotation)
    }

    /// Upstream `isBooleanTypeAnnotatedValue`.
    fn is_boolean_type_annotated_value(&mut self, definition: Definition) -> bool {
        let name = definition.name;
        let Some(annotation_node) = declared_type_of_name(name) else {
            let Some(annotation) = self.definition_value_tag(definition) else {
                return false;
            };
            let state = js_boolean_state(
                &JsAnnotation { typ: annotation.typ, optional: false, name_range: None },
                false,
                true,
            );
            return state == BooleanState::Boolean
                || (state == BooleanState::Unknown
                    && name.is_some_and(|n| {
                        self.get_type_information_boolean_state(n, true, false)
                            == BooleanState::Boolean
                    }));
        };
        if self.has_missing_required_type_arguments(Some(annotation_node)) {
            return false;
        }
        self.is_boolean_type_annotation(Some(annotation_node), &mut FxHashSet::default())
            || self.is_boolean_function_like_type_annotation(Some(annotation_node))
            || (!self.is_function_type_annotation_node(Some(annotation_node))
                && self.get_direct_type_annotation_boolean_state(
                    Some(annotation_node),
                    &TypeState::from_flags(Some(true), Some(false)),
                ) == BooleanState::Boolean)
    }

    /// Upstream `isBooleanFunctionLikeTypeAnnotation`.
    pub(super) fn is_boolean_function_like_type_annotation(
        &mut self,
        node: Option<P<Node>>,
    ) -> bool {
        self.is_boolean_function_type_annotation(node, &mut FxHashSet::default())
            || self.get_function_type_annotation_boolean_state(
                node,
                &TypeState::from_flags(Some(true), None),
            ) == BooleanState::Boolean
            || (self.is_callable_type_annotation(node, &TypeState::new(), &FxHashSet::default())
                && self.get_direct_type_annotation_boolean_state(
                    node,
                    &TypeState::from_flags(None, Some(false)),
                ) == BooleanState::Boolean)
    }

    fn is_function_type_annotation_node(&mut self, node: Option<P<Node>>) -> bool {
        is_function_type_annotation(node, self)
    }
}
