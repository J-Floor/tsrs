//! Port of `SonarJS` rule `synchronous-suite-callback` (S8785) from
//! `internal/rules/synchronous_suite_callback`.

use tsrs_ast::{self as ast, Kind, ModifierFlags, Node};
use tsrs_core::P;

use crate::protocol::{Fix, Range, RuleMessage, Suggestion};
use crate::rule::{Listener, Rule, RuleContext, trim_node_range};
use crate::sonar_rules::shared as sonar;
use crate::sonar_rules::shared::calltodeclaration::{
    follow_call_to_declaration, follow_reference_to_declaration,
};
use crate::sonar_rules::shared::testing::{
    AssertionEvidenceProfile, SUITE_FUNCTION_NAMES, TEST_FRAMEWORK_STRUCTURE_FUNCTIONS,
    TEST_FUNCTION_NAMES, all_assertion_frameworks, get_mocha_callee_parts, is_assertion_evidence,
};

const SUPPORTED_FRAMEWORKS: &[&str] = &["jest", "@jest/globals", "mocha", "cypress"];
const SUITE_BASE_NAMES: &[&str] = &["describe", "context", "suite", "fdescribe"];
const RAISING_MODIFIERS: &[&str] = &["only", "each"];

const REMOVE_ASYNC_TEXT: &str = r#"Remove the "async" keyword from this test suite callback; a test suite callback must be synchronous."#;
const ASYNC_SUITE_CALLBACK_TEXT: &str = r#"Move this async setup into a lifecycle hook or a test callback; any test declared after this "await" is silently dropped."#;
const REMOVE_ASYNC_QUICK_FIX_TEXT: &str = r#"Remove the "async" keyword"#;
const DROPPED_TEST_TEXT: &str = "This test is declared after the await and is never registered.";
const ASYNC_HELPER_CALL_TEXT: &str = r#"This async helper silently drops tests; remove its "async" keyword and move async setup into a lifecycle hook or a test callback."#;

fn build_remove_async_message() -> RuleMessage {
    RuleMessage {
        id: "removeAsync".into(),
        description: REMOVE_ASYNC_TEXT.into(),
        help: String::new(),
    }
}

fn build_async_suite_callback_message() -> RuleMessage {
    RuleMessage {
        id: "asyncSuiteCallback".into(),
        description: ASYNC_SUITE_CALLBACK_TEXT.into(),
        help: String::new(),
    }
}

fn build_remove_async_quick_fix_message() -> RuleMessage {
    RuleMessage {
        id: "removeAsyncQuickFix".into(),
        description: REMOVE_ASYNC_QUICK_FIX_TEXT.into(),
        help: String::new(),
    }
}

fn build_async_helper_call_message() -> RuleMessage {
    RuleMessage {
        id: "asyncHelperCall".into(),
        description: ASYNC_HELPER_CALL_TEXT.into(),
        help: String::new(),
    }
}

fn is_test_or_suite_name(name: &str) -> bool {
    TEST_FUNCTION_NAMES.contains(&name) || SUITE_FUNCTION_NAMES.contains(&name)
}

#[derive(Clone, Copy)]
struct RaisingSuiteCallback {
    callback: P<Node>,
    by_reference: bool,
}

enum AsyncSuiteOutcome {
    NoTopLevelAwait,
    AwaitedHelperReported { skip_await: P<Node> },
    AsyncSuiteReported,
}

#[derive(Default)]
pub struct SynchronousSuiteCallback {
    enabled: bool,
    assertion_profile: AssertionEvidenceProfile,
}

impl Rule for SynchronousSuiteCallback {
    fn initialize(&mut self, ctx: &mut RuleContext<'_>) {
        self.enabled =
            sonar::imports_or_depends_on_module(ctx, SUPPORTED_FRAMEWORKS, SUPPORTED_FRAMEWORKS);
        if self.enabled && self.assertion_profile.is_empty() {
            self.assertion_profile = all_assertion_frameworks();
        }
    }

    fn listens_to(&self, listener: Listener) -> bool {
        self.enabled && listener == Listener::Enter(Kind::CallExpression)
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        if !self.enabled || listener != Listener::Enter(Kind::CallExpression) {
            return;
        }
        if node.expression().is_some_and(|e| e.kind() == Kind::ImportKeyword) {
            return;
        }
        let Some(raising) = get_raising_suite_callback(ctx, node) else {
            return;
        };
        self.visit_raising_suite_callback(ctx, raising);
    }
}

