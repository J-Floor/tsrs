//! Port of `J-Floor/tsgolint`'s `internal/rules/must_use_result/must_use_result.go`.
//!
//! Reports a `Result`, or a `Promise`, array, or tuple of `Result`s, that the code drops: a
//! statement, a `void`, a return whose caller discards it, a `.then` callback that ignores it, or a
//! `Promise` resolver that hands it on to nobody. The `consumers` option names the functions that
//! really read a `Result`; a call counts only when the checker resolves it to the declaration in
//! the named file.

use rustc_hash::{FxHashMap, FxHashSet};
use tsrs_ast::{self as ast, Kind, Node, NodeFlags, Symbol};
use tsrs_checker::{Checker, ContextFlags, SignatureKind, Type, TypeFlags};
use tsrs_core::P;
use tsrs_core::json::Value;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};
use crate::utils::union_type_parts;

const MESSAGE_TEXT: &str = "This Result is dropped. Return it, unwrap() it at the handler edge, or check isErr() / match(). Never _unsafeUnwrap.";

/// The methods that make a type a Result.
const RESULT_METHODS: &[&str] = &["mapErr", "map", "andThen", "orElse", "match", "unwrapOr"];

/// Handled methods end a Result's chain: calling one of them handles the Result.
const HANDLED_METHODS: &[&str] = &["match", "unwrapOr", "_unsafeUnwrap", "_unsafeUnwrapErr"];

struct ConsumerFile {
    file: String,
    names: Vec<String>,
}

pub struct MustUseResult {
    consumers: Vec<ConsumerFile>,
    resolver_file: String,
    references: FxHashMap<P<Symbol>, Vec<P<Node>>>,
    /// Declarations whose references are currently being followed, so cycles terminate.
    in_progress: FxHashSet<P<Node>>,
}

impl MustUseResult {
    pub fn new(options: &Value) -> Result<Self, String> {
        let mut consumers = vec![ConsumerFile {
            file: "packages/result/index.ts".into(),
            names: vec!["ignore".into()],
        }];
        let mut resolver_file = String::new();

        let object = match options {
            Value::Null => None,
            Value::Object(object) => Some(object),
            _ => return Err("must-use-result: options must be an object".into()),
        };

        if let Some(object) = object {
            if let Some(raw_consumers) = object.get("consumers") {
                match raw_consumers {
                    Value::Null => {}
                    Value::Object(map) => {
                        for (file, raw_names) in map {
                            let Value::Array(items) = raw_names else {
                                return Err(format!(
                                    "must-use-result: consumers[{file:?}] must be an array of strings"
                                ));
                            };
                            let mut names = Vec::with_capacity(items.len());
                            for item in items {
                                let Value::String(name) = item else {
                                    return Err(format!(
                                        "must-use-result: consumers[{file:?}] entries must be strings"
                                    ));
                                };
                                names.push(name.clone());
                            }
                            consumers.push(ConsumerFile { file: file.to_owned(), names });
                        }
                    }
                    _ => return Err("must-use-result: consumers must be an object".into()),
                }
            }

            if let Some(raw_resolver) = object.get("resolverFile") {
                match raw_resolver {
                    Value::Null => {}
                    Value::String(path) => resolver_file.clone_from(path),
                    _ => return Err("must-use-result: resolverFile must be a string".into()),
                }
            }
        }

        Ok(Self {
            consumers,
            resolver_file,
            references: FxHashMap::default(),
            in_progress: FxHashSet::default(),
        })
    }

    // --- types --------------------------------------------------------------

    fn type_of(checker: &mut Checker, node: P<Node>) -> P<Type> {
        checker.get_type_at_location(unparen(node))
    }

    fn is_result_type(checker: &mut Checker, t: P<Type>) -> bool {
        let apparent = checker.get_apparent_type(t);
        for &member in union_type_parts(&apparent) {
            if RESULT_METHODS
                .iter()
                .all(|method| checker.get_property_of_type(member, method).is_some())
            {
                return true;
            }
        }
        false
    }

