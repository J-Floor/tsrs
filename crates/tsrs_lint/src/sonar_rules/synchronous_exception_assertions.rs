//! Port of `SonarJS` rule `synchronous-exception-assertions` (S9072) from
//! `internal/rules/synchronous_exception_assertions`.

use tsrs_ast::{self as ast, FunctionFlags, Kind, ModifierFlags, Node, SourceFile};
use tsrs_checker::{Type, TypeFlags};
use tsrs_core::P;

use crate::protocol::{Fix, Range, RuleMessage, Suggestion};
use crate::rule::{Listener, Rule, RuleContext, replace_node, trim_node_range};
use crate::sonar_rules::shared as sonar;
use crate::sonar_rules::shared::testing::{collect_call_chain, unwrap_chain_expression};

const NON_CALLABLE_MESSAGE: &str = "`{{matcher}}` can only test exceptions thrown by a function it invokes. Wrap the code that may throw in a function.";

const EXPECT_FQNS: &[&str] = &["@jest.globals.expect", "vitest.expect", "bun:test.expect"];
const SUPPORTED_MODULES: &[&str] = &["@jest/globals", "vitest", "bun:test"];
const EXCEPTION_MATCHERS: &[&str] = &["toThrow", "toThrowError"];
const TEST_CONSTRUCTS: &[&str] = &[
    "it",
    "specify",
    "test",
    "before",
    "after",
    "beforeEach",
    "afterEach",
    "beforeAll",
    "afterAll",
];
const TEST_MODIFIERS: &[&str] = &["only", "concurrent", "failing", "sequential", "skip", "todo"];

fn build_non_callable_message(matcher: &str) -> RuleMessage {
    RuleMessage {
        id: "nonCallable".into(),
        description: sonar::expand_message(NON_CALLABLE_MESSAGE, &[("matcher", matcher)]),
        help: String::new(),
    }
}

fn build_async_callback_message() -> RuleMessage {
    RuleMessage {
        id: "asyncCallback".into(),
        description: "This exception assertion only catches synchronous throws; use a rejection assertion for the async callback.".into(),
        help: String::new(),
    }
}

fn build_wrap_in_callback_message() -> RuleMessage {
    RuleMessage {
        id: "wrapInCallback".into(),
        description: "Wrap the asserted operation in a synchronous callback.".into(),
        help: String::new(),
    }
}

fn build_use_rejection_assertion_message() -> RuleMessage {
    RuleMessage {
        id: "useRejectionAssertion".into(),
        description: "Use a rejection assertion for the async callback.".into(),
        help: String::new(),
    }
}

struct ExceptionAssertion {
    call: P<Node>,
    root: P<Node>,
    actual: P<Node>,
    not: Option<P<Node>>,
    matcher: String,
}

#[derive(Default)]
pub struct SynchronousExceptionAssertions;

impl Rule for SynchronousExceptionAssertions {
    fn listens_to(&self, listener: Listener) -> bool {
        listener == Listener::Enter(Kind::CallExpression)
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        if listener != Listener::Enter(Kind::CallExpression)
            || !sonar::is_required_parser_services(ctx)
            || !is_call_node(Some(node))
        {
            return;
        }
        let Some(assertion) = get_assertion(ctx, node) else {
            return;
        };

        if is_explicit_async_callback(assertion.actual) {
            if let Some(suggestions) = get_async_callback_suggestion(ctx, &assertion) {
                sonar::report_node_with_suggestions(
                    ctx,
                    assertion.actual,
                    build_async_callback_message(),
                    &[],
                    move || suggestions,
                );
            } else {
                sonar::report_node(ctx, assertion.actual, build_async_callback_message(), &[]);
            }
            return;
        }

        if !is_definitely_non_callable(ctx, assertion.actual) {
            return;
        }

        if let Some(suggestions) = get_non_callable_suggestion(ctx, assertion.actual) {
            sonar::report_node_with_suggestions(
                ctx,
                assertion.actual,
                build_non_callable_message(&assertion.matcher),
                &[],
                move || suggestions,
            );
        } else {
            sonar::report_node(
                ctx,
                assertion.actual,
                build_non_callable_message(&assertion.matcher),
                &[],
            );
        }
    }
}

