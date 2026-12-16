//! Port of `J-Floor/tsgolint`'s `internal/rules/solid_reactivity/` (itself a
//! port of `eslint-plugin-solid`'s `reactivity` rule, MIT License, Copyright (c)
//! 2021 Josh Wilson).
//!
//! Reports reactive values (props, signals, memos, stores) that are read outside
//! a tracked scope, and misuse of them: reassignment, uncalled signals,
//! expressions where a function is needed, async tracked scopes, and stale
//! captures.

mod esview;
mod index;
mod sync;
mod tracking;

use rustc_hash::{FxHashMap, FxHashSet};
use tsrs_ast::{self as ast, Kind, Node, SourceFile, Symbol};
use tsrs_checker::Checker;
use tsrs_core::P;
use tsrs_core::json::{JsonMap, Value};

use self::esview::{
    NameMatcher, argument_expression, es_params, es_parent, es_type, find_in_scope, find_parent,
    function_head_range, function_name, ignore_transparent_wrappers, is_function_node,
    is_program_or_function_node, is_props_by_name, unparen, unparen_opt,
};
use self::index::{Index, Reference, pattern_elements};
use self::sync::{INITIAL_PREFIX_REGEX, LOWER_CASE_START};
use self::tracking::{
    arithmetic_or_comparison, call_arguments, callee_of, contains_argument, is_computed_member,
    is_dom_attribute, is_jsx_element_or_fragment, jsx_attr_name, jsx_attributes_of, member_name,
    sign_operator,
};
use super::shared::solid_shared;
use crate::protocol::{Range, RuleMessage};
use crate::rule::{Listener, Rule, RuleContext};

pub use self::index::set_bare_names_for_testing;

fn message_template(id: &str) -> &'static str {
    match id {
        "noWrite" => {
            "The reactive variable '{{name}}' should not be reassigned or altered directly."
        }
        "untrackedReactive" => {
            "The reactive variable '{{name}}' should be used within JSX, a tracked scope (like createEffect), or inside an event handler function, or else changes will be ignored."
        }
        "expectedFunctionGotExpression" => {
            "The reactive variable '{{name}}' should be wrapped in a function for reactivity. This includes event handler bindings on native elements, which are not reactive like other JSX props."
        }
        "badSignal" => {
            "The reactive variable '{{name}}' should be called as a function when used in {{where}}."
        }
        "badUnnamedDerivedSignal" => {
            "This function should be passed to a tracked scope (like createEffect) or an event handler because it contains reactivity, or else changes will be ignored."
        }
        "shouldDestructure" => {
            "For proper analysis, array destructuring should be used to capture the {{nth}}result of this function call."
        }
        "shouldAssign" => {
            "For proper analysis, a variable should be used to capture the result of this function call."
        }
        "noAsyncTrackedScope" => {
            "This tracked scope should not be async. Solid's reactivity only tracks synchronously."
        }
        "readAfterAwait" => {
            "The reactive variable '{{name}}' is read after this computation suspends (at an 'await' or 'yield'), so changes to it won't be tracked. Read it before the first 'await' and store the result in a variable."
        }
        "staleCapture" => {
            "'{{captured}}' captures the value of the reactive variable '{{name}}' at setup, but a returned function reads the capture later — it will never update. Call '{{name}}' inside the returned function instead, or prefix '{{captured}}' with 'initial'/'default'/'static' if a one-time snapshot is intended."
        }
        "providerValue" => {
            "A context provider reads its 'value' prop only once, when it is created, so the reactive variable '{{name}}' will not stay up to date here. Pass the signal, memo, or store itself (or an object containing them) instead of reading it in JSX."
        }
        _ => "",
    }
}