    fn is_result_like(checker: &mut Checker, node: P<Node>) -> bool {
        let t = Self::type_of(checker, node);
        Self::is_result_type(checker, t)
    }

    fn is_list_type(checker: &Checker, t: P<Type>) -> bool {
        checker.is_array_type(t) || tsrs_checker::is_tuple_type_exported(t)
    }

    /// The awaited type is a Result, or an array or tuple of them.
    fn carries_result(checker: &mut Checker, t: P<Type>) -> bool {
        let awaited = checker.get_awaited_type(t).unwrap_or(t);
        let mut candidates = vec![awaited];
        for &member in union_type_parts(&awaited) {
            if Self::is_list_type(checker, member) {
                candidates.extend_from_slice(checker.get_type_arguments(member));
            }
        }
        candidates.into_iter().any(|candidate| Self::is_result_type(checker, candidate))
    }

    /// `void`, `Promise<void>`, or a union of them.
    fn returns_nothing(checker: &mut Checker, t: P<Type>) -> bool {
        for &member in union_type_parts(&t) {
            if is_void_type(member) {
                continue;
            }
            let awaited = checker.get_awaited_type(member).unwrap_or(member);
            if !is_void_type(awaited) {
                return false;
            }
        }
        true
    }

    /// Every contextual signature of the function returns nothing.
    fn return_is_discarded(checker: &mut Checker, fn_node: P<Node>) -> bool {
        let Some(contextual) = checker.get_contextual_type(fn_node, ContextFlags::None) else {
            return false;
        };
        let mut signatures = Vec::new();
        for &member in union_type_parts(&contextual) {
            signatures.extend_from_slice(checker.get_signatures_of_type(member, SignatureKind::Call));
        }
        if signatures.is_empty() {
            return false;
        }
        for signature in signatures {
            let return_type = checker.get_return_type_of_signature(signature);
            if !Self::returns_nothing(checker, return_type) {
                return false;
            }
        }
        true
    }

    // --- symbols and references ---------------------------------------------

    /// Variable an identifier refers to. A shorthand property `{ result }` refers to the variable,
    /// not the property.
    fn symbol_of(checker: &mut Checker, identifier: P<Node>) -> Option<P<Symbol>> {
        if let Some(parent) = identifier.parent()
            && ast::is_shorthand_property_assignment(parent)
        {
            return checker.get_shorthand_assignment_value_symbol(Some(parent));
        }
        checker.get_symbol_at_location_exported(identifier)
    }

    /// Identifiers that refer to the variable declared by `declaration`, within the scope that
    /// holds it. The declaring name is left out.
    fn references_of(&mut self, checker: &mut Checker, declaration: P<Node>) -> Vec<P<Node>> {
        let name = declaration.as_variable_declaration().name();
        let Some(symbol) = checker.get_symbol_at_location_exported(name) else {
            return Vec::new();
        };
        if let Some(cached) = self.references.get(&symbol) {
            return cached.clone();
        }
        let mut refs = Vec::new();
        if let Some(owner) = scope_owner(declaration, is_var_hoisted(declaration)) {
            collect_symbol_refs(checker, owner, name, symbol, &mut refs);
        }
        self.references.insert(symbol, refs.clone());
        refs
    }

    // --- which calls consume a Result ---------------------------------------

    fn is_resolver(&self, checker: &mut Checker, callee: P<Node>) -> bool {
        if self.resolver_file.is_empty() || callee.kind() != Kind::Identifier {
            return false;
        }
        let Some(symbol) = checker.get_symbol_at_location_exported(callee) else {
            return false;
        };
        let Some(declaration) = symbol.value_declaration() else {
            return false;
        };
        if declaration.kind() != Kind::Parameter {
            return false;
        }
        let Some(file) = ast::get_source_file_of_node(declaration) else {
            return false;
        };
        ends_with_path_suffix(file.file_name(), &self.resolver_file)
    }