fn get_assertion(ctx: &mut RuleContext<'_>, node: P<Node>) -> Option<ExceptionAssertion> {
    if !is_call_node(Some(node)) {
        return None;
    }
    let callee = sonar::callee(node)?;
    let matcher_prop = sonar::member_property(callee)?;
    if !is_member_expression(Some(callee))
        || sonar::is_computed_member(callee)
        || !sonar::is_identifier(Some(matcher_prop), &[])
        || !EXCEPTION_MATCHERS.contains(&matcher_prop.text())
    {
        return None;
    }

    if !sonar::has_chain_expression_parent(node)
        && let Some(parent) = sonar::estree_parent(node)
        && ((sonar::is_member_expression(parent) && sonar::member_object(parent) == Some(node))
            || (is_call_node(Some(parent)) && sonar::callee(parent) == Some(node)))
    {
        return None;
    }

    let chain = collect_call_chain(node);
    if !chain.complete {
        return None;
    }
    let root = get_expect_call(ctx, node)?;
    let arguments = root.arguments();
    if arguments.is_empty() {
        return None;
    }

    let root_member_names = get_member_names(sonar::callee(root));
    let matcher_segments = if root_member_names.is_empty() {
        &chain.segments[..]
    } else {
        let end = chain.segments.len().saturating_sub(root_member_names.len());
        &chain.segments[..end]
    };
    if matcher_segments.len() != 1 && matcher_segments.len() != 2 {
        return None;
    }

    let not = if matcher_segments.len() > 1 && matcher_segments[1].name == "not" {
        Some(matcher_segments[1].node)
    } else {
        None
    };
    if matcher_segments.len() == 2 && not.is_none() {
        return None;
    }
    if let Some(not_node) = not {
        let not_member = sonar::estree_parent(not_node);
        let not_call = not_member
            .filter(|&m| !sonar::has_chain_expression_parent(m))
            .and_then(sonar::estree_parent);
        if let Some(nm) = not_member
            && sonar::is_member_expression(nm)
            && let Some(nc) = not_call
            && is_call_node(Some(nc))
            && sonar::callee(nc) == Some(nm)
        {
            return None;
        }
    }

    let first_arg = *arguments.first()?;
    if first_arg.kind() == Kind::SpreadElement {
        return None;
    }
    let actual = sonar::unparen(first_arg);

    Some(ExceptionAssertion {
        call: node,
        root,
        actual,
        not,
        matcher: matcher_prop.text().to_owned(),
    })
}

fn is_expect_call(ctx: &mut RuleContext<'_>, callee: P<Node>) -> bool {
    if let Some(fqn) = sonar::get_fully_qualified_name(ctx, callee)
        && !fqn.is_empty()
        && EXPECT_FQNS.contains(&fqn.as_str())
    {
        return is_runtime_binding(ctx, callee);
    }

    is_require_expect_call(callee) || is_require_expect_binding(ctx, callee)
}

fn get_expect_call(ctx: &mut RuleContext<'_>, call: P<Node>) -> Option<P<Node>> {
    let mut current = Some(call);
    while let Some(curr) = current {
        if !is_call_node(Some(curr)) && !sonar::is_member_expression(curr) {
            break;
        }
        if curr.kind() == Kind::CallExpression {
            let callee = sonar::callee(curr)?;
            if is_expect_call(ctx, callee) {
                return Some(curr);
            }
            current = Some(unwrap_chain_expression(callee));
        } else {
            current = sonar::member_object(curr).map(unwrap_chain_expression);
        }
    }
    None
}

fn is_runtime_binding(ctx: &mut RuleContext<'_>, node: P<Node>) -> bool {
    let Some(identifier) = get_root_identifier(node) else {
        return true;
    };

    let scope_id = sonar::get_scope(ctx, identifier);
    let Some(var_id) = sonar::get_variable_from_scope(ctx, scope_id, identifier.text()) else {
        return false;
    };
    let sm_rc = sonar::get_scope_manager(ctx);
    let sm = sm_rc.borrow();
    let variable = sm.var(var_id);
    if let Some(import_def) =
        variable.defs.iter().find(|def| def.def_type == sonar::DefinitionType::ImportBinding)
    {
        let declaration = import_def.parent;
        let specifier = import_def.node;
        let specifier_is_type =
            specifier.kind() == Kind::ImportSpecifier && specifier.is_type_only();
        return !declaration.is_some_and(sonar::is_type_only_import) && !specifier_is_type;
    }

    variable.defs.iter().any(|def| def.def_type == sonar::DefinitionType::Variable)
}

fn is_require_expect_call(node: P<Node>) -> bool {
    is_member_expression(Some(node))
        && !sonar::is_computed_member(node)
        && sonar::is_identifier(sonar::member_property(node), &["expect"])
        && sonar::member_object(node).is_some_and(is_supported_require)
}