fn message(id: &str, data: &[(&str, &str)]) -> RuleMessage {
    let mut text = message_template(id).to_owned();
    for &(key, value) in data {
        let placeholder = format!("{{{{{key}}}}}");
        text = text.replace(&placeholder, value);
    }
    RuleMessage { id: id.into(), description: text, help: String::new() }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum TrackedExpect {
    Function,
    CalledFunction,
    Expression,
}

/// One node allowed to hold reactivity.
#[derive(Clone, Copy)]
pub(super) struct TrackedScope {
    pub node: P<Node>,
    pub expect: TrackedExpect,
}

/// One entry of the function stack.
pub(super) struct ScopeItem {
    pub node: P<Node>,
    pub tracked_scopes: Vec<TrackedScope>,
    pub unnamed: Vec<P<Node>>, // nameless derived signals, in insertion order
    pub has_jsx: bool,
}

/// A signal, memo, props, or store, with the references still to be analysed.
struct ReactiveVar {
    pub sym: P<Symbol>,
    pub refs: Vec<Reference>,
    pub decl_scope: P<Node>,
}

enum ReportTarget {
    Node(P<Node>),
    Range(Range),
}

pub(super) struct PendingReport {
    pos: u32,
    target: ReportTarget,
    message: RuleMessage,
}

#[derive(Clone, Copy)]
enum ReactiveList {
    Signals,
    Props,
}

/// Per-file analysis state for [`SolidReactivity`].
struct ReactivityState {
    pub file: P<SourceFile>,
    pub idx: Index,
    pub v2: bool,
    pub stack: Vec<ScopeItem>,
    pub signals: Vec<ReactiveVar>,
    pub props: Vec<ReactiveVar>,
    pub sync_callbacks: FxHashSet<P<Node>>,
    pub async_tracked_scopes: FxHashSet<P<Node>>,
    pub suspension_cache: FxHashMap<P<Node>, Option<u32>>,
    pub provider_value_containers: FxHashSet<P<Node>>,
    pub pending: Vec<PendingReport>,
}

pub struct SolidReactivity {
    v2: bool,
    matches_custom: NameMatcher,
    module_sources: Vec<String>,
    state: Option<ReactivityState>,
}

impl SolidReactivity {
    pub fn new(options: &Value) -> Result<Self, String> {
        let map = extract_options_object(options)?;
        let (custom_reactive_functions, solid_version, module_sources) = match map {
            None => (Vec::new(), solid_shared::SolidVersion::default(), Vec::new()),
            Some(map) => {
                let custom = parse_optional_string_array(
                    map.get("customReactiveFunctions"),
                    "customReactiveFunctions",
                )?;
                let version = solid_shared::SolidVersion::parse(map.get("solidVersion"))
                    .map_err(|err| format!("solid-reactivity: {err}"))?;
                let sources =
                    parse_optional_string_array(map.get("moduleSources"), "moduleSources")?;
                (custom, version, sources)
            }
        };
        Ok(Self {
            v2: solid_version.0 >= 2,
            matches_custom: NameMatcher::new(&custom_reactive_functions),
            module_sources,
            state: None,
        })
    }
}

fn extract_options_object(options: &Value) -> Result<Option<&JsonMap>, String> {
    match options {
        Value::Null => Ok(None),
        Value::Object(map) => Ok(Some(map)),
        Value::Array(items) => match items.first() {
            None | Some(Value::Null) => Ok(None),
            Some(Value::Object(map)) => Ok(Some(map)),
            Some(_) => Err("solid-reactivity: options entry must be an object".into()),
        },
        _ => Err("solid-reactivity: options must be an object".into()),
    }
}

fn parse_optional_string_array(value: Option<&Value>, field: &str) -> Result<Vec<String>, String> {
    let Some(value) = value else {
        return Ok(Vec::new());
    };
    match value {
        Value::Null => Ok(Vec::new()),
        Value::Array(items) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                let Value::String(s) = item else {
                    return Err(format!("solid-reactivity: {field} entries must be strings"));
                };
                out.push(s.clone());
            }
            Ok(out)
        }
        _ => Err(format!("solid-reactivity: {field} must be an array of strings")),
    }
}

impl Rule for SolidReactivity {
    fn initialize(&mut self, context: &mut RuleContext<'_>) {
        let idx = Index::new(context.source_file, context.checker, &self.module_sources);
        let mut state = ReactivityState {
            file: context.source_file,
            idx,
            v2: self.v2,
            stack: Vec::new(),
            signals: Vec::new(),
            props: Vec::new(),
            sync_callbacks: FxHashSet::default(),
            async_tracked_scopes: FxHashSet::default(),
            suspension_cache: FxHashMap::default(),
            provider_value_containers: FxHashSet::default(),
            pending: Vec::new(),
        };
        // The program scope exists before any node is visited.
        state.push_scope(context.source_file.as_node());
        self.state = Some(state);
    }