impl SynchronousSuiteCallback {
    fn visit_raising_suite_callback(
        &self,
        ctx: &mut RuleContext<'_>,
        raising: RaisingSuiteCallback,
    ) {
        let callback = raising.callback;
        let outcome = if is_async(callback) {
            Some(Self::analyze_async_suite_callback(ctx, callback))
        } else {
            None
        };

        if matches!(outcome, Some(AsyncSuiteOutcome::NoTopLevelAwait)) {
            report_remove_async(ctx, callback, !raising.by_reference);
        }

        let skip_await = match outcome {
            Some(AsyncSuiteOutcome::AwaitedHelperReported { skip_await }) => Some(skip_await),
            _ => None,
        };
        self.report_unawaited_async_helper_calls(ctx, callback, skip_await);
    }

    fn analyze_async_suite_callback(
        ctx: &mut RuleContext<'_>,
        callback: P<Node>,
    ) -> AsyncSuiteOutcome {
        let Some(top_level_await) = find_first_top_level_await(ctx, callback) else {
            return AsyncSuiteOutcome::NoTopLevelAwait;
        };

        if let Some(outcome) =
            Self::try_report_awaited_async_helper_call(ctx, callback, top_level_await)
        {
            return outcome;
        }

        report_async_suite_callback(ctx, callback, top_level_await);
        AsyncSuiteOutcome::AsyncSuiteReported
    }

    fn try_report_awaited_async_helper_call(
        ctx: &mut RuleContext<'_>,
        callback: P<Node>,
        top_level_await: P<Node>,
    ) -> Option<AsyncSuiteOutcome> {
        let awaited_call = get_awaited_call(top_level_await)?;
        let next_describe_await = callback
            .body()
            .filter(|b| b.kind() == Kind::Block)
            .and_then(|body| find_next_top_level_await_after(ctx, body, top_level_await));
        let reported = report_async_helper_call(
            ctx,
            awaited_call,
            callback,
            Some(top_level_await),
            next_describe_await,
        );
        if !reported {
            return None;
        }
        Some(AsyncSuiteOutcome::AwaitedHelperReported { skip_await: top_level_await })
    }

    fn report_unawaited_async_helper_calls(
        &self,
        ctx: &mut RuleContext<'_>,
        callback: P<Node>,
        skip_await: Option<P<Node>>,
    ) {
        let Some(body) = callback.body() else {
            return;
        };
        let is_block = body.kind() == Kind::Block;
        let mut stack = if is_block { sonar::children_of(body) } else { vec![body] };
        while let Some(current) = stack.pop() {
            if sonar::is_function_node(current) {
                continue;
            }
            let expr = if current.kind() == Kind::ExpressionStatement {
                current.expression().map(sonar::unparen)
            } else if !is_block && current == body {
                Some(sonar::unparen(body))
            } else {
                None
            };
            let Some(expr) = expr else {
                stack.extend(sonar::children_of(current));
                continue;
            };
            let next_describe_await =
                if is_block { find_next_top_level_await_after(ctx, body, expr) } else { None };
            self.report_async_helper_expression(
                ctx,
                expr,
                callback,
                skip_await,
                next_describe_await,
            );
        }
    }

    fn report_async_helper_expression(
        &self,
        ctx: &mut RuleContext<'_>,
        expr: P<Node>,
        callback: P<Node>,
        skip_await: Option<P<Node>>,
        next_describe_await: Option<P<Node>>,
    ) -> bool {
        if is_estree_call(expr) && !self.should_skip_helper_resolution(ctx, expr) {
            return report_async_helper_call(ctx, expr, callback, None, None);
        }
        if expr.kind() == Kind::AwaitExpression
            && Some(expr) != skip_await
            && let Some(argument) = expr.expression().map(sonar::unparen)
            && is_estree_call(argument)
            && !self.should_skip_helper_resolution(ctx, argument)
        {
            return report_async_helper_call(
                ctx,
                argument,
                callback,
                Some(expr),
                next_describe_await,
            );
        }
        false
    }

    fn should_skip_helper_resolution(&self, ctx: &mut RuleContext<'_>, call: P<Node>) -> bool {
        let is_known_framework_registration = get_mocha_callee_parts(sonar::callee(call))
            .is_some_and(|parts| {
                TEST_FRAMEWORK_STRUCTURE_FUNCTIONS.contains(&parts.base.text())
                    && is_supported_framework_construct(ctx, parts.base)
            });
        is_known_framework_registration
            || is_assertion_evidence(ctx, call, &self.assertion_profile, None)
    }
}

fn is_async(node: P<Node>) -> bool {
    ast::has_syntactic_modifier(node, ModifierFlags::Async)
}

fn report_async_suite_callback(
    ctx: &mut RuleContext<'_>,
    callback: P<Node>,
    top_level_await: P<Node>,
) {
    let secondary_locations: Vec<sonar::IssueLocation> =
        find_tests_registered_after(ctx, callback, top_level_await, None)
            .into_iter()
            .map(|test| sonar::to_secondary_location(ctx.source_file, test, DROPPED_TEST_TEXT))
            .collect();

    sonar::report_node(
        ctx,
        top_level_await,
        build_async_suite_callback_message(),
        &secondary_locations,
    );
}