fn is_require_expect_binding(ctx: &mut RuleContext<'_>, node: P<Node>) -> bool {
    if node.kind() != Kind::Identifier {
        return false;
    }

    let scope_id = sonar::get_scope(ctx, node);
    let Some(var_id) = sonar::get_variable_from_scope(ctx, scope_id, node.text()) else {
        return false;
    };
    let declarators: Vec<P<Node>> = {
        let sm_rc = sonar::get_scope_manager(ctx);
        let sm = sm_rc.borrow();
        sm.var(var_id)
            .defs
            .iter()
            .filter(|def| def.def_type == sonar::DefinitionType::Variable)
            .map(|def| def.node)
            .collect()
    };

    for declarator in declarators {
        let Some(initializer) = sonar::init(declarator) else {
            continue;
        };
        if !is_supported_require(initializer) {
            continue;
        }

        if is_member_expression(Some(initializer))
            && !sonar::is_computed_member(initializer)
            && sonar::is_identifier(sonar::member_property(initializer), &["expect"])
        {
            return true;
        }

        if let Some(id) = declarator.name()
            && id.kind() == Kind::ObjectBindingPattern
        {
            return id.elements().iter().any(|&property| {
                if property.kind() != Kind::BindingElement
                    || property.as_binding_element().dot_dot_dot_token().is_some()
                {
                    return false;
                }
                let Some(key) = property.property_name().or_else(|| property.name()) else {
                    return false;
                };
                if key.kind() != Kind::Identifier {
                    return false;
                }
                let Some(value) = property.name() else {
                    return false;
                };
                key.text() == "expect"
                    && value.kind() == Kind::Identifier
                    && property.as_binding_element().initializer().is_none()
                    && value.text() == node.text()
            });
        }
    }

    false
}

fn is_supported_require(node: P<Node>) -> bool {
    let Some(require_call) = get_require_call(node) else {
        return false;
    };
    let Some(&first_arg) = require_call.arguments().first() else {
        return false;
    };
    let module_name = sonar::unparen(first_arg);
    sonar::is_string_literal(module_name) && SUPPORTED_MODULES.contains(&module_name.text())
}

fn get_require_call(node: P<Node>) -> Option<P<Node>> {
    if is_call_expression(Some(node))
        && sonar::is_identifier(sonar::callee(node), &["require"])
        && node.arguments().len() == 1
    {
        return Some(node);
    }
    if is_member_expression(Some(node)) {
        return get_require_call(sonar::member_object(node)?);
    }
    None
}

fn get_root_identifier(node: P<Node>) -> Option<P<Node>> {
    let mut current = sonar::unparen(node);
    while sonar::is_member_expression(current) {
        current = sonar::member_object(current)?;
    }
    (current.kind() == Kind::Identifier).then_some(current)
}

fn get_member_names(node: Option<P<Node>>) -> Vec<&'static str> {
    let mut names = Vec::new();
    let mut current = node;
    while let Some(curr) = current {
        let Some(prop) = sonar::member_property(curr) else {
            break;
        };
        if !is_member_expression(Some(curr))
            || sonar::is_computed_member(curr)
            || !sonar::is_identifier(Some(prop), &[])
        {
            break;
        }
        names.push(prop.text());
        current = sonar::member_object(curr);
    }
    names.reverse();
    names
}

fn is_explicit_async_callback(node: P<Node>) -> bool {
    if !matches!(node.kind(), Kind::ArrowFunction | Kind::FunctionExpression) {
        return false;
    }
    ast::has_syntactic_modifier(node, ModifierFlags::Async)
        && !ast::get_function_flags(Some(node)).intersects(FunctionFlags::Generator)
}

fn is_definitely_non_callable(ctx: &mut RuleContext<'_>, node: P<Node>) -> bool {
    let t = sonar::get_type_from_tree_node(ctx, node);
    if sonar::is_any_or_unknown_type(t) || is_uncertain_type(t) {
        return false;
    }

    let types: &[P<Type>] = if t.is_union() { t.types() } else { std::slice::from_ref(&t) };
    for &constituent in types {
        if sonar::is_any_or_unknown_type(constituent) || is_uncertain_type(constituent) {
            return false;
        }
        if !ctx.checker.get_call_signatures(constituent).is_empty() {
            return false;
        }
    }
    true
}

fn is_uncertain_type(t: P<Type>) -> bool {
    t.flags().intersects(
        TypeFlags::Any
            | TypeFlags::Unknown
            | TypeFlags::TypeParameter
            | TypeFlags::IndexedAccess
            | TypeFlags::Conditional
            | TypeFlags::Substitution,
    )
}