    fn listens_to(&self, listener: Listener) -> bool {
        matches!(
            listener,
            Listener::Enter(
                Kind::JsxExpression
                    | Kind::JsxSpreadAttribute
                    | Kind::NewExpression
                    | Kind::TaggedTemplateExpression
                    | Kind::CallExpression
                    | Kind::VariableDeclaration
                    | Kind::BinaryExpression
                    | Kind::JsxElement
                    | Kind::JsxSelfClosingElement
                    | Kind::JsxFragment
                    | Kind::EndOfFile
                    | Kind::ArrowFunction
                    | Kind::FunctionExpression
                    | Kind::FunctionDeclaration
                    | Kind::MethodDeclaration
                    | Kind::Constructor
                    | Kind::GetAccessor
                    | Kind::SetAccessor
            ) | Listener::Exit(
                Kind::ArrowFunction
                    | Kind::FunctionExpression
                    | Kind::FunctionDeclaration
                    | Kind::MethodDeclaration
                    | Kind::Constructor
                    | Kind::GetAccessor
                    | Kind::SetAccessor
            )
        )
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, context: &mut RuleContext<'_>) {
        let Some(state) = self.state.as_mut() else {
            return;
        };
        match listener {
            Listener::Enter(
                Kind::JsxExpression
                | Kind::JsxSpreadAttribute
                | Kind::NewExpression
                | Kind::TaggedTemplateExpression,
            ) => {
                state.check_for_tracked_scopes(node, context.checker, &self.matches_custom);
            }
            Listener::Enter(Kind::CallExpression) => {
                state.check_for_tracked_scopes(node, context.checker, &self.matches_custom);
                state.check_for_sync_callbacks(node, context.checker);
                state.check_call_result_captured(node, context.checker);
            }
            Listener::Enter(Kind::VariableDeclaration) => {
                if let Some(init) = node.initializer() {
                    state.check_for_reactive_assignment(node.name(), init, context.checker);
                    state.check_for_tracked_scopes(node, context.checker, &self.matches_custom);
                }
            }
            Listener::Enter(Kind::BinaryExpression) => {
                if !ast::is_assignment_expression(node, false) {
                    return;
                }
                let binary = node.as_binary_expression();
                let left = unparen(binary.left);
                if !matches!(
                    left.kind(),
                    Kind::PropertyAccessExpression | Kind::ElementAccessExpression
                ) {
                    state.check_for_reactive_assignment(
                        Some(left),
                        unparen(binary.right()),
                        context.checker,
                    );
                }
                state.check_for_tracked_scopes(node, context.checker, &self.matches_custom);
            }
            Listener::Enter(Kind::JsxElement | Kind::JsxSelfClosingElement | Kind::JsxFragment) => {
                state.mark_jsx();
            }
            Listener::Enter(Kind::EndOfFile) => {
                state.on_program_exit(context);
            }
            Listener::Enter(
                Kind::ArrowFunction
                | Kind::FunctionExpression
                | Kind::FunctionDeclaration
                | Kind::MethodDeclaration
                | Kind::Constructor
                | Kind::GetAccessor
                | Kind::SetAccessor,
            ) => {
                state.on_function_enter(node, context.checker);
                state.on_jsx_function_child(node, context.checker);
            }
            Listener::Exit(
                Kind::ArrowFunction
                | Kind::FunctionExpression
                | Kind::FunctionDeclaration
                | Kind::MethodDeclaration
                | Kind::Constructor
                | Kind::GetAccessor
                | Kind::SetAccessor,
            ) => {
                state.on_function_exit(node, context.checker);
            }
            _ => {}
        }
    }
}

impl ReactivityState {
    // ---- scope stack ------------------------------------------------------

    pub(super) fn current_scope(&self) -> &ScopeItem {
        self.stack.last().expect("scope stack is non-empty")
    }

    pub(super) fn current_scope_mut(&mut self) -> &mut ScopeItem {
        self.stack.last_mut().expect("scope stack is non-empty")
    }

    pub(super) fn parent_scope(&self) -> Option<&ScopeItem> {
        if self.stack.len() < 2 { None } else { Some(&self.stack[self.stack.len() - 2]) }
    }

    pub(super) fn parent_scope_mut(&mut self) -> Option<&mut ScopeItem> {
        let len = self.stack.len();
        if len < 2 { None } else { Some(&mut self.stack[len - 2]) }
    }

    fn push_scope(&mut self, node: P<Node>) {
        self.stack.push(ScopeItem {
            node,
            tracked_scopes: Vec::new(),
            unnamed: Vec::new(),
            has_jsx: false,
        });
    }

    fn pop_scope(&mut self) {
        self.stack.pop();
    }

