//! Tracked-scope classification, stale-capture analysis, and `ESTree` helpers for
//! the `solid-reactivity` rule.
//!
//! Port of `J-Floor/tsgolint`'s `internal/rules/solid_reactivity/tracking.go`.

use rustc_hash::FxHashSet;
use tsrs_ast::{self as ast, Kind, Node, Symbol};
use tsrs_checker::Checker;
use tsrs_core::P;

use super::esview::{
    NameMatcher, argument_expression, es_params, es_parent, es_parent_of, es_type, find_parent,
    is_async_function, is_dom_element_name, is_function_node, is_function_node_opt,
    is_generator_function, is_program_or_function_node, is_props_by_name, unary_operator, unparen,
    unparen_opt,
};
use super::index::Reference;
use super::sync::{INITIAL_PREFIX_REGEX, ON_KEY_REGEX, USE_OR_CREATE_REGEX, statement_suffix};
use super::{ReactivityState, TrackedExpect, TrackedScope};
use crate::jos_rules::shared::solid_shared;

impl ReactivityState {
    /// Inspects one reference of a reactive variable: it must sit in a tracked
    /// scope, or else the reactivity is reported (declared here) or pushed to
    /// the enclosing function as a derived signal (declared above).
    pub(super) fn handle_tracked_scopes(
        &mut self,
        identifier: P<Node>,
        declaration_scope: P<Node>,
        checker: &mut Checker,
    ) {
        let current_scope_node = self.current_scope().node;
        for &ts in &self.current_scope().tracked_scopes {
            if self.match_tracked_scope(ts, identifier) {
                return;
            }
        }
        let mut matched_expression = false;
        for &ts in &self.current_scope().tracked_scopes {
            if self.matches_as_expression(ts, identifier) {
                matched_expression = true;
                break;
            }
        }

        if declaration_scope == current_scope_node {
            // Report the member expression for props and stores, the call for
            // signals, and the identifier otherwise.
            let mut parent_member = None;
            if let Some(p) = es_parent(identifier)
                && es_type(Some(p)) == "MemberExpression"
            {
                let mut cur = p;
                while let Some(next) = es_parent(cur) {
                    if es_type(Some(next)) != "MemberExpression" {
                        break;
                    }
                    cur = next;
                }
                parent_member = Some(cur);
            }
            let parent_call =
                es_parent(identifier).filter(|&p| es_type(Some(p)) == "CallExpression");
            let in_provider_value =
                find_parent(identifier, |n| self.provider_value_containers.contains(&n)).is_some();
            let node = parent_member.or(parent_call).unwrap_or(identifier);
            let name = parent_member
                .map_or_else(|| identifier.text(), |pm| solid_shared::text(self.file, pm));
            let id = if in_provider_value {
                "providerValue"
            } else if matched_expression {
                "expectedFunctionGotExpression"
            } else {
                "untrackedReactive"
            };
            self.report(node, id, &[("name", name)]);
            return;
        }

        // Declared above this function: the function becomes a derived signal.
        if self.stack.len() < 2 || !is_function_node(current_scope_node) {
            return;
        }
        self.check_stale_capture(identifier, checker);

        if is_directly_returned(current_scope_node) {
            // An accessor handed to the caller: the caller decides where it lands.
        } else if current_scope_node.kind() == Kind::FunctionDeclaration {
            let vars = self.idx.declared_variables(checker, current_scope_node);
            if let Some(&first) = vars.first() {
                self.push_unique_signal(first, declaration_scope);
            } else {
                self.push_unnamed_in_parent(current_scope_node);
            }
        } else if let Some(declarator) = es_parent(current_scope_node)
            && es_type(Some(declarator)) == "VariableDeclarator"
        {
            let vars = self.idx.declared_variables(checker, declarator);
            if let Some(&first) = vars.first() {
                self.push_unique_signal(first, declaration_scope);
            } else {
                self.push_unnamed_in_parent(current_scope_node);
            }
        } else if effective_property_parent(current_scope_node).0 == "Property" {
            // Unsafe to follow object properties: ignored, as upstream does.
        } else {
            self.push_unnamed_in_parent(current_scope_node);
        }
    }

    fn push_unnamed_in_parent(&mut self, node: P<Node>) {
        if let Some(parent) = self.parent_scope_mut()
            && !parent.unnamed.contains(&node)
        {
            parent.unnamed.push(node);
        }
    }