    fn is_consumer(&self, checker: &mut Checker, call: P<Node>) -> bool {
        if self.is_resolver(checker, unparen(call.as_call_expression().expression)) {
            return true;
        }
        let signature = checker.get_resolved_signature_exported(call);
        let Some(declaration) = signature.declaration() else {
            return false;
        };
        let Some(name) = declaration.name().and_then(identifier_text) else {
            return false;
        };
        let Some(file) = ast::get_source_file_of_node(declaration) else {
            return false;
        };
        let file_name = file.file_name();
        for consumer in &self.consumers {
            if !ends_with_path_suffix(file_name, &consumer.file) {
                continue;
            }
            if consumer.names.iter().any(|candidate| candidate == name) {
                return true;
            }
        }
        false
    }

    /// The node is a consumer call, or an await of one.
    fn is_consumer_call(&self, checker: &mut Checker, node: P<Node>) -> bool {
        let call = if node.kind() == Kind::AwaitExpression {
            unparen(node.as_await_expression().expression)
        } else {
            node
        };
        call.kind() == Kind::CallExpression && self.is_consumer(checker, call)
    }

    /// The node is an argument of a consumer call, possibly through a conditional's branches.
    fn is_handed_on(&self, checker: &mut Checker, node: P<Node>) -> bool {
        let Some(parent) = es_parent(node) else {
            return false;
        };
        if parent.kind() == Kind::ConditionalExpression
            && unparen(parent.as_conditional_expression().condition) != node
        {
            return self.is_handed_on(checker, parent);
        }
        parent.kind() == Kind::CallExpression
            && contains_node(parent.as_call_expression().arguments(), node)
            && self.is_consumer(checker, parent)
    }

    // --- .then --------------------------------------------------------------

    /// The node is the receiver of `.then(callback)` and the callback takes the Result.
    fn is_thenned(checker: &mut Checker, node: P<Node>) -> bool {
        let Some(member) = es_parent(node) else {
            return false;
        };
        if member.kind() != Kind::PropertyAccessExpression
            || unparen(member.as_property_access_expression().expression) != node
        {
            return false;
        }
        if property_name(member) != Some("then") {
            return false;
        }
        let Some(call) = es_parent(member) else {
            return false;
        };
        if call.kind() != Kind::CallExpression {
            return false;
        }
        let arguments = call.as_call_expression().arguments();
        let Some(&first) = arguments.nodes().first() else {
            return false;
        };
        Self::callback_takes_result(checker, unparen(first))
    }

    /// A named handler takes a parameter; an inline one uses its first parameter. A pattern,
    /// default, or rest parameter counts as taking it.
    fn callback_takes_result(checker: &mut Checker, callback: P<Node>) -> bool {
        let parameters = match callback.kind() {
            Kind::ArrowFunction => callback.as_arrow_function().parameters(),
            Kind::FunctionExpression => callback.as_function_expression().parameters(),
            _ => {
                let ty = Self::type_of(checker, callback);
                for &signature in checker.get_signatures_of_type(ty, SignatureKind::Call) {
                    if !signature.parameters().is_empty() {
                        return true;
                    }
                }
                return false;
            }
        };
        let Some(parameters) = parameters else {
            return false;
        };
        let Some(&first) = parameters.nodes().first() else {
            return false;
        };
        let parameter = first.as_parameter_declaration();
        let name = parameter.name();
        if !ast::is_identifier(name)
            || parameter.initializer().is_some()
            || parameter.dot_dot_dot_token().is_some()
        {
            return true;
        }
        let Some(symbol) = checker.get_symbol_at_location_exported(name) else {
            return false;
        };
        has_symbol_ref(checker, callback, name, symbol)
    }

    // --- the base plugin ----------------------------------------------------

    fn report(&self, node: P<Node>, context: &mut RuleContext<'_>) {
        if self.is_handed_on(context.checker, node)
            || self.is_consumer_call(context.checker, node)
            || Self::is_thenned(context.checker, node)
        {
            return;
        }
        context.report_node(node, rule_message());
    }