    /// Adds a variable's references to the signal list.
    pub(super) fn push_signal(&mut self, sym: P<Symbol>, decl_scope: P<Node>) {
        let refs = self.idx.refs_of(sym).to_vec();
        self.signals.push(ReactiveVar { sym, refs, decl_scope });
    }

    /// Adds a signal, or merges its declaration scope when it is already listed.
    pub(super) fn push_unique_signal(&mut self, sym: P<Symbol>, decl_scope: P<Node>) {
        if let Some(pos) = self.signals.iter().position(|s| s.sym == sym) {
            let existing = self.signals[pos].decl_scope;
            self.signals[pos].decl_scope =
                self.find_deepest_declaration_scope(existing, decl_scope);
            return;
        }
        self.push_signal(sym, decl_scope);
    }

    pub(super) fn push_props(&mut self, sym: P<Symbol>, decl_scope: P<Node>) {
        let refs = self.idx.refs_of(sym).to_vec();
        self.props.push(ReactiveVar { sym, refs, decl_scope });
    }

    /// Returns the deeper of two nested scope nodes.
    fn find_deepest_declaration_scope(&self, a: P<Node>, b: P<Node>) -> P<Node> {
        if a == b {
            return a;
        }
        for item in self.stack.iter().rev() {
            if a == item.node || b == item.node {
                return item.node;
            }
        }
        a
    }

    /// The nearest function of the reference, skipping sync callbacks, is the
    /// current scope.
    fn is_reference_in_current_scope(&self, ref_: Reference) -> bool {
        let mut parent_function = find_parent(ref_.identifier, is_program_or_function_node);
        while let Some(pf) = parent_function {
            if is_function_node(pf) && self.sync_callbacks.contains(&pf) {
                parent_function = find_parent(pf, is_program_or_function_node);
            } else {
                break;
            }
        }
        parent_function == Some(self.current_scope().node)
    }

    /// Visits the references in the current scope of a reactive list, then
    /// drops them from the list, as `ESLint`'s `consume*InScope` does. Variables
    /// pushed while visiting are visited too.
    fn consume_references(
        &mut self,
        which: ReactiveList,
        mut visit: impl FnMut(&mut Self, Reference, P<Node>),
    ) {
        let mut i = 0;
        loop {
            let list_len = match which {
                ReactiveList::Signals => self.signals.len(),
                ReactiveList::Props => self.props.len(),
            };
            if i >= list_len {
                break;
            }
            let refs = match which {
                ReactiveList::Signals => self.signals[i].refs.clone(),
                ReactiveList::Props => self.props[i].refs.clone(),
            };
            let mut in_scope = Vec::new();
            let mut not_in_scope = Vec::new();
            for ref_ in refs {
                if self.is_reference_in_current_scope(ref_) {
                    in_scope.push(ref_);
                } else {
                    not_in_scope.push(ref_);
                }
            }
            for ref_ in in_scope {
                let decl_scope = match which {
                    ReactiveList::Signals => self.signals[i].decl_scope,
                    ReactiveList::Props => self.props[i].decl_scope,
                };
                visit(self, ref_, decl_scope);
            }
            match which {
                ReactiveList::Signals => self.signals[i].refs = not_in_scope,
                ReactiveList::Props => self.props[i].refs = not_in_scope,
            }
            i += 1;
        }
        match which {
            ReactiveList::Signals => self.signals.retain(|v| !v.refs.is_empty()),
            ReactiveList::Props => self.props.retain(|v| !v.refs.is_empty()),
        }
    }

    // ---- reporting --------------------------------------------------------

    pub(super) fn report(&mut self, node: P<Node>, id: &str, data: &[(&str, &str)]) {
        let msg = message(id, data);
        let pos = solid_shared::range(self.file, node).pos;
        self.pending.push(PendingReport { pos, target: ReportTarget::Node(node), message: msg });
    }

    pub(super) fn report_range(&mut self, range: Range, id: &str, data: &[(&str, &str)]) {
        let msg = message(id, data);
        self.pending.push(PendingReport {
            pos: range.pos,
            target: ReportTarget::Range(range),
            message: msg,
        });
    }

    /// `Program:exit` of the original: the top-level scope is analysed, then
    /// the buffered reports are emitted in source order.
    fn on_program_exit(&mut self, context: &mut RuleContext<'_>) {
        self.on_function_exit(self.file.as_node(), context.checker);
        self.pending.sort_by_key(|p| p.pos);
        for pending in self.pending.drain(..) {
            match pending.target {
                ReportTarget::Node(node) => context.report_node(node, pending.message),
                ReportTarget::Range(range) => context.report_range(range, pending.message),
            }
        }
    }