    /// Reports a signal called at setup whose value is captured in a variable
    /// that a returned function reads later.
    fn check_stale_capture(&mut self, identifier: P<Node>, checker: &mut Checker) -> bool {
        let Some(call) = es_parent(identifier) else {
            return false;
        };
        if es_type(Some(call)) != "CallExpression" || callee_of(call) != identifier {
            return false;
        }
        // Walk up through expressions to the declarator, never past a statement or a function.
        let mut child = call;
        while let Some(p) = es_parent(child) {
            if es_type(Some(p)) == "VariableDeclarator"
                || is_function_node(p)
                || statement_suffix(es_type(Some(p)))
            {
                break;
            }
            child = p;
        }
        let Some(declarator) = es_parent(child) else {
            return false;
        };
        if es_type(Some(declarator)) != "VariableDeclarator"
            || unparen_opt(declarator.initializer()) != Some(child)
        {
            return false;
        }
        let current_scope_node = self.current_scope().node;
        let mut found_captured: Option<&'static str> = None;
        'outer: for captured in self.idx.declared_variables(checker, declarator) {
            // The initial/default/static naming convention opts into a one-time snapshot.
            if INITIAL_PREFIX_REGEX.is_match(captured.name()) {
                continue;
            }
            for &ref_ in self.idx.refs_of(captured) {
                if self.is_captured_in_returned_function(
                    ref_.identifier,
                    current_scope_node,
                    checker,
                ) {
                    found_captured = Some(captured.name());
                    break 'outer;
                }
            }
        }
        if let Some(captured_name) = found_captured {
            self.report(
                call,
                "staleCapture",
                &[("name", identifier.text()), ("captured", captured_name)],
            );
            return true;
        }
        false
    }

    /// `node` sits in a nested function that escapes `boundary` through a
    /// return (directly, inside returned JSX or objects, or as a declared
    /// closure that is returned).
    fn is_captured_in_returned_function(
        &self,
        node: P<Node>,
        boundary: P<Node>,
        checker: &mut Checker,
    ) -> bool {
        let mut outermost: Option<P<Node>> = None;
        let mut cursor = Some(node);
        while let Some(cur) = cursor {
            if cur == boundary {
                break;
            }
            if is_function_node(cur) {
                outermost = Some(cur);
            }
            cursor = es_parent(cur);
        }
        if cursor.is_none() {
            return false;
        }
        let Some(outermost) = outermost else {
            return false;
        };
        let mut child = outermost;
        let mut parent = es_parent(child);
        while let Some(p) = parent {
            if child == boundary {
                break;
            }
            if es_type(Some(p)) == "ReturnStatement" {
                return true;
            }
            // A callback passed to a call runs during the computation, where the capture is fresh (#223).
            if matches!(es_type(Some(p)), "CallExpression" | "NewExpression") {
                return false;
            }
            if is_function_node(p) {
                if p == boundary
                    && es_type(Some(child)) == "BlockStatement"
                    && self.is_declared_closure_returned(outermost, boundary, checker)
                {
                    return true;
                }
                // Only an expression body is an implicit return (#250).
                return p == boundary
                    && es_type(Some(p)) == "ArrowFunctionExpression"
                    && unparen_opt(p.body()) == Some(child)
                    && es_type(Some(child)) != "BlockStatement";
            }
            child = p;
            parent = es_parent(child);
        }
        false
    }

    /// The function is declared as a variable or a function declaration, and
    /// one of the names is returned.
    fn is_declared_closure_returned(
        &self,
        closure: P<Node>,
        boundary: P<Node>,
        checker: &mut Checker,
    ) -> bool {
        let decl = if closure.kind() == Kind::FunctionDeclaration {
            Some(closure)
        } else if let Some(p) = es_parent(closure)
            && es_type(Some(p)) == "VariableDeclarator"
            && unparen_opt(p.initializer()) == Some(closure)
        {
            Some(p)
        } else {
            None
        };
        let Some(decl) = decl else {
            return false;
        };
        for sym in self.idx.declared_variables(checker, decl) {
            for &ref_ in self.idx.refs_of(sym) {
                if is_reference_returned(ref_.identifier, boundary) {
                    return true;
                }
            }
        }
        false
    }

    /// Records a node as a tracked scope of the current function. An async or
    /// generator function there is async-tracked (allowed to read until its
    /// first `await`) or reported.
    pub(super) fn push_tracked_scope(
        &mut self,
        node: Option<P<Node>>,
        expect: TrackedExpect,
        allow_async: bool,
    ) {
        let Some(node) = unparen_opt(node) else {
            return;
        };
        self.current_scope_mut().tracked_scopes.push(TrackedScope { node, expect });
        if expect != TrackedExpect::CalledFunction
            && is_function_node(node)
            && (is_async_function(node) || is_generator_function(node))
        {
            if allow_async {
                self.async_tracked_scopes.insert(node);
            } else if is_async_function(node) {
                self.report(node, "noAsyncTrackedScope", &[]);
            }
        }
    }

    /// Tracks every function, or signal-like identifier, inside an expression
    /// as a called function, without descending into them.
    fn permissively_track_node(&mut self, node: P<Node>, checker: &mut Checker) {
        let traced = self.trace(checker, node);
        let parent = es_parent(traced);
        if is_function_node(traced)
            || (es_type(Some(traced)) == "Identifier"
                && es_type(parent) != "MemberExpression"
                && !(es_type(parent) == "CallExpression"
                    && parent.is_some_and(|p| callee_of(p) == traced)))
            // A memo accessor, traced to the call that made it, is treated like a signal.
            || (es_type(Some(traced)) == "CallExpression"
                && callee_of(traced).kind() == Kind::Identifier
                && self.idx.match_import(
                    callee_of(traced),
                    &["createMemo", "createSelector", "children", "createProjection"],
                    callee_of(traced).text(),
                ))
        {
            self.push_tracked_scope(Some(node), TrackedExpect::CalledFunction, false);
            return;
        }
        node.for_each_child(&mut |child| {
            self.permissively_track_node(child, checker);
            false
        });
    }

    /// Marks the tracked scopes an expression opens: event handlers, `use:`
    /// directives, effect and memo callbacks, and so on.
    pub(super) fn check_for_tracked_scopes(
        &mut self,
        node: P<Node>,
        checker: &mut Checker,
        matches_custom: &NameMatcher,
    ) {
        match es_type(Some(node)) {
            "JSXExpressionContainer" => self.check_jsx_expression_container(node, checker),
            "JSXSpreadAttribute" => {
                // <div {...props.nestedProps} />: {...props} is already ignored.
                self.push_tracked_scope(node.expression(), TrackedExpect::Expression, false);
            }
            "NewExpression" => {
                let callee = callee_of(node);
                let args = call_arguments(node);
                if callee.kind() == Kind::Identifier
                    && let Some(&arg0) = args.first()
                    && matches!(
                        callee.text(),
                        "IntersectionObserver"
                            | "MutationObserver"
                            | "PerformanceObserver"
                            | "ReportingObserver"
                            | "ResizeObserver"
                    )
                {
                    // Observer callbacks may poll the current value.
                    self.push_tracked_scope(Some(arg0), TrackedExpect::CalledFunction, false);
                }
            }
            "CallExpression" => self.check_call_expression(node, checker, matches_custom),
            "VariableDeclarator" => self.check_declarator_tracked_scopes(node, checker),
            "AssignmentExpression" => {
                let binary = node.as_binary_expression();
                let left = unparen(binary.left);
                let right = unparen(binary.right());
                if matches!(
                    left.kind(),
                    Kind::PropertyAccessExpression | Kind::ElementAccessExpression
                ) && let Some(prop_id) = member_property_identifier(left)
                    && is_function_node(right)
                    && ON_KEY_REGEX.is_match(prop_id.text())
                {
                    // ref.oninput = () => {...}: a manually attached event handler.
                    self.push_tracked_scope(Some(right), TrackedExpect::CalledFunction, false);
                }
            }
            "TaggedTemplateExpression" => {
                let template = node.as_tagged_template_expression().template;
                if template.kind() != Kind::TemplateExpression {
                    return;
                }
                for &span in template.as_template_expression().template_spans.nodes() {
                    let expression = unparen(span.as_template_span().expression);
                    if !is_function_node(expression) {
                        continue;
                    }
                    // css`color: ${props => props.color}`: a called function.
                    self.push_tracked_scope(Some(expression), TrackedExpect::CalledFunction, false);
                    for param in es_params(expression) {
                        if let Some(param) = param
                            && is_props_by_name(param.text())
                            && let Some(variable) =
                                self.idx.identifier_variable(checker, Some(param))
                        {
                            let scope = self.current_scope().node;
                            self.push_props(variable, scope);
                        }
                    }
                }
            }
            _ => {}
        }
    }

    /// Classifies a JSX expression by the attribute or child it sits in.
    fn check_jsx_expression_container(&mut self, node: P<Node>, checker: &mut Checker) {
        let expression = unparen_opt(node.expression());
        let parent = es_parent(node);
        if es_type(parent) == "JSXAttribute"
            && let Some(attr) = parent
        {
            let opening = es_parent(attr);
            let plain_name = jsx_attr_name(attr);
            let attr_name_node = attr.as_jsx_attribute().name();
            if solid_shared::text(self.file, attr_name_node).starts_with("on")
                && es_type(opening) == "JSXOpeningElement"
                && let Some(opening) = opening
                && is_identifier_tag(opening)
                && is_dom_element_name(tag_text(opening))
            {
                // Event handlers are called functions: reactive reads inside are fine.
                self.push_tracked_scope(expression, TrackedExpect::CalledFunction, false);
                return;
            }
            if attr_name_node.kind() == Kind::JsxNamespacedName
                && jsx_namespace(attr) == "use"
                && is_function_node_opt(expression)
            {
                self.push_tracked_scope(expression, TrackedExpect::CalledFunction, false);
                return;
            }
            if plain_name == Some("value")
                && es_type(opening) == "JSXOpeningElement"
                && let Some(opening) = opening
                && self.is_provider_element_name(checker, opening.tag_name())
            {
                // Providers read `value` once, when created: record the container for the specific message.
                self.provider_value_containers.insert(node);
                return;
            }
            if let Some(name) = plain_name
                && name
                    .strip_prefix("static")
                    .is_some_and(|rest| rest.as_bytes().first().is_some_and(u8::is_ascii_uppercase))
                && es_type(opening) == "JSXOpeningElement"
                && let Some(opening) = opening
                && is_identifier_tag(opening)
                && !is_dom_element_name(tag_text(opening))
            {
                // A `static` prop on a component is deliberately not reactive.
                return;
            }
            if plain_name == Some("ref") && is_function_node_opt(expression) {
                // Callback refs run when the element is created: called functions.
                self.push_tracked_scope(expression, TrackedExpect::CalledFunction, false);
                return;
            }
        }
        if is_jsx_element_or_fragment(parent) && is_function_node_opt(expression) {
            self.push_tracked_scope(expression, TrackedExpect::Function, false);
            return;
        }
        self.push_tracked_scope(expression, TrackedExpect::Expression, false);
    }

    /// Classifies a call's arguments: callbacks of Solid primitives, callbacks
    /// of known DOM and timer APIs, and arguments of custom hooks.
    fn check_call_expression(
        &mut self,
        node: P<Node>,
        checker: &mut Checker,
        matches_custom: &NameMatcher,
    ) {
        let callee = callee_of(node);
        let args = call_arguments(node);
        match callee.kind() {
            Kind::Identifier => {
                let arg0 = args.first().copied();
                let arg1 = args.get(1).copied();
                let name = callee.text();
                if self.idx.match_import(
                    callee,
                    &[
                        "createMemo",
                        "children",
                        "createEffect",
                        "createRenderEffect",
                        "createDeferred",
                        "createComputed",
                        "createSelector",
                        "mapArray",
                        "indexArray",
                        "observable",
                        "createTrackedEffect",
                        "isPending",
                        "latest",
                        "resolve",
                        "deep",
                        "repeat",
                        "createErrorBoundary",
                        "createLoadingBoundary",
                        "createRevealOrder",
                        "dynamic",
                        "dynamicComponent",
                        "until",
                    ],
                    name,
                ) {
                    // createMemo, dynamic and friends may take an async function in Solid 2.0.
                    let allow_async = self.idx.match_import(
                        callee,
                        &["createMemo", "createDeferred", "dynamic", "dynamicComponent"],
                        name,
                    );
                    let is_boundary = self.idx.match_import(
                        callee,
                        &["createErrorBoundary", "createLoadingBoundary"],
                        name,
                    );
                    let is_effect = self.idx.match_import(callee, &["createEffect"], name);
                    self.push_tracked_scope(arg0, TrackedExpect::Function, allow_async);
                    if is_boundary && arg1.is_some() {
                        self.push_tracked_scope(arg1, TrackedExpect::CalledFunction, false);
                    }
                    if is_effect && is_function_node_opt(arg1) {
                        // createEffect(compute, effect): the second function runs untracked.
                        self.push_tracked_scope(arg1, TrackedExpect::CalledFunction, false);
                    }
                } else if self.idx.match_import(callee, &["untrack"], name) && arg0.is_some() {
                    self.push_tracked_scope(arg0, TrackedExpect::CalledFunction, false);
                } else if self.idx.match_import(callee, &["createResource"], name) {
                    let arg1_is_function =
                        arg1.is_some_and(|a| is_function_node(self.trace(checker, a)));
                    if arg1_is_function {
                        self.push_tracked_scope(arg0, TrackedExpect::Function, false);
                        self.push_tracked_scope(arg1, TrackedExpect::CalledFunction, false);
                    } else if arg0.is_some() {
                        self.push_tracked_scope(arg0, TrackedExpect::CalledFunction, false);
                    }
                } else if self.idx.match_import(callee, &["mergeProps", "merge"], name) {
                    for &a in node.arguments() {
                        if a.kind() == Kind::SpreadElement {
                            continue;
                        }
                        if is_function_node(self.trace(checker, unparen(a))) {
                            self.push_tracked_scope(Some(a), TrackedExpect::Function, false);
                        }
                    }
                } else if self.idx.match_import(
                    callee,
                    &[
                        "createSignal",
                        "createStore",
                        "createProjection",
                        "createOptimistic",
                        "createOptimisticStore",
                    ],
                    name,
                ) && is_function_node_opt(arg0)
                {
                    self.push_tracked_scope(arg0, TrackedExpect::Function, true);
                } else if self.idx.match_import(
                    callee,
                    &["onMount", "onCleanup", "onError", "onSettled", "onFlush", "action"],
                    name,
                ) || timer_name(name)
                {
                    self.push_tracked_scope(arg0, TrackedExpect::CalledFunction, false);
                } else if self.idx.match_import(callee, &["on"], name) {
                    if let Some(a0) = arg0 {
                        if a0.kind() == Kind::ArrayLiteralExpression {
                            for &element in a0.as_array_literal_expression().elements.nodes() {
                                if !matches!(
                                    element.kind(),
                                    Kind::OmittedExpression | Kind::SpreadElement
                                ) {
                                    self.push_tracked_scope(
                                        Some(element),
                                        TrackedExpect::Function,
                                        false,
                                    );
                                }
                            }
                        } else {
                            self.push_tracked_scope(Some(a0), TrackedExpect::Function, false);
                        }
                    }
                    if arg1.is_some() {
                        // Dependencies are known, so the function may be async.
                        self.push_tracked_scope(arg1, TrackedExpect::CalledFunction, false);
                    }
                } else if self.idx.match_import(callee, &["createStore"], name)
                    && let Some(a0) = arg0
                    && a0.kind() == Kind::ObjectLiteralExpression
                {
                    for &property in a0.as_object_literal_expression().properties.nodes() {
                        if property.kind() == Kind::GetAccessor && is_function_node(property) {
                            self.push_tracked_scope(Some(property), TrackedExpect::Function, false);
                        }
                    }
                } else if self.idx.match_import(callee, &["runWithOwner"], name) {
                    if arg1.is_some() && self.run_with_owner_is_tracked(checker, arg0) {
                        self.push_tracked_scope(arg1, TrackedExpect::Function, false);
                    }
                } else if USE_OR_CREATE_REGEX.is_match(name) || matches_custom.matches(name) {
                    // Custom hooks may or may not track their arguments: treat every argument as possibly tracked.
                    for &a in node.arguments() {
                        self.permissively_track_node(a, checker);
                    }
                } else if self.is_inside_tracked_scope_of_parent() {
                    // An unknown call inside a tracked scope: its function arguments run there or later.
                    for &a in node.arguments() {
                        if is_function_node(a) {
                            self.push_tracked_scope(Some(a), TrackedExpect::CalledFunction, false);
                        }
                    }
                }
            }
            Kind::PropertyAccessExpression | Kind::ElementAccessExpression => {
                let Some(property) = member_property_identifier(callee) else {
                    return;
                };
                let object = object_of(callee);
                let name = property.text();
                if name == "addEventListener" && args.len() >= 2 {
                    self.push_tracked_scope(Some(args[1]), TrackedExpect::CalledFunction, false);
                } else if object.kind() == Kind::Identifier
                    && matches!(object.text(), "window" | "globalThis" | "self")
                    && timer_name(name)
                {
                    if let Some(&arg0) = args.first() {
                        self.push_tracked_scope(Some(arg0), TrackedExpect::CalledFunction, false);
                    }
                } else if matches!(name, "then" | "catch" | "finally") {
                    // Promise callbacks run after the current tick: they may poll values.
                    for &a in node.arguments() {
                        if a.kind() != Kind::SpreadElement {
                            self.push_tracked_scope(Some(a), TrackedExpect::CalledFunction, false);
                        }
                    }
                } else if USE_OR_CREATE_REGEX.is_match(name) || matches_custom.matches(name) {
                    for &a in node.arguments() {
                        self.permissively_track_node(a, checker);
                    }
                }
            }
            _ => {}
        }
    }

    /// The current function is itself a tracked scope of its parent.
    fn is_inside_tracked_scope_of_parent(&self) -> bool {
        let Some(parent) = self.parent_scope() else {
            return false;
        };
        let current = self.current_scope().node;
        parent.tracked_scopes.iter().any(|ts| {
            matches!(ts.expect, TrackedExpect::Function | TrackedExpect::CalledFunction)
                && ts.node == current
        })
    }

    /// `runWithOwner(owner, fn)` is a tracked scope unless the owner comes from
    /// a `getOwner()` call outside a tracked scope.
    fn run_with_owner_is_tracked(&self, checker: &mut Checker, owner: Option<P<Node>>) -> bool {
        let Some(owner) = owner else {
            return true;
        };
        if owner.kind() != Kind::Identifier {
            return true;
        }
        let Some(sym) = self.idx.resolve(checker, owner) else {
            return true;
        };
        let Some(decl) = self.idx.variable_definition(sym) else {
            return true;
        };
        if es_type(Some(decl)) != "VariableDeclarator" {
            return true;
        }
        let Some(init) = unparen_opt(decl.initializer()) else {
            return true;
        };
        if es_type(Some(init)) != "CallExpression"
            || callee_of(init).kind() != Kind::Identifier
            || !self.idx.match_import(callee_of(init), &["getOwner"], callee_of(init).text())
        {
            return true;
        }
        let Some(owner_function) = find_parent(decl, is_program_or_function_node) else {
            return true;
        };
        let Some(scope_stack_index) =
            self.stack.iter().position(|item| item.node == owner_function)
        else {
            return true;
        };
        if scope_stack_index == 0 {
            return false;
        }
        self.stack[scope_stack_index - 1]
            .tracked_scopes
            .iter()
            .any(|ts| ts.expect == TrackedExpect::Function && ts.node == owner_function)
    }

    /// A `createReactive` / `createReaction` track function is a tracked scope
    /// at each call site, and its callback is a called function.
    fn check_declarator_tracked_scopes(&mut self, node: P<Node>, checker: &mut Checker) {
        let Some(init) = unparen_opt(node.initializer()) else {
            return;
        };
        if es_type(Some(init)) != "CallExpression" || callee_of(init).kind() != Kind::Identifier {
            return;
        }
        let callee = callee_of(init);
        if !self.idx.match_import(callee, &["createReactive", "createReaction"], callee.text()) {
            return;
        }
        if let Some(track) = self.idx.returned_variable(checker, node.name()) {
            let mut arg0s = Vec::new();
            for &ref_ in self.idx.refs_of(track) {
                if ref_.is_read_only()
                    && let Some(parent) = es_parent(ref_.identifier)
                    && es_type(Some(parent)) == "CallExpression"
                    && callee_of(parent) == ref_.identifier
                    && let Some(&first_arg) = call_arguments(parent).first()
                {
                    arg0s.push(first_arg);
                }
            }
            for arg0 in arg0s {
                self.push_tracked_scope(Some(arg0), TrackedExpect::Function, false);
            }
        }
        let args = call_arguments(init);
        if let Some(&arg0) = args.first()
            && is_function_node(arg0)
        {
            self.push_tracked_scope(Some(arg0), TrackedExpect::CalledFunction, false);
        }
    }

    /// A context provider element: `<X.Provider>`, `<XProvider>`, or a
    /// `createContext()` value.
    fn is_provider_element_name(&self, checker: &mut Checker, name: P<Node>) -> bool {
        match name.kind() {
            Kind::Identifier => {
                name.text().ends_with("Provider") || self.is_created_context(checker, name)
            }
            Kind::PropertyAccessExpression => name.name().is_some_and(|n| n.text() == "Provider"),
            _ => false,
        }
    }

    /// The name resolves to a `createContext()` call.
    fn is_created_context(&self, checker: &mut Checker, name: P<Node>) -> bool {
        let Some(sym) = self.idx.resolve(checker, name) else {
            return false;
        };
        let Some(def) = self.idx.variable_definition(sym) else {
            return false;
        };
        if def.kind() != Kind::VariableDeclaration {
            return false;
        }
        let Some(init) = unparen_opt(def.initializer()) else {
            return false;
        };
        es_type(Some(init)) == "CallExpression"
            && callee_of(init).kind() == Kind::Identifier
            && self.idx.match_import(callee_of(init), &["createContext"], callee_of(init).text())
    }

    /// Follows a variable to the node that defines it, as `trace()` in
    /// `eslint-plugin-solid`'s utils: a function, class, or import, or the
    /// initializer of a constant (or never-reassigned) variable.
    fn trace(&self, checker: &mut Checker, node: P<Node>) -> P<Node> {
        let mut seen = FxHashSet::default();
        self.trace_inner(checker, node, &mut seen)
    }

    fn trace_inner(
        &self,
        checker: &mut Checker,
        node: P<Node>,
        seen: &mut FxHashSet<P<Symbol>>,
    ) -> P<Node> {
        if node.kind() != Kind::Identifier {
            return node;
        }
        let Some(sym) = self.idx.resolve(checker, node) else {
            return node;
        };
        if !seen.insert(sym) {
            return node;
        }
        let Some(def) = self.idx.variable_definition(sym) else {
            return node;
        };
        match def.kind() {
            Kind::FunctionDeclaration
            | Kind::FunctionExpression
            | Kind::ClassDeclaration
            | Kind::ClassExpression
            | Kind::ImportSpecifier
            | Kind::ImportClause
            | Kind::NamespaceImport => def,
            Kind::VariableDeclaration => {
                let read_only = self.idx.refs_of(sym).iter().copied().all(Reference::is_read_only);
                if (ast::is_var_const(def) || read_only)
                    && def.name().is_some_and(|n| n.kind() == Kind::Identifier)
                    && let Some(init) = def.initializer()
                {
                    return self.trace_inner(checker, unparen(init), seen);
                }
                node
            }
            _ => node,
        }
    }
}