    /// Returns `true` when the Result at `node` is dropped. A reference (`is_ref`) is only asked,
    /// never reported.
    fn process_selector(&mut self, node: P<Node>, is_ref: bool, context: &mut RuleContext<'_>) -> bool {
        let parent = es_parent(node);
        if parent.is_some_and(is_type_wrapper) {
            return false;
        }
        if parent.is_some_and(is_ignored_parent) {
            return false;
        }
        if !Self::is_result_like(context.checker, node) {
            return false;
        }
        if node.kind() == Kind::CallExpression
            && parent.is_some_and(|p| p.kind() == Kind::AwaitExpression)
        {
            return false;
        }
        if is_handled_result(node) {
            return false;
        }
        if self.is_inside_safe_try_yield(context.checker, node) {
            return false;
        }
        if is_checked_result(node) {
            return false;
        }
        if is_returned(node) {
            return false;
        }
        if Self::enclosing_result_call(context.checker, node).is_some() {
            return false;
        }
        if self.handle_assignation(node, context) {
            return false;
        }
        if !is_ref {
            self.report(node, context);
        }
        true
    }

    fn is_inside_safe_try_yield(&mut self, checker: &mut Checker, node: P<Node>) -> bool {
        let mut current = node;
        let mut found_delegate = false;
        while let Some(parent) = es_parent(current) {
            if parent.kind() == Kind::YieldExpression
                && parent.as_yield_expression().expression().is_some_and(|e| unparen(e) == current)
            {
                if parent.as_yield_expression().asterisk_token.is_none() {
                    return false;
                }
                found_delegate = true;
            }
            if is_function_boundary(parent) {
                return found_delegate
                    && parent.kind() == Kind::FunctionExpression
                    && parent.as_function_expression().asterisk_token().is_some()
                    && self.is_passed_to_safe_try(checker, parent);
            }
            current = parent;
        }
        false
    }

    fn is_passed_to_safe_try(&mut self, checker: &mut Checker, fn_node: P<Node>) -> bool {
        let passed = unwrap_bind_chain(fn_node);
        if is_safe_try_argument(passed) {
            return true;
        }
        let Some(declaration) = es_parent(passed) else {
            return false;
        };
        if declaration.kind() != Kind::VariableDeclaration {
            return false;
        }
        let decl = declaration.as_variable_declaration();
        if decl.initializer().is_none_or(|init| unparen(init) != passed)
            || !ast::is_identifier(decl.name())
        {
            return false;
        }
        // `await using` carries the Const bit too, so Using must be excluded explicitly.
        let Some(list) = declaration.parent() else {
            return false;
        };
        if !list.flags().intersects(NodeFlags::Const) || list.flags().intersects(NodeFlags::Using) {
            return false;
        }
        for reference in self.references_of(checker, declaration) {
            if is_safe_try_argument(unwrap_bind_chain(reference)) {
                return true;
            }
        }
        false
    }

    fn enclosing_result_call(checker: &mut Checker, node: P<Node>) -> Option<P<Node>> {
        let array = es_parent(node)?;
        if array.kind() != Kind::ArrayLiteralExpression
            || !contains_node(array.as_array_literal_expression().elements, node)
        {
            return None;
        }
        let call = es_parent(array)?;
        if call.kind() != Kind::CallExpression
            || !contains_node(call.as_call_expression().arguments(), array)
        {
            return None;
        }
        Self::is_result_like(checker, call).then_some(call)
    }

    fn assigned_declaration(checker: &mut Checker, node: P<Node>) -> Option<P<Node>> {
        let mut current = Some(node);
        while let Some(cur) = current {
            if cur.kind() == Kind::VariableDeclaration {
                let decl = cur.as_variable_declaration();
                if let Some(initializer) = decl.initializer()
                    && Self::is_result_like(checker, initializer)
                    && ast::is_identifier(decl.name())
                {
                    return Some(cur);
                }
            }
            if matches!(cur.kind(), Kind::Block | Kind::SourceFile) {
                return None;
            }
            current = es_parent(cur);
        }
        None
    }