    fn warn_should_destructure(&mut self, node: P<Node>, nth: &str) {
        let nth_value = if nth.is_empty() { String::new() } else { format!("{nth} ") };
        self.report(node, "shouldDestructure", &[("nth", &nth_value)]);
    }

    fn warn_should_assign(&mut self, node: P<Node>) {
        self.report(node, "shouldAssign", &[]);
    }

    // ---- functions --------------------------------------------------------

    fn mark_jsx(&mut self) {
        if let Some(scope) = self.stack.last_mut() {
            scope.has_jsx = true;
        }
    }

    /// Treats the one plain parameter of a function as props when the condition
    /// holds. Render props and template-literal callbacks are not components.
    fn mark_props_on_condition(
        &mut self,
        node: P<Node>,
        checker: &mut Checker,
        cond: impl FnOnce(&Self, P<Node>) -> bool,
    ) {
        let params = es_params(node);
        if params.len() != 1 {
            return;
        }
        let Some(param0) = params[0] else {
            return;
        };
        let (typ, _) = esview::es_parent_of(node);
        if matches!(typ, "JSXExpressionContainer" | "TemplateLiteral") {
            return;
        }
        if cond(self, param0)
            && let Some(sym) = self.idx.identifier_variable(checker, Some(param0))
        {
            self.push_props(sym, node);
        }
    }

    fn on_function_enter(&mut self, node: P<Node>, checker: &mut Checker) {
        if is_function_node(node) {
            if self.sync_callbacks.contains(&node) {
                // Sync callbacks (Array#forEach and certain primitives) open no scope.
                return;
            }
            self.mark_props_on_condition(node, checker, |_, props| is_props_by_name(props.text()));
        }
        self.push_scope(node);
    }

    /// Analyses one function scope as it is left.
    fn on_function_exit(&mut self, node: P<Node>, checker: &mut Checker) {
        if is_function_node(node) {
            self.mark_props_on_condition(node, checker, |state, props| {
                if is_props_by_name(props.text()) || !state.current_scope().has_jsx {
                    return false;
                }
                function_name(node)
                    .is_some_and(|name| !name.is_empty() && !LOWER_CASE_START.is_match(name))
            });
        }
        if is_function_node(node) && self.sync_callbacks.contains(&node) {
            return;
        }

        let taint = self.suspension_taint(node);
        let file = self.file;
        let is_read_after_suspension =
            |id: P<Node>| taint.is_some_and(|t| solid_shared::range(file, id).pos >= t);

        self.consume_references(ReactiveList::Signals, |state, ref_, decl_scope| {
            let identifier = ref_.identifier;
            if ref_.write {
                state.report(identifier, "noWrite", &[("name", identifier.text())]);
                return;
            }
            if identifier.kind() != Kind::Identifier {
                return;
            }
            let Some(parent) = es_parent(identifier) else {
                return;
            };
            let typ = es_type(Some(parent));
            if typ == "CallExpression"
                || (typ == "ArrayExpression" && es_type(es_parent(parent)) == "CallExpression")
            {
                // Calling the signal, or passing an array of signals to a call.
                if is_read_after_suspension(identifier) {
                    state.report(identifier, "readAfterAwait", &[("name", identifier.text())]);
                } else {
                    state.handle_tracked_scopes(identifier, decl_scope, checker);
                }
            } else if typ == "TemplateLiteral" {
                state.report(
                    identifier,
                    "badSignal",
                    &[("name", identifier.text()), ("where", "template literals")],
                );
            } else if typ == "BinaryExpression" && arithmetic_or_comparison(parent) {
                state.report(
                    identifier,
                    "badSignal",
                    &[("name", identifier.text()), ("where", "arithmetic or comparisons")],
                );
            } else if typ == "UnaryExpression" && sign_operator(parent) {
                state.report(
                    identifier,
                    "badSignal",
                    &[("name", identifier.text()), ("where", "unary expressions")],
                );
            } else if typ == "MemberExpression"
                && is_computed_member(parent)
                && unparen_opt(argument_expression(parent)) == Some(identifier)
            {
                state.report(
                    identifier,
                    "badSignal",
                    &[("name", identifier.text()), ("where", "property accesses")],
                );
            } else if typ == "JSXExpressionContainer"
                && !state.has_function_tracked_scope(identifier)
            {
                let element = es_parent(parent);
                if is_jsx_element_or_fragment(element)
                    || (!state.v2
                        && es_type(element) == "JSXAttribute"
                        && element.is_some_and(is_dom_attribute))
                {
                    state.report(
                        identifier,
                        "badSignal",
                        &[("name", identifier.text()), ("where", "JSX")],
                    );
                }
            }
        });

        self.consume_references(ReactiveList::Props, |state, ref_, decl_scope| {
            let identifier = ref_.identifier;
            if ref_.write {
                state.report(identifier, "noWrite", &[("name", identifier.text())]);
                return;
            }
            let Some(parent) = es_parent(identifier) else {
                return;
            };
            let typ = es_type(Some(parent));
            if typ == "MemberExpression" && unparen_opt(parent.expression()) == Some(identifier) {
                if let Some(assign) = es_parent(parent)
                    && es_type(Some(assign)) == "AssignmentExpression"
                    && unparen(assign.as_binary_expression().left) == parent
                {
                    // Writing to props or a store directly.
                    state.report(identifier, "noWrite", &[("name", identifier.text())]);
                } else if member_name(parent)
                    .is_some_and(|name| INITIAL_PREFIX_REGEX.is_match(name))
                {
                    // `props.initialCount`: the user chose a one-time read; do nothing.
                } else if is_read_after_suspension(identifier) {
                    state.report(identifier, "readAfterAwait", &[("name", identifier.text())]);
                } else {
                    state.handle_tracked_scopes(identifier, decl_scope, checker);
                }
            } else if identifier.kind() == Kind::Identifier
                && matches!(typ, "AssignmentExpression" | "VariableDeclarator")
            {
                if typ == "AssignmentExpression"
                    && unparen(parent.as_binary_expression().right()) == identifier
                    && unparen(parent.as_binary_expression().left).kind()
                        == Kind::PropertyAccessExpression
                {
                    // `this.state = state` stores the proxy itself, not a snapshot.
                } else {
                    state.handle_tracked_scopes(identifier, decl_scope, checker);
                }
            }
        });

        // Nameless derived signals must match a tracked scope of this function.
        let unnamed = self.current_scope().unnamed.clone();
        for fn_node in unnamed {
            if !self.is_tracked(fn_node) {
                let head = function_head_range(self.file, fn_node);
                self.report_range(head, "badUnnamedDerivedSignal", &[]);
            }
        }

        self.pop_scope();
    }