/// The function is the argument of a `return`, or the body of an arrow.
fn is_directly_returned(fn_node: P<Node>) -> bool {
    let Some(parent) = es_parent(fn_node) else {
        return false;
    };
    let typ = es_type(Some(parent));
    if typ == "ReturnStatement" {
        return true;
    }
    typ == "ArrowFunctionExpression" && unparen_opt(parent.body()) == Some(fn_node)
}

/// The parent of a function, looking through the conditional and logical
/// wrappers that only decide whether the function is used (#235). Functions in
/// a conditional's test are called, so they are not looked through.
fn effective_property_parent(fn_node: P<Node>) -> (&'static str, Option<P<Node>>) {
    let mut child = fn_node;
    let (mut typ, mut parent) = es_parent_of(fn_node);
    while let Some(p) = parent {
        if (typ == "ConditionalExpression"
            && child != unparen(p.as_conditional_expression().condition))
            || (typ == "LogicalExpression" && child == unparen(p.as_binary_expression().right()))
        {
            child = p;
            (typ, parent) = es_parent_of(p);
        } else {
            return (typ, Some(p));
        }
    }
    (typ, None)
}

/// A `return` statement is above `node`, before any call or function.
fn is_reference_returned(node: P<Node>, boundary: P<Node>) -> bool {
    let mut cursor = es_parent(node);
    while let Some(cur) = cursor {
        if cur == boundary {
            break;
        }
        if es_type(Some(cur)) == "ReturnStatement" {
            return true;
        }
        if matches!(es_type(Some(cur)), "CallExpression" | "NewExpression") || is_function_node(cur)
        {
            return false;
        }
        cursor = es_parent(cur);
    }
    false
}