fn get_non_callable_suggestion(
    ctx: &mut RuleContext<'_>,
    actual: P<Node>,
) -> Option<Vec<Suggestion>> {
    if !is_call_expression(Some(actual)) && actual.kind() != Kind::NewExpression {
        return None;
    }
    if sonar::is_thenable_or_thenable_union(ctx, actual) {
        return None;
    }

    let text = format!("() => {}", get_text(ctx.source_file, actual));
    Some(vec![Suggestion {
        message: build_wrap_in_callback_message(),
        fixes: vec![replace_node(ctx.source_file, actual, text)],
    }])
}

fn get_async_callback_suggestion(
    ctx: &mut RuleContext<'_>,
    assertion: &ExceptionAssertion,
) -> Option<Vec<Suggestion>> {
    get_enclosing_async_test_callback(ctx, assertion.call)?;
    if !is_standalone_expression(assertion.call) {
        return None;
    }

    let target = assertion
        .not
        .or_else(|| sonar::callee(assertion.call).and_then(sonar::member_property))?;
    let source_file = ctx.source_file;
    Some(vec![Suggestion {
        message: build_use_rejection_assertion_message(),
        fixes: vec![
            insert_before(source_file, assertion.root, "await ".to_owned()),
            replace_node(
                source_file,
                assertion.actual,
                format!("({})()", get_text(source_file, assertion.actual)),
            ),
            insert_before(source_file, target, "rejects.".to_owned()),
        ],
    }])
}

fn insert_before(file: P<SourceFile>, node: P<Node>, text: String) -> Fix {
    let pos = trim_node_range(file, node).pos;
    Fix { range: Range { pos, end: pos }, text }
}

fn get_enclosing_async_test_callback(ctx: &mut RuleContext<'_>, node: P<Node>) -> Option<P<Node>> {
    let mut ancestor = node.parent();
    while let Some(anc) = ancestor {
        if !sonar::is_function_node(anc) {
            ancestor = anc.parent();
            continue;
        }

        if anc.kind() == Kind::FunctionDeclaration {
            return None;
        }
        let parent = sonar::estree_parent(anc)?;
        if !ast::has_syntactic_modifier(anc, ModifierFlags::Async)
            || first_param_is_identifier(anc)
            || !is_call_node(Some(parent))
            || !parent.arguments().iter().any(|&arg| sonar::unparen(arg) == anc)
            || !is_recognized_test_or_hook(ctx, parent)
        {
            return None;
        }
        return Some(anc);
    }
    None
}

fn first_param_is_identifier(fn_node: P<Node>) -> bool {
    let Some(&param) = fn_node.parameters().first() else {
        return false;
    };
    let decl = param.as_parameter_declaration();
    param.name().is_some_and(|n| n.kind() == Kind::Identifier)
        && decl.initializer().is_none()
        && decl.dot_dot_dot_token().is_none()
}

fn is_standalone_expression(node: P<Node>) -> bool {
    if sonar::has_chain_expression_parent(node) {
        return false;
    }
    sonar::estree_parent(node).is_some_and(|p| p.kind() == Kind::ExpressionStatement)
}

fn is_recognized_test_or_hook(ctx: &mut RuleContext<'_>, call: P<Node>) -> bool {
    let Some(callee) = sonar::callee(call) else {
        return false;
    };
    let Some(fqn) = sonar::get_fully_qualified_name(ctx, callee) else {
        return false;
    };
    if fqn.is_empty() {
        return false;
    }
    for &module_name in SUPPORTED_MODULES {
        let prefix = format!("{}.", module_name.replace('/', "."));
        if let Some(rest) = fqn.strip_prefix(&prefix) {
            let mut parts = rest.split('.');
            let Some(first) = parts.next() else {
                return false;
            };
            return TEST_CONSTRUCTS.contains(&first)
                && parts.all(|p| TEST_MODIFIERS.contains(&p))
                && is_runtime_binding(ctx, callee);
        }
    }
    false
}

fn get_text(source_file: P<SourceFile>, node: P<Node>) -> String {
    tsrs_scanner::get_source_text_of_node_from_source_file(source_file, node, false)
}

fn is_call_node(node: Option<P<Node>>) -> bool {
    let Some(node) = node else {
        return false;
    };
    node.kind() == Kind::CallExpression
        && node.expression().is_some_and(|e| e.kind() != Kind::ImportKeyword)
}

fn is_call_expression(child: Option<P<Node>>) -> bool {
    let Some(child) = child else {
        return false;
    };
    is_call_node(Some(child)) && !sonar::has_chain_expression_parent(child)
}

fn is_member_expression(child: Option<P<Node>>) -> bool {
    let Some(child) = child else {
        return false;
    };
    sonar::is_member_expression(child) && !sonar::has_chain_expression_parent(child)
}