    fn handle_assignation(&mut self, node: P<Node>, context: &mut RuleContext<'_>) -> bool {
        let Some(declaration) = Self::assigned_declaration(context.checker, node) else {
            return false;
        };
        // ESLint looks the variable up in the node's own scope only.
        if scope_owner(node, false) != scope_owner(declaration, is_var_hoisted(declaration)) {
            return false;
        }
        if !self.in_progress.insert(declaration) {
            return false;
        }
        let refs = self.references_of(context.checker, declaration);
        let mut handled = false;
        for reference in refs {
            if !self.process_selector(reference, true, context) {
                handled = true;
                break;
            }
        }
        self.in_progress.remove(&declaration);
        handled
    }

    // --- the discarded-result checks ----------------------------------------

    fn report_discard(&self, node: P<Node>, context: &mut RuleContext<'_>) {
        if !self.is_consumer_call(context.checker, node) {
            context.report_node(node, rule_message());
        }
    }

    fn check_returned(
        &self,
        expression: P<Node>,
        enclosing: Option<P<Node>>,
        context: &mut RuleContext<'_>,
    ) {
        let Some(enclosing) = enclosing else {
            return;
        };
        if is_function_node(enclosing) && !self.is_handed_on(context.checker, expression) {
            let ty = Self::type_of(context.checker, expression);
            if Self::carries_result(context.checker, ty)
                && Self::return_is_discarded(context.checker, enclosing)
            {
                self.report_discard(expression, context);
            }
        }
    }

    fn check_expression_statement(&self, node: P<Node>, context: &mut RuleContext<'_>) {
        let expression = unparen(node.as_expression_statement().expression);
        if expression.kind() == Kind::BinaryExpression
            && ast::is_assignment_operator(expression.as_binary_expression().operator_token.kind())
        {
            return;
        }
        let dropped = if expression.kind() == Kind::VoidExpression {
            unparen(expression.as_void_expression().expression())
        } else {
            expression
        };
        let ty = Self::type_of(context.checker, dropped);
        if !Self::is_result_type(context.checker, ty) && Self::carries_result(context.checker, ty) {
            self.report_discard(dropped, context);
        }
    }

    fn check_arrow_function(&self, node: P<Node>, context: &mut RuleContext<'_>) {
        let Some(body) = node.as_arrow_function().body() else {
            return;
        };
        if body.kind() == Kind::Block {
            return;
        }
        let body = unparen(body);
        if body.kind() != Kind::VoidExpression {
            self.check_returned(body, Some(node), context);
            return;
        }
        let argument = unparen(body.as_void_expression().expression());
        let ty = Self::type_of(context.checker, argument);
        if Self::carries_result(context.checker, ty) {
            self.report_discard(argument, context);
        }
    }

    fn check_return_statement(&self, node: P<Node>, context: &mut RuleContext<'_>) {
        let Some(expression) = node.as_return_statement().expression() else {
            return;
        };
        self.check_returned(unparen(expression), enclosing_function(node), context);
    }
}

impl Rule for MustUseResult {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(
            listener,
            Listener::Enter(
                Kind::CallExpression
                    | Kind::NewExpression
                    | Kind::AwaitExpression
                    | Kind::ExpressionStatement
                    | Kind::ArrowFunction
                    | Kind::ReturnStatement
            )
        )
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, context: &mut RuleContext<'_>) {
        match listener {
            Listener::Enter(Kind::CallExpression | Kind::NewExpression | Kind::AwaitExpression) => {
                self.process_selector(node, false, context);
            }
            Listener::Enter(Kind::ExpressionStatement) => {
                self.check_expression_statement(node, context);
            }
            Listener::Enter(Kind::ArrowFunction) => {
                self.check_arrow_function(node, context);
            }
            Listener::Enter(Kind::ReturnStatement) => {
                self.check_return_statement(node, context);
            }
            _ => {}
        }
    }
}

// --- tree helpers -----------------------------------------------------------

fn rule_message() -> RuleMessage {
    RuleMessage {
        id: "mustUseResult".into(),
        description: MESSAGE_TEXT.into(),
        help: String::new(),
    }
}