    /// The node falls under a tracked scope of the current function.
    fn is_tracked(&self, node: P<Node>) -> bool {
        self.current_scope().tracked_scopes.iter().any(|&ts| self.match_tracked_scope(ts, node))
    }

    /// The identifier is itself a function or called-function tracked scope.
    fn has_function_tracked_scope(&self, identifier: P<Node>) -> bool {
        self.current_scope().tracked_scopes.iter().any(|ts| {
            ts.node == identifier
                && matches!(ts.expect, TrackedExpect::Function | TrackedExpect::CalledFunction)
        })
    }

    /// The node falls under the tracked scope, by its expectation.
    pub(super) fn match_tracked_scope(&self, ts: TrackedScope, node: P<Node>) -> bool {
        match ts.expect {
            TrackedExpect::Function | TrackedExpect::CalledFunction => node == ts.node,
            TrackedExpect::Expression => self.matches_as_expression(ts, node),
        }
    }

    /// `match_tracked_scope` with the expectation forced to expression.
    pub(super) fn matches_as_expression(&self, ts: TrackedScope, node: P<Node>) -> bool {
        find_in_scope(node, self.current_scope().node, |n| n == ts.node).is_some()
    }

    /// `getSuspensionTaint`: the source position after which reads in an async
    /// tracked scope are no longer tracked.
    fn suspension_taint(&mut self, fn_node: P<Node>) -> Option<u32> {
        if !is_function_node(fn_node) || !self.async_tracked_scopes.contains(&fn_node) {
            return None;
        }
        if let Some(&cached) = self.suspension_cache.get(&fn_node) {
            return cached;
        }
        let body = fn_node.body()?;
        let suspension = find_suspension(body, body);
        let entry = suspension.map(|susp| {
            let mut taint = susp.end().expect_source("lint nodes are parsed source nodes");
            let mut ancestor = es_parent(susp);
            while let Some(anc) = ancestor {
                if anc == fn_node {
                    break;
                }
                match anc.kind() {
                    Kind::ForStatement | Kind::WhileStatement | Kind::DoStatement => {
                        taint = solid_shared::range(self.file, anc).pos;
                    }
                    Kind::ForOfStatement | Kind::ForInStatement => {
                        taint = solid_shared::range(self.file, anc.statement()).pos;
                    }
                    _ => {}
                }
                ancestor = es_parent(anc);
            }
            taint
        });
        self.suspension_cache.insert(fn_node, entry);
        entry
    }