fn get_raising_suite_callback(
    ctx: &mut RuleContext<'_>,
    node: P<Node>,
) -> Option<RaisingSuiteCallback> {
    let parts = get_mocha_callee_parts(sonar::callee(node))?;
    if !SUITE_BASE_NAMES.contains(&parts.base.text()) {
        return None;
    }
    if parts.modifiers.iter().any(|m| !RAISING_MODIFIERS.contains(&m.as_str())) {
        return None;
    }
    if !is_supported_framework_construct(ctx, parts.base) {
        return None;
    }
    let arguments = node.arguments();
    for &argument in arguments {
        let arg = sonar::unparen(argument);
        if is_suite_callback(arg) {
            return Some(RaisingSuiteCallback { callback: arg, by_reference: false });
        }
    }
    for &argument in arguments {
        let arg = sonar::unparen(argument);
        if arg.kind() != Kind::Identifier {
            continue;
        }
        let Some(decl) = follow_reference_to_declaration(ctx, arg) else {
            continue;
        };
        if !is_in_file(ctx, decl) || !is_function_like(decl) {
            continue;
        }
        return Some(RaisingSuiteCallback { callback: decl, by_reference: true });
    }
    None
}

fn is_in_file(ctx: &RuleContext<'_>, decl: P<Node>) -> bool {
    ast::get_source_file_of_node(decl) == Some(ctx.source_file)
}

fn is_suite_callback(node: P<Node>) -> bool {
    matches!(node.kind(), Kind::FunctionExpression | Kind::ArrowFunction)
}

fn is_supported_framework_construct(ctx: &mut RuleContext<'_>, identifier: P<Node>) -> bool {
    let scope_id = sonar::get_scope(ctx, identifier);
    let var_id = sonar::get_variable_from_scope(ctx, scope_id, identifier.text());
    let has_defs = var_id.is_some_and(|vid| {
        let sm_rc = sonar::get_scope_manager(ctx);
        let sm = sm_rc.borrow();
        !sm.var(vid).defs.is_empty()
    });
    if has_defs {
        let Some(fqn) = sonar::get_fully_qualified_name(ctx, identifier) else {
            return false;
        };
        for &module in SUPPORTED_FRAMEWORKS {
            let prefix = module.replace('/', ".");
            if fqn == prefix || fqn.strip_prefix(&prefix).is_some_and(|rest| rest.starts_with('.'))
            {
                return true;
            }
        }
        return false;
    }
    true
}

fn report_remove_async(ctx: &mut RuleContext<'_>, callback: P<Node>, with_quick_fix: bool) {
    if !matches!(
        callback.kind(),
        Kind::ArrowFunction | Kind::FunctionExpression | Kind::FunctionDeclaration
    ) {
        return;
    }
    let Some(async_token) = callback
        .modifiers()
        .and_then(|mods| mods.nodes().iter().copied().find(|m| m.kind() == Kind::AsyncKeyword))
    else {
        return;
    };
    let async_range = Range {
        pos: tsrs_scanner::get_token_pos_of_node(async_token, ctx.source_file, false),
        end: async_token.end().expect_source("async modifier end"),
    };
    if with_quick_fix {
        let source_file = ctx.source_file;
        sonar::report_range_with_suggestions(
            ctx,
            async_range,
            build_remove_async_message(),
            &[],
            move || {
                let token_after_async_start =
                    tsrs_scanner::skip_trivia(source_file.text(), async_range.end);
                vec![Suggestion {
                    message: build_remove_async_quick_fix_message(),
                    fixes: vec![Fix {
                        range: Range { pos: async_range.pos, end: token_after_async_start },
                        text: String::new(),
                    }],
                }]
            },
        );
    } else {
        sonar::report_range(ctx, async_range, build_remove_async_message(), &[]);
    }
}

fn find_next_top_level_await_after(
    ctx: &RuleContext<'_>,
    body: P<Node>,
    after_node: P<Node>,
) -> Option<P<Node>> {
    let after_end = node_end(ctx, after_node);
    for &stmt in body.statements() {
        if stmt.kind() != Kind::ExpressionStatement {
            continue;
        }
        if let Some(expression) = stmt.expression().map(sonar::unparen)
            && expression.kind() == Kind::AwaitExpression
            && node_start(ctx, stmt) >= after_end
        {
            return Some(expression);
        }
    }
    None
}