fn ends_with_path_suffix(file_name: &str, suffix: &str) -> bool {
    file_name
        .strip_suffix(suffix)
        .is_some_and(|prefix| prefix.ends_with('/'))
}

fn unparen(node: P<Node>) -> P<Node> {
    ast::skip_parentheses(node)
}

fn es_parent(node: P<Node>) -> Option<P<Node>> {
    let mut parent = node.parent();
    while let Some(cur) = parent {
        if cur.kind() != Kind::ParenthesizedExpression {
            return Some(cur);
        }
        parent = cur.parent();
    }
    None
}

fn contains_node(list: P<ast::NodeList>, node: P<Node>) -> bool {
    list.nodes().iter().any(|&element| unparen(element) == node)
}

fn identifier_text(node: P<Node>) -> Option<&'static str> {
    (node.kind() == Kind::Identifier).then(|| node.text())
}

fn property_name(member: P<Node>) -> Option<&'static str> {
    if member.kind() != Kind::PropertyAccessExpression {
        return None;
    }
    identifier_text(member.as_property_access_expression().name())
}

fn is_function_node(node: P<Node>) -> bool {
    matches!(
        node.kind(),
        Kind::ArrowFunction
            | Kind::FunctionExpression
            | Kind::MethodDeclaration
            | Kind::Constructor
            | Kind::GetAccessor
            | Kind::SetAccessor
    )
}

fn is_function_boundary(node: P<Node>) -> bool {
    is_function_node(node) || node.kind() == Kind::FunctionDeclaration
}

fn scope_owner(node: P<Node>, hoist_var: bool) -> Option<P<Node>> {
    let mut cur = Some(node);
    while let Some(current) = cur {
        match current.kind() {
            Kind::SourceFile | Kind::ClassStaticBlockDeclaration => return Some(current),
            Kind::Block => {
                if !hoist_var
                    && !current.parent().is_some_and(is_function_boundary)
                    && current
                        .parent()
                        .is_none_or(|p| p.kind() != Kind::ClassStaticBlockDeclaration)
                {
                    return Some(current);
                }
            }
            Kind::ForStatement
            | Kind::ForInStatement
            | Kind::ForOfStatement
            | Kind::CaseBlock
            | Kind::CatchClause
                if !hoist_var =>
            {
                return Some(current);
            }
            _ => {}
        }
        if is_function_boundary(current) {
            return Some(current);
        }
        cur = es_parent(current);
    }
    None
}

fn is_var_hoisted(declaration: P<Node>) -> bool {
    declaration
        .parent()
        .is_none_or(|list| !list.flags().intersects(NodeFlags::BlockScoped))
}

fn is_void_type(t: P<Type>) -> bool {
    t.flags().intersects(TypeFlags::Void)
}

fn collect_symbol_refs(
    checker: &mut Checker,
    node: P<Node>,
    decl_name: P<Node>,
    symbol: P<Symbol>,
    refs: &mut Vec<P<Node>>,
) {
    node.for_each_child(&mut |child| {
        if child.kind() == Kind::Identifier
            && child != decl_name
            && MustUseResult::symbol_of(checker, child) == Some(symbol)
        {
            refs.push(child);
        }
        collect_symbol_refs(checker, child, decl_name, symbol, refs);
        false
    });
}

fn has_symbol_ref(
    checker: &mut Checker,
    node: P<Node>,
    decl_name: P<Node>,
    symbol: P<Symbol>,
) -> bool {
    node.for_each_child(&mut |child| {
        if child.kind() == Kind::Identifier
            && child != decl_name
            && MustUseResult::symbol_of(checker, child) == Some(symbol)
        {
            return true;
        }
        has_symbol_ref(checker, child, decl_name, symbol)
    })
}

fn type_wrapper_kind(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::AsExpression
            | Kind::NonNullExpression
            | Kind::SatisfiesExpression
            | Kind::TypeAssertionExpression
    )
}

fn is_type_wrapper(parent: P<Node>) -> bool {
    type_wrapper_kind(parent.kind())
        || matches!(parent.kind(), Kind::ExpressionWithTypeArguments | Kind::TypeQuery)
}