/// A timer global, which calls its callback later.
fn timer_name(name: &str) -> bool {
    matches!(
        name,
        "setInterval"
            | "setTimeout"
            | "setImmediate"
            | "requestAnimationFrame"
            | "requestIdleCallback"
    )
}

// ---- helpers over the ESTree view ------------------------------------------

/// The callee of a call or `new` expression, without parentheses.
pub(super) fn callee_of(node: P<Node>) -> P<Node> {
    unparen(node.expression().expect("call or new expression has callee"))
}

/// The arguments of a call, without parentheses.
pub(super) fn call_arguments(node: P<Node>) -> Vec<P<Node>> {
    node.arguments().iter().map(|&a| unparen(a)).collect()
}

/// Whether `node` is one of the call's arguments.
pub(super) fn contains_argument(call: P<Node>, node: P<Node>) -> bool {
    call.arguments().iter().any(|&a| unparen(a) == node)
}

/// The property of a member access when it is an identifier, as `ESTree`'s
/// `property.type === "Identifier"` sees it. A computed access `a[b]` has the
/// expression `b` as its property.
pub(super) fn member_property_identifier(member: P<Node>) -> Option<P<Node>> {
    let property = if member.kind() == Kind::PropertyAccessExpression {
        member.name()
    } else {
        unparen_opt(argument_expression(member))
    }?;
    if property.kind() == Kind::Identifier { Some(property) } else { None }
}