    /// A function that is the child of a JSX element is the callback of `<For>`
    /// or `<Index>`, whose parameters are signals.
    fn on_jsx_function_child(&mut self, node: P<Node>, checker: &mut Checker) {
        if !is_function_node(node) {
            return;
        }
        let Some(container) = node.parent() else {
            return;
        };
        if container.kind() != Kind::JsxExpression {
            return;
        }
        let Some(element) = container.parent() else {
            return;
        };
        if element.kind() != Kind::JsxElement {
            return;
        }
        let opening = element.as_jsx_element().opening_element;
        let tag_name = opening.tag_name();
        if tag_name.kind() != Kind::Identifier {
            return;
        }
        let name = tag_name.text();
        let params = es_params(node);
        let current_scope = self.current_scope().node;
        if self.idx.match_import_one(tag_name, "For", name) {
            // In Solid 2.0 the parameters of <For> depend on `keyed`.
            let mut item_is_signal = false;
            let mut index_is_signal = true;
            if let Some(keyed) = keyed_attribute(opening)
                && let Some(init) = keyed.initializer()
                && init.kind() == Kind::JsxExpression
            {
                let value = unparen_opt(init.expression());
                if value.is_some_and(|v| v.kind() == Kind::FalseKeyword) {
                    item_is_signal = true;
                    index_is_signal = false;
                } else if value.is_none_or(|v| v.kind() != Kind::TrueKeyword) {
                    // A key function: both parameters are accessors.
                    item_is_signal = true;
                }
            }
            if item_is_signal
                && let Some(&Some(param0)) = params.first()
                && let Some(item) = self.idx.identifier_variable(checker, Some(param0))
            {
                self.push_signal(item, current_scope);
            }
            if index_is_signal
                && params.len() == 2
                && let Some(param1) = params[1]
                && let Some(index) = self.idx.identifier_variable(checker, Some(param1))
            {
                self.push_signal(index, current_scope);
            }
        } else if self.idx.match_import_one(tag_name, "Index", name)
            && let Some(&Some(param0)) = params.first()
            && let Some(item) = self.idx.identifier_variable(checker, Some(param0))
        {
            self.push_signal(item, current_scope);
        }
    }

    // ---- call results and reactive assignments ----------------------------

    /// Analyses a call whose result is not captured by a variable directly:
    /// the call of a primitive passed to a wrapper is analysed as if assigned
    /// where the wrapper's result is captured (#190).
    fn check_call_result_captured(&mut self, node: P<Node>, checker: &mut Checker) {
        let parent = ignore_transparent_wrappers(es_parent(node), true);
        let typ = es_type(parent);
        if matches!(typ, "AssignmentExpression" | "VariableDeclarator" | "ReturnStatement") {
            return;
        }
        if typ == "ArrowFunctionExpression"
            && parent.is_some_and(|p| unparen_opt(p.body()) == Some(node))
        {
            return;
        }
        if typ == "CallExpression"
            && let Some(mut outer) = parent
            && contains_argument(outer, node)
        {
            let mut outer_parent = ignore_transparent_wrappers(es_parent(outer), true);
            while es_type(outer_parent) == "CallExpression"
                && let Some(op) = outer_parent
                && contains_argument(op, outer)
            {
                outer = op;
                outer_parent = ignore_transparent_wrappers(es_parent(outer), true);
            }
            match es_type(outer_parent) {
                "VariableDeclarator" => {
                    if let Some(op) = outer_parent {
                        self.check_for_reactive_assignment(op.name(), node, checker);
                    }
                }
                "AssignmentExpression" => {
                    if let Some(op) = outer_parent {
                        let left = unparen(op.as_binary_expression().left);
                        if !matches!(
                            left.kind(),
                            Kind::PropertyAccessExpression | Kind::ElementAccessExpression
                        ) {
                            self.check_for_reactive_assignment(Some(left), node, checker);
                        }
                    }
                }
                _ => {}
            }
            return;
        }
        self.check_for_reactive_assignment(None, node, checker);
    }

