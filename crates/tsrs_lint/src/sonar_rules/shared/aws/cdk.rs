//! AWS CDK rule template and argument checking helpers,
//! ported from `internal/sonar/aws/cdk.go` (`SonarJS` `rules/helpers/aws/cdk.ts`).

use rustc_hash::FxHashSet;
use tsrs_ast::{Kind, Node};
use tsrs_core::{P, jsnum};

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};

use super::super::{
    callee, get_fully_qualified_name, get_property, get_scope_manager, get_unique_write_usage,
    get_unique_write_usage_or_node, get_value_of_expression, get_variable_from_name,
    has_chain_expression_parent, is_array_expression, is_identifier, is_literal,
    is_member_expression, is_object_expression, is_undefined, property_value, unparen,
};

/// Default argument index inspected by [`check_arguments`] (the third argument, `props`).
pub const OPTIONS_ARGUMENT_POSITION: usize = 2;

/// Symbol fully qualified name, e.g. `aws-cdk-lib.aws_sns.Topic`.
pub type FullyQualifiedName = String;

/// Callback invoked for a matching `NewExpression`.
pub type NewExpressionCallback = Box<dyn FnMut(&mut RuleContext<'_>, P<Node>)>;

/// Callback invoked for a matching `CallExpression` (or method `NewExpression`), receiving
/// the normalized callee FQN.
pub type CallExpressionCallback = Box<dyn FnMut(&mut RuleContext<'_>, P<Node>, &str)>;

/// Custom predicate for [`ValuesByType::custom_checker`]; returns `true` when the value is
/// disallowed.
pub type CustomValueChecker = Box<dyn Fn(&mut RuleContext<'_>, P<Node>) -> bool>;

type ConsumerFactory = Box<dyn FnMut(&mut RuleContext<'_>) -> Vec<ConsumerEntry>>;

/// Callback set for one fully qualified name (`AwsCdkConsumer` / `AwsCdkCallback`).
///
/// - `new_expression` runs for `new X(...)` where the callee's normalized name equals the
///   entry's normalized FQN.
/// - `call_expression` runs for a call `X(...)` whose callee matches `function_name`,
///   `methods`, or the FQN itself; it receives the normalized callee FQN.
/// - When `function_name` is set (and non-empty), the call matches only
///   `<FQN>.<function_name>`.
/// - When `methods` is set (and `function_name` is not), the call matches `<FQN>` followed
///   by a dotted sequence of names that are all in `methods` (or empty).
/// - With neither, the call matches only `<FQN>` itself.
#[derive(Default)]
pub struct Consumer {
    pub function_name: Option<String>,
    pub methods: Option<Vec<String>>,
    pub call_expression: Option<CallExpressionCallback>,
    pub new_expression: Option<NewExpressionCallback>,
}

/// Binds a fully qualified name (dashes are normalized to underscores) to its [`Consumer`].
/// Corresponds to one `key: value` entry of `AwsCdkConsumerMap`.
pub struct ConsumerEntry {
    pub fqn: FullyQualifiedName,
    pub consumer: Consumer,
}

impl ConsumerEntry {
    pub fn new(fqn: impl Into<String>, consumer: Consumer) -> Self {
        Self { fqn: fqn.into(), consumer }
    }
}

/// Builds a [`Consumer`] that only matches `NewExpression` nodes (the `TypeScript` function
/// consumer form).
pub fn new_consumer(f: impl FnMut(&mut RuleContext<'_>, P<Node>) + 'static) -> Consumer {
    Consumer { new_expression: Some(Box::new(f)), ..Default::default() }
}

/// A `JavaScript` primitive literal value used by [`PrimitiveValues`].
#[derive(Clone, Debug, PartialEq)]
pub enum PrimitiveValue {
    String(String),
    Number(f64),
    Bool(bool),
    Null,
}

impl From<&str> for PrimitiveValue {
    fn from(value: &str) -> Self {
        Self::String(value.to_owned())
    }
}

impl From<String> for PrimitiveValue {
    fn from(value: String) -> Self {
        Self::String(value)
    }
}

impl From<bool> for PrimitiveValue {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}

impl From<f64> for PrimitiveValue {
    fn from(value: f64) -> Self {
        Self::Number(value)
    }
}

impl From<i32> for PrimitiveValue {
    fn from(value: i32) -> Self {
        Self::Number(f64::from(value))
    }
}

impl From<u32> for PrimitiveValue {
    fn from(value: u32) -> Self {
        Self::Number(f64::from(value))
    }
}

impl From<i64> for PrimitiveValue {
    fn from(value: i64) -> Self {
        Self::Number(value as f64)
    }
}

/// Allowed (`valid`) and forbidden (`invalid`) primitive literal values.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PrimitiveValues {
    pub invalid: Vec<PrimitiveValue>,
    pub valid: Vec<PrimitiveValue>,
    pub case_insensitive: bool,
}

/// Allowed (`valid`) and forbidden (`invalid`) fully qualified names.
/// Dashes in the names are normalized to underscores before comparison.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FqnValues {
    pub invalid: Vec<FullyQualifiedName>,
    pub valid: Vec<FullyQualifiedName>,
}

/// Value constraints for [`check_arguments`] (`ValuesByType`).
#[derive(Default)]
pub struct ValuesByType {
    pub primitives: Option<PrimitiveValues>,
    pub fqns: Option<FqnValues>,
    pub custom_checker: Option<CustomValueChecker>,
}

/// Options configuring a [`Checker`] returned by [`check_arguments`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CheckOptions {
    /// When `true`, return the conflicting node instead of reporting it (`silent = true`).
    pub silent: bool,
    /// Zero-based index of the inspected argument (`position`, default `2`).
    pub position: usize,
}

impl Default for CheckOptions {
    fn default() -> Self {
        Self { silent: false, position: OPTIONS_ARGUMENT_POSITION }
    }
}

/// Argument checker returned by [`check_arguments`] (`AwsCdkCheckArguments`).
pub struct Checker {
    messages: Vec<RuleMessage>,
    needs_props: bool,
    property_path: Vec<String>,
    values: Option<ValuesByType>,
    options: CheckOptions,
}

impl Checker {
    /// Enables silent mode: [`Checker::check`] returns the offending node instead of reporting it.
    #[must_use]
    pub fn with_silent(mut self) -> Self {
        self.options.silent = true;
        self
    }

    /// Sets the zero-based argument position inspected by this checker (default `2`).
    #[must_use]
    pub fn with_position(mut self, position: usize) -> Self {
        self.options.position = position;
        self
    }

    /// Replaces both `silent` and `position` options on this checker.
    #[must_use]
    pub fn with_options(mut self, options: CheckOptions) -> Self {
        self.options = options;
        self
    }

    /// Adapts this checker to a `NewExpression` callback that ignores the returned node.
    pub fn consumer(self) -> NewExpressionCallback {
        Box::new(move |ctx, expr| {
            self.check(ctx, expr);
        })
    }

    /// Adapts this checker to a `CallExpression` callback that ignores the returned node and FQN.
    pub fn call_consumer(self) -> CallExpressionCallback {
        Box::new(move |ctx, expr, _| {
            self.check(ctx, expr);
        })
    }

    fn message_at_pos(&self, pos: usize) -> &RuleMessage {
        &self.messages[pos.min(self.messages.len() - 1)]
    }

    /// Inspects `expr` (`NewExpression` or `CallExpression`).
    ///
    /// In non-silent mode, reports diagnostics via `ctx.report_node` and returns `None`.
    /// In silent mode, returns the first conflicting node without reporting, or `None`.
    pub fn check(&self, ctx: &mut RuleContext<'_>, expr: P<Node>) -> Option<P<Node>> {
        let silent = self.options.silent;
        let argument = expr.arguments().get(self.options.position).map(|&arg| unparen(arg));

        // Argument not found or undefined.
        let Some(argument) = argument.filter(|&arg| !is_undefined(arg)) else {
            if self.needs_props
                && let Some(c) = callee(expr)
            {
                if silent {
                    return Some(c);
                }
                ctx.report_node(c, self.message_at_pos(0).clone());
            }
            return None;
        };

        let properties = match traverse_properties(
            NodeAndReport { node: argument, node_to_report: argument },
            &self.property_path,
            ctx,
            self.message_at_pos(0),
            self.needs_props,
            silent,
        ) {
            TraverseResult::Properties(props) => props,
            TraverseResult::EarlyReport(node) => return Some(node),
        };

        for property in properties {
            let Some(raw_value) = property_value(property.node) else {
                continue;
            };
            let prop_val = get_unique_write_usage_or_node(ctx, raw_value, true);

            if is_unresolved(prop_val, ctx) {
                continue;
            }

            // Property is undefined or an empty array, which is the undefined equivalent
            // for properties with an array-form where we expect multiple nested values.
            if is_undefined(prop_val)
                || (is_array_expression(prop_val)
                    && prop_val.as_array_literal_expression().elements.nodes().is_empty())
            {
                if self.needs_props {
                    let target = get_node_to_report(property);
                    if silent {
                        return Some(target);
                    }
                    ctx.report_node(target, self.message_at_pos(0).clone());
                }
                continue;
            }

            let invalid = self.message_at_pos(1);
            if let Some(values) = &self.values {
                // Value is expected to be a primitive (string, number, boolean, null).
                if let Some(primitives) = &values.primitives
                    && disallowed_value(ctx, prop_val, primitives)
                {
                    let target = get_node_to_report(property);
                    if silent {
                        return Some(target);
                    }
                    ctx.report_node(target, invalid.clone());
                }
                // Value is expected to be an identifier/member matching a specific FQN.
                if let Some(fqns) = &values.fqns
                    && disallowed_fqns(ctx, prop_val, fqns)
                {
                    let target = get_node_to_report(property);
                    if silent {
                        return Some(target);
                    }
                    ctx.report_node(target, invalid.clone());
                }
                // Value needs to be validated with a customized predicate.
                if let Some(custom_checker) = &values.custom_checker
                    && custom_checker(ctx, prop_val)
                {
                    let target = get_node_to_report(property);
                    if silent {
                        return Some(target);
                    }
                    ctx.report_node(target, invalid.clone());
                }
            }
        }

        None
    }
}

/// Builds a [`Checker`] for `AwsCdkCheckArguments(messageId, needsProps, propertyName, values)`.
///
/// - `messages`: one message, or two (`[omitted, invalid]`). Must not be empty.
/// - `needs_props`: whether an omitted argument or property is reported.
/// - `property_path`: one or more nested property names. Must not be empty.
/// - `values`: optional constraints on the resolved property value.
///
/// Use [`Checker::with_silent`] and [`Checker::with_position`] to configure silent mode and
/// argument index (defaults: not silent, position `2`).
pub fn check_arguments(
    messages: Vec<RuleMessage>,
    needs_props: bool,
    property_path: &[&str],
    values: Option<ValuesByType>,
) -> Checker {
    check_arguments_with_options(
        messages,
        needs_props,
        property_path,
        values,
        CheckOptions::default(),
    )
}

/// Like [`check_arguments`], taking explicit [`CheckOptions`].
pub fn check_arguments_with_options(
    messages: Vec<RuleMessage>,
    needs_props: bool,
    property_path: &[&str],
    values: Option<ValuesByType>,
    options: CheckOptions,
) -> Checker {
    assert!(!messages.is_empty(), "aws::check_arguments: at least one message is required");
    assert!(!property_path.is_empty(), "aws::check_arguments: property_path must not be empty");
    Checker {
        messages,
        needs_props,
        property_path: property_path.iter().copied().map(str::to_owned).collect(),
        values,
        options,
    }
}

struct NormalizedConsumer {
    fqn: String,
    consumer: Consumer,
}

/// Rule implementation for `AwsCdkTemplate` (`Template` and `StaticTemplate`).
pub struct AwsCdkTemplate {
    factory: Option<ConsumerFactory>,
    consumers: Vec<NormalizedConsumer>,
    has_call_expression_consumers: bool,
}

impl AwsCdkTemplate {
    /// Creates a template rule whose consumers are constructed once per file by `factory`.
    pub fn new(factory: impl FnMut(&mut RuleContext<'_>) -> Vec<ConsumerEntry> + 'static) -> Self {
        Self {
            factory: Some(Box::new(factory)),
            consumers: Vec::new(),
            has_call_expression_consumers: false,
        }
    }

    /// Creates a template rule with a static list of consumers that does not depend on `RuleContext`.
    pub fn static_entries(entries: Vec<ConsumerEntry>) -> Self {
        let mut rule =
            Self { factory: None, consumers: Vec::new(), has_call_expression_consumers: false };
        rule.load_entries(entries);
        rule
    }

    fn load_entries(&mut self, entries: Vec<ConsumerEntry>) {
        self.has_call_expression_consumers = false;
        self.consumers.clear();
        self.consumers.reserve(entries.len());
        for entry in entries {
            if entry.consumer.call_expression.is_some() {
                self.has_call_expression_consumers = true;
            }
            self.consumers.push(NormalizedConsumer {
                fqn: normalize_fqn(&entry.fqn),
                consumer: entry.consumer,
            });
        }
    }
}

impl Rule for AwsCdkTemplate {
    fn initialize(&mut self, context: &mut RuleContext<'_>) {
        if let Some(factory) = &mut self.factory {
            let entries = factory(context);
            self.load_entries(entries);
        }
    }

    fn listens_to(&self, listener: Listener) -> bool {
        matches!(listener, Listener::Enter(Kind::NewExpression | Kind::CallExpression))
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, context: &mut RuleContext<'_>) {
        if !matches!(listener, Listener::Enter(Kind::NewExpression | Kind::CallExpression)) {
            return;
        }
        let is_new = node.kind() == Kind::NewExpression;
        let Some(expr) = node.expression() else {
            return;
        };
        if !is_new && expr.kind() == Kind::ImportKeyword {
            return;
        }
        if node.arguments().iter().any(|arg| arg.kind() == Kind::SpreadElement) {
            return;
        }
        if !is_new && !self.has_call_expression_consumers {
            return;
        }
        let Some(raw) = get_fully_qualified_name(context, expr) else {
            return;
        };
        let fqn = normalize_fqn(&raw);
        for entry in &mut self.consumers {
            if is_new && fqn == entry.fqn {
                if let Some(cb) = &mut entry.consumer.new_expression {
                    cb(context, node);
                }
            } else if let Some(cb) = &mut entry.consumer.call_expression
                && is_method_call_parts(
                    entry.consumer.function_name.as_deref(),
                    entry.consumer.methods.as_deref(),
                    &fqn,
                    &entry.fqn,
                )
            {
                cb(context, node, &fqn);
            }
        }
    }
}

/// Builds an [`AwsCdkTemplate`] rule whose consumers are produced once per file by `factory`.
pub fn template(
    factory: impl FnMut(&mut RuleContext<'_>) -> Vec<ConsumerEntry> + 'static,
) -> AwsCdkTemplate {
    AwsCdkTemplate::new(factory)
}

/// Builds an [`AwsCdkTemplate`] rule from a static consumer list.
pub fn static_template(entries: Vec<ConsumerEntry>) -> AwsCdkTemplate {
    AwsCdkTemplate::static_entries(entries)
}

#[derive(Clone, Copy)]
struct NodeAndReport {
    node: P<Node>,
    node_to_report: P<Node>,
}

enum TraverseResult {
    Properties(Vec<NodeAndReport>),
    EarlyReport(P<Node>),
}

fn get_node_to_report(property: NodeAndReport) -> P<Node> {
    property_value(property.node_to_report).unwrap_or(property.node_to_report)
}

fn traverse_properties(
    node: NodeAndReport,
    property_path: &[String],
    ctx: &mut RuleContext<'_>,
    message: &RuleMessage,
    needs_prop: bool,
    silent: bool,
) -> TraverseResult {
    let property_name = &property_path[0];
    let next_elements = &property_path[1..];
    let mut properties = Vec::new();
    let mut children = Vec::new();

    if is_unresolved(node.node, ctx) {
        return TraverseResult::Properties(properties);
    }

    if let Some(obj_expr) = get_value_of_expression(ctx, node.node, &is_object_expression, true) {
        children.push(NodeAndReport { node: obj_expr, node_to_report: node.node_to_report });
    } else {
        let array_expr = get_value_of_expression(ctx, node.node, &is_array_expression, true);
        let elements =
            array_expr.map_or_default(|arr| arr.as_array_literal_expression().elements.nodes());

        if elements.is_empty() {
            if needs_prop {
                if silent {
                    return TraverseResult::EarlyReport(node.node_to_report);
                }
                ctx.report_node(node.node_to_report, message.clone());
            }
            return TraverseResult::Properties(properties);
        }

        for &raw_element in elements {
            let element = unparen(raw_element);
            if let Some(elem_obj_expr) =
                get_value_of_expression(ctx, element, &is_object_expression, true)
            {
                children.push(NodeAndReport { node: elem_obj_expr, node_to_report: element });
            }
        }
    }

    for mut child in children {
        let (property, found) = get_property(ctx, child.node, property_name);
        if !found {
            continue;
        }

        let Some(property) = property else {
            if needs_prop {
                if silent {
                    return TraverseResult::EarlyReport(node.node_to_report);
                }
                ctx.report_node(node.node_to_report, message.clone());
            }
            continue;
        };

        if next_elements.is_empty() {
            if child.node == child.node_to_report && object_has_property(child.node, property) {
                child.node_to_report = property;
            }
            child.node = property;
            properties.push(child);
        } else {
            let Some(prop_val) = property_value(property) else {
                continue;
            };
            if child.node == child.node_to_report && object_has_property(child.node, property) {
                child.node_to_report = prop_val;
            }
            child.node = prop_val;
            match traverse_properties(child, next_elements, ctx, message, needs_prop, silent) {
                TraverseResult::Properties(next_children) => properties.extend(next_children),
                early @ TraverseResult::EarlyReport(_) => return early,
            }
        }
    }

    TraverseResult::Properties(properties)
}

fn object_has_property(object: P<Node>, property: P<Node>) -> bool {
    if !is_object_expression(object) {
        return false;
    }
    object.as_object_literal_expression().properties.nodes().contains(&property)
}

fn literal_value(node: P<Node>) -> Option<PrimitiveValue> {
    match node.kind() {
        Kind::StringLiteral => Some(PrimitiveValue::String(node.text().to_owned())),
        Kind::NumericLiteral => Some(PrimitiveValue::Number(jsnum::from_string(node.text()).0)),
        Kind::TrueKeyword => Some(PrimitiveValue::Bool(true)),
        Kind::FalseKeyword => Some(PrimitiveValue::Bool(false)),
        Kind::NullKeyword => Some(PrimitiveValue::Null),
        // Regex and bigint literals match no primitive candidate.
        _ => None,
    }
}

fn primitive_equals(
    candidate: &PrimitiveValue,
    literal: &PrimitiveValue,
    case_insensitive: bool,
) -> bool {
    match (candidate, literal) {
        (PrimitiveValue::String(c), PrimitiveValue::String(s)) => {
            if case_insensitive {
                c.to_lowercase() == s.to_lowercase()
            } else {
                c == s
            }
        }
        (PrimitiveValue::Number(c), PrimitiveValue::Number(n)) => {
            #[expect(
                clippy::float_cmp,
                reason = "exact JS === comparison on numeric literal value"
            )]
            let eq = *c == *n;
            eq
        }
        (PrimitiveValue::Bool(c), PrimitiveValue::Bool(b)) => c == b,
        (PrimitiveValue::Null, PrimitiveValue::Null) => true,
        _ => false,
    }
}

fn disallowed_value(ctx: &mut RuleContext<'_>, node: P<Node>, values: &PrimitiveValues) -> bool {
    let Some(literal) = get_literal_value(ctx, node) else {
        return false;
    };
    let value = literal_value(literal);
    if !values.valid.is_empty() {
        let found = value.as_ref().is_some_and(|v| {
            values
                .valid
                .iter()
                .any(|candidate| primitive_equals(candidate, v, values.case_insensitive))
        });
        if !found {
            return true;
        }
    }
    value.as_ref().is_some_and(|v| {
        values
            .invalid
            .iter()
            .any(|candidate| primitive_equals(candidate, v, values.case_insensitive))
    })
}

/// Returns the `ESTree` `Literal` node the expression is, or the one a chain of
/// single-write identifiers leads to; `None` otherwise (`getLiteralValue`).
pub fn get_literal_value(ctx: &mut RuleContext<'_>, mut node: P<Node>) -> Option<P<Node>> {
    let mut seen = FxHashSet::default();
    loop {
        node = unparen(node);
        if is_literal(node) {
            return Some(node);
        }
        if !is_identifier(Some(node), &[]) {
            return None;
        }
        if !seen.insert(node) {
            return None;
        }
        node = get_unique_write_usage(ctx, node.text(), node)?;
    }
}

fn disallowed_fqns(ctx: &mut RuleContext<'_>, node: P<Node>, values: &FqnValues) -> bool {
    let normalized = get_fully_qualified_name(ctx, node).map(|raw| normalize_fqn(&raw));
    let present = normalized.as_deref().filter(|s| !s.is_empty());

    if !values.valid.is_empty()
        && present.is_none_or(|fqn| !values.valid.iter().any(|v| normalize_fqn(v) == fqn))
    {
        return true;
    }
    present.is_some_and(|fqn| values.invalid.iter().any(|v| normalize_fqn(v) == fqn))
}

/// Reports whether a normalized callee `fqn` matches `callback` for a normalized `expected` FQN.
pub fn is_method_call(callback: &Consumer, fqn: &str, expected: &str) -> bool {
    is_method_call_parts(
        callback.function_name.as_deref(),
        callback.methods.as_deref(),
        fqn,
        expected,
    )
}

fn is_method_call_parts(
    function_name: Option<&str>,
    methods: Option<&[String]>,
    fqn: &str,
    expected: &str,
) -> bool {
    if let Some(function_name) = function_name
        && !function_name.is_empty()
    {
        return fqn
            .strip_prefix(expected)
            .and_then(|rest| rest.strip_prefix('.'))
            .is_some_and(|name| name == function_name);
    }
    if let Some(methods) = methods
        && let Some(rest) = fqn.strip_prefix(expected)
    {
        return rest
            .split('.')
            .all(|name| name.is_empty() || methods.iter().any(|method| method == name));
    }
    fqn == expected
}

/// Normalizes a fully qualified name by replacing every `-` with `_` (`normalizeFQN`).
pub fn normalize_fqn(fqn: &str) -> String {
    fqn.replace('-', "_")
}

/// Reports whether `node` is unresolved: it has no non-empty FQN, is not `undefined`, and its
/// root identifier has no write references (`isUnresolved` in `SonarJS` `helpers/ast.ts`).
fn is_unresolved(node: P<Node>, ctx: &mut RuleContext<'_>) -> bool {
    let node = unparen(node);
    if get_fully_qualified_name(ctx, node).is_some_and(|fqn| !fqn.is_empty()) {
        return false;
    }
    if is_undefined(node) {
        return false;
    }
    let mut node_to_check = node;
    // ESTree wraps the maximal optional chain in a ChainExpression, which is not a
    // MemberExpression: the walk stops there.
    while is_member_expression(node_to_check) && !has_chain_expression_parent(node_to_check) {
        let Some(expr) = node_to_check.expression() else {
            break;
        };
        node_to_check = unparen(expr);
    }
    if is_identifier(Some(node_to_check), &[]) {
        let Some(var_id) = get_variable_from_name(ctx, node_to_check.text(), node) else {
            return true;
        };
        let sm_rc = get_scope_manager(ctx);
        let sm = sm_rc.borrow();
        let variable = sm.var(var_id);
        return !variable.references.iter().any(|&ref_id| sm.reference(ref_id).is_write());
    }
    false
}