/// An element access, which `ESTree` marks computed.
pub(super) fn is_computed_member(member: P<Node>) -> bool {
    member.kind() == Kind::ElementAccessExpression
}

/// The identifier name of a member access, when it has one.
pub(super) fn member_name(member: P<Node>) -> Option<&'static str> {
    member_property_identifier(member).map(|p| p.text())
}

/// The name of a non-computed member access's property.
pub(super) fn property_name(member: P<Node>) -> &'static str {
    member_name(member).unwrap_or("")
}

/// The object of a member access, without parentheses.
pub(super) fn object_of(member: P<Node>) -> P<Node> {
    unparen(member.expression().expect("member access has object expression"))
}

/// A non-computed member access whose object is an expression.
pub(super) fn is_plain_property_access(node: P<Node>) -> bool {
    node.kind() == Kind::PropertyAccessExpression
}

/// The binary operators on which an uncalled signal makes no sense.
pub(super) fn arithmetic_or_comparison(binary: P<Node>) -> bool {
    matches!(
        binary.as_binary_expression().operator_token.kind(),
        Kind::LessThanToken
            | Kind::LessThanEqualsToken
            | Kind::GreaterThanToken
            | Kind::GreaterThanEqualsToken
            | Kind::LessThanLessThanToken
            | Kind::GreaterThanGreaterThanToken
            | Kind::GreaterThanGreaterThanGreaterThanToken
            | Kind::PlusToken
            | Kind::MinusToken
            | Kind::AsteriskToken
            | Kind::SlashToken
            | Kind::PercentToken
            | Kind::AsteriskAsteriskToken
            | Kind::BarToken
            | Kind::CaretToken
            | Kind::AmpersandToken
            | Kind::InKeyword
    )
}