fn report_async_helper_call(
    ctx: &mut RuleContext<'_>,
    call_node: P<Node>,
    describe_callback: P<Node>,
    await_node: Option<P<Node>>,
    next_describe_await: Option<P<Node>>,
) -> bool {
    let Some(decl) = follow_call_to_declaration(ctx, call_node) else {
        return false;
    };

    if !ast::get_combined_modifier_flags(decl).intersects(ModifierFlags::Async) {
        return false;
    }

    if !is_in_file(ctx, decl) || !is_function_like(decl) {
        return false;
    }

    let Some(helper_await) = find_first_top_level_await(ctx, decl) else {
        return false;
    };

    let dropped_in_helper = find_tests_registered_after(ctx, decl, helper_await, None);
    if dropped_in_helper.is_empty() {
        return false;
    }

    let dropped_in_describe = await_node.map_or_else(Vec::new, |aw| {
        find_tests_registered_after(ctx, describe_callback, aw, next_describe_await)
    });

    let secondary_locations: Vec<sonar::IssueLocation> = dropped_in_helper
        .into_iter()
        .chain(dropped_in_describe)
        .map(|test| sonar::to_secondary_location(ctx.source_file, test, DROPPED_TEST_TEXT))
        .collect();

    sonar::report_node(ctx, call_node, build_async_helper_call_message(), &secondary_locations);
    true
}

// ---- Async analysis helpers (ported from async_analysis.go) ----

fn is_function_like(node: P<Node>) -> bool {
    match node.kind() {
        Kind::FunctionExpression | Kind::ArrowFunction => true,
        Kind::FunctionDeclaration
        | Kind::MethodDeclaration
        | Kind::GetAccessor
        | Kind::SetAccessor
        | Kind::Constructor => node.body().is_some(),
        _ => false,
    }
}

fn is_estree_call(node: P<Node>) -> bool {
    node.kind() == Kind::CallExpression
        && node.expression().is_some_and(|e| e.kind() != Kind::ImportKeyword)
        && !sonar::has_chain_expression_parent(node)
}

fn get_awaited_call(await_node: P<Node>) -> Option<P<Node>> {
    if await_node.kind() == Kind::AwaitExpression {
        let argument = sonar::unparen(await_node.expression()?);
        if is_estree_call(argument) {
            return Some(argument);
        }
    }
    None
}

fn node_start(ctx: &RuleContext<'_>, node: P<Node>) -> u32 {
    trim_node_range(ctx.source_file, node).pos
}

fn node_end(ctx: &RuleContext<'_>, node: P<Node>) -> u32 {
    trim_node_range(ctx.source_file, node).end
}

fn is_top_level_await(node: P<Node>) -> bool {
    node.kind() == Kind::AwaitExpression
        || (node.kind() == Kind::ForOfStatement
            && node.as_for_in_or_of_statement().await_modifier().is_some())
}

fn find_first_top_level_await(ctx: &RuleContext<'_>, callback: P<Node>) -> Option<P<Node>> {
    let body = callback.body()?;
    let mut stack = vec![body];
    let mut earliest: Option<P<Node>> = None;
    let mut earliest_start = u32::MAX;
    while let Some(current) = stack.pop() {
        if sonar::is_function_node(current) {
            continue;
        }
        if is_top_level_await(current) {
            let start = node_start(ctx, current);
            if start < earliest_start {
                earliest = Some(current);
                earliest_start = start;
            }
        }
        stack.extend(sonar::children_of(current));
    }
    earliest
}

fn find_tests_registered_after(
    ctx: &RuleContext<'_>,
    callback: P<Node>,
    await_node: P<Node>,
    before_node: Option<P<Node>>,
) -> Vec<P<Node>> {
    let Some(body) = callback.body() else {
        return Vec::new();
    };
    if body.kind() != Kind::Block {
        return Vec::new();
    }
    let suspend_offset = if await_node.kind() == Kind::ForOfStatement {
        node_start(ctx, await_node)
    } else {
        node_end(ctx, await_node)
    };
    let end_offset = before_node.map_or(u32::MAX, |b| node_start(ctx, b));
    let mut tests = Vec::new();
    let mut stack = sonar::children_of(body);
    while let Some(current) = stack.pop() {
        if sonar::is_function_node(current) {
            continue;
        }
        let start = node_start(ctx, current);
        if current.kind() == Kind::ExpressionStatement
            && let Some(expression) = current.expression().map(sonar::unparen)
            && is_estree_call(expression)
            && start >= suspend_offset
            && start < end_offset
            && let Some(callee) = sonar::callee(expression)
            && let Some(parts) = get_mocha_callee_parts(Some(callee))
            && is_test_or_suite_name(parts.base.text())
        {
            tests.push(callee);
            continue;
        }
        stack.extend(sonar::children_of(current));
    }
    tests.sort_by_key(|&t| node_start(ctx, t));
    tests
}