    /// Marks the variables a primitive returns as reactive. `id` is the binding
    /// or assignment target, or `None`.
    fn check_for_reactive_assignment(
        &mut self,
        id: Option<P<Node>>,
        init: P<Node>,
        checker: &mut Checker,
    ) {
        let Some(init) = ignore_transparent_wrappers(Some(init), false) else {
            return;
        };
        if es_type(Some(init)) != "CallExpression" || callee_of(init).kind() != Kind::Identifier {
            return;
        }
        let callee = callee_of(init);
        let name = callee.text();
        let args = call_arguments(init);
        let id_or_init = id.unwrap_or(init);
        let current_scope = self.current_scope().node;

        if self.idx.match_import(
            callee,
            &["createSignal", "useTransition", "createOptimistic"],
            name,
        ) {
            if let Some(signal) = self.idx.nth_destructured_variable(checker, id, 0) {
                self.push_signal(signal, current_scope);
            } else {
                self.warn_should_destructure(id_or_init, "first");
            }
        } else if self.idx.match_import(callee, &["createMemo", "createSelector"], name) {
            if let Some(memo) = self.idx.returned_variable(checker, id) {
                self.push_signal(memo, current_scope);
            } else {
                self.warn_should_assign(id_or_init);
            }
        } else if self.idx.match_import(callee, &["createStore", "createOptimisticStore"], name) {
            if let Some(store) = self.idx.nth_destructured_variable(checker, id, 0) {
                self.push_props(store, current_scope);
            } else {
                self.warn_should_destructure(id_or_init, "first");
            }
        } else if self.idx.match_import(callee, &["mergeProps", "merge", "omit"], name) {
            if let Some(merged) = self.idx.returned_variable(checker, id) {
                self.push_props(merged, current_scope);
            } else {
                self.warn_should_assign(id_or_init);
            }
        } else if self.idx.match_import(callee, &["splitProps"], name) {
            // splitProps can return an unbounded array of props variables.
            if let Some(id_node) = id
                && id_node.kind() == Kind::ArrayBindingPattern
            {
                let mut vars = Vec::new();
                for i in 0..pattern_elements(id_node).len() {
                    if let Some(v) = self.idx.nth_destructured_variable(checker, Some(id_node), i) {
                        vars.push(v);
                    }
                }
                if vars.is_empty() {
                    self.warn_should_destructure(id_node, "");
                }
                for v in vars {
                    self.push_props(v, current_scope);
                }
            } else if let Some(vars) = self.idx.returned_variable(checker, id) {
                // Returned as an array: treat that as a props object.
                self.push_props(vars, current_scope);
            }
        } else if self.idx.match_import(callee, &["createResource"], name) {
            if let Some(resource_return) = self.idx.nth_destructured_variable(checker, id, 0) {
                self.push_props(resource_return, current_scope);
            }
        } else if self.idx.match_import(callee, &["createMutable", "createProjection"], name) {
            if let Some(mutable) = self.idx.returned_variable(checker, id) {
                self.push_props(mutable, current_scope);
            }
        } else if self.idx.match_import(callee, &["mapArray"], name) {
            if args.len() > 1 && is_function_node(args[1]) {
                let params = es_params(args[1]);
                if params.len() >= 2
                    && let Some(param1) = params[1]
                    && let Some(index_signal) = self.idx.identifier_variable(checker, Some(param1))
                {
                    self.push_signal(index_signal, current_scope);
                }
            }
        } else if self.idx.match_import(callee, &["indexArray"], name)
            && args.len() > 1
            && is_function_node(args[1])
            && let Some(&Some(param0)) = es_params(args[1]).first()
            && let Some(value_signal) = self.idx.identifier_variable(checker, Some(param0))
        {
            self.push_signal(value_signal, current_scope);
        }
    }
}

fn find_suspension(node: P<Node>, fn_body: P<Node>) -> Option<P<Node>> {
    if node != fn_body && is_function_node(node) {
        return None;
    }
    if matches!(node.kind(), Kind::AwaitExpression | Kind::YieldExpression) {
        return Some(node);
    }
    let mut found = None;
    node.for_each_child(&mut |child| {
        if found.is_none() {
            found = find_suspension(child, fn_body);
        }
        found.is_some()
    });
    found
}

/// The `keyed` attribute of an opening element, if any.
fn keyed_attribute(opening: P<Node>) -> Option<P<Node>> {
    jsx_attributes_of(opening)
        .iter()
        .copied()
        .find(|&attribute| jsx_attr_name(attribute) == Some("keyed"))
}