/// A unary `-`, `+`, or `~`.
pub(super) fn sign_operator(unary: P<Node>) -> bool {
    matches!(unary_operator(unary), Kind::MinusToken | Kind::PlusToken | Kind::TildeToken)
}

/// The `ESTree` `JSXElement` or `JSXFragment`.
pub(super) fn is_jsx_element_or_fragment(node: Option<P<Node>>) -> bool {
    matches!(es_type(node), "JSXElement" | "JSXFragment")
}

/// The attributes of an opening element.
pub(super) fn jsx_attributes_of(opening: P<Node>) -> &'static [P<Node>] {
    opening.attributes().map_or(&[], |attrs| attrs.properties())
}

/// The name of a JSX attribute when it is a plain identifier.
pub(super) fn jsx_attr_name(attr: P<Node>) -> Option<&'static str> {
    let name = attr.name()?;
    if name.kind() == Kind::Identifier { Some(name.text()) } else { None }
}

/// The namespace of a namespaced JSX attribute name, or `""`.
pub(super) fn jsx_namespace(attr: P<Node>) -> &'static str {
    let Some(name) = attr.name() else {
        return "";
    };
    if name.kind() != Kind::JsxNamespacedName {
        return "";
    }
    name.as_jsx_namespaced_name().namespace.text()
}

/// The opening element's tag is a plain identifier (`ESTree` `JSXIdentifier`).
pub(super) fn is_identifier_tag(opening: P<Node>) -> bool {
    opening.tag_name().kind() == Kind::Identifier
}

/// The source text of an opening element's tag name.
pub(super) fn tag_text(opening: P<Node>) -> &'static str {
    opening.tag_name().text()
}

/// The attribute belongs to a DOM element (a lowercase tag).
pub(super) fn is_dom_attribute(attr: P<Node>) -> bool {
    let opening = es_parent(attr);
    es_type(opening) == "JSXOpeningElement"
        && opening.is_some_and(|o| is_identifier_tag(o) && is_dom_element_name(tag_text(o)))
}