fn is_ignored_parent(parent: P<Node>) -> bool {
    matches!(
        parent.kind(),
        Kind::ClassDeclaration
            | Kind::FunctionDeclaration
            | Kind::MethodDeclaration
            | Kind::PropertyDeclaration
    )
}

fn is_handled_result(node: P<Node>) -> bool {
    if let Some(member) = es_parent(node)
        && matches!(member.kind(), Kind::PropertyAccessExpression | Kind::ElementAccessExpression)
    {
        let name = property_name(member);
        let call = es_parent(member);
        let method_is_called = call.is_some_and(|c| {
            c.kind() == Kind::CallExpression
                && unparen(c.as_call_expression().expression) == member
        });
        if let Some(name) = name
            && method_is_called
            && HANDLED_METHODS.contains(&name)
        {
            return true;
        }
        if let Some(parent) = es_parent(member)
            && parent.kind() != Kind::ExpressionStatement
        {
            return is_handled_result(parent);
        }
    }
    if node.kind() == Kind::AwaitExpression {
        return is_handled_result(unparen(node.as_await_expression().expression));
    }
    false
}

fn is_safe_try_argument(node: P<Node>) -> bool {
    let Some(call) = es_parent(node) else {
        return false;
    };
    call.kind() == Kind::CallExpression
        && contains_node(call.as_call_expression().arguments(), node)
        && is_safe_try_callee(unparen(call.as_call_expression().expression))
}

fn is_safe_try_callee(callee: P<Node>) -> bool {
    if callee.kind() == Kind::Identifier {
        return callee.text() == "safeTry";
    }
    property_name(callee) == Some("safeTry")
}

fn skip_type_wrappers(mut node: P<Node>) -> P<Node> {
    while let Some(parent) = es_parent(node) {
        if !type_wrapper_kind(parent.kind()) {
            return node;
        }
        node = parent;
    }
    node
}

fn unwrap_bind_chain(node: P<Node>) -> P<Node> {
    let mut current = skip_type_wrappers(node);
    while let Some(call) = bind_call(current) {
        current = skip_type_wrappers(call);
    }
    current
}

fn bind_call(node: P<Node>) -> Option<P<Node>> {
    let member = es_parent(node)?;
    let is_bind = match member.kind() {
        Kind::PropertyAccessExpression => {
            property_name(member) == Some("bind")
                && unparen(member.as_property_access_expression().expression) == node
        }
        Kind::ElementAccessExpression => {
            let access = member.as_element_access_expression();
            access.argument_expression.kind() == Kind::StringLiteral
                && access.argument_expression.text() == "bind"
                && unparen(access.expression) == node
        }
        _ => false,
    };
    if !is_bind {
        return None;
    }
    let call = es_parent(member)?;
    (call.kind() == Kind::CallExpression
        && unparen(call.as_call_expression().expression) == member)
        .then_some(call)
}

fn is_checked_result(node: P<Node>) -> bool {
    if node.kind() != Kind::Identifier {
        return false;
    }
    let Some(member) = es_parent(node) else {
        return false;
    };
    if member.kind() != Kind::PropertyAccessExpression {
        return false;
    }
    let name = property_name(member);
    let call = es_parent(member);
    matches!(name, Some("isOk" | "isErr"))
        && call.is_some_and(|c| c.kind() == Kind::CallExpression)
}

fn is_returned(node: P<Node>) -> bool {
    let mut current = Some(node);
    while let Some(cur) = current {
        match cur.kind() {
            Kind::ArrowFunction | Kind::ReturnStatement => return true,
            Kind::Block | Kind::SourceFile => return false,
            _ => {}
        }
        current = es_parent(cur);
    }
    false
}

fn enclosing_function(node: P<Node>) -> Option<P<Node>> {
    let mut current = es_parent(node);
    while let Some(cur) = current {
        if is_function_boundary(cur) {
            return Some(cur);
        }
        current = es_parent(cur);
    }
    None
}
