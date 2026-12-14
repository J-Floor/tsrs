//! Port of `SonarJS` rule `testing-library-prefer-query-by-disappearance` (S9153) from
//! `internal/rules/testing_library_prefer_query_by_disappearance`.

use tsrs_ast::{self as ast, FunctionFlags, Kind, Node};
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext, replace_node};
use crate::sonar_rules::shared as sonar;
use crate::sonar_rules::shared::testinglibrary::{
    self, DirectTestingLibraryBindingOptions,
};

fn build_throwing_query_message() -> RuleMessage {
    RuleMessage {
        id: "throwingQuery".into(),
        description:
            "Use a queryBy* callback so waitForElementToBeRemoved can report a clear error when the element is already absent."
                .into(),
        help: String::new(),
    }
}

fn build_async_query_message() -> RuleMessage {
    RuleMessage {
        id: "asyncQuery".into(),
        description:
            "A findBy* query returns a promise, not the element required by this disappearance wait."
                .into(),
        help: String::new(),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum QueryKind {
    Get,
    Find,
}

#[derive(Clone, Copy)]
struct Query {
    kind: QueryKind,
    method: P<Node>,
}

fn is_get_query_name(name: &str) -> bool {
    let rest = name.strip_prefix("getAllBy").or_else(|| name.strip_prefix("getBy"));
    rest.is_some_and(|r| r.as_bytes().first().is_some_and(u8::is_ascii_uppercase))
}

fn is_find_query_name(name: &str) -> bool {
    let rest = name.strip_prefix("findAllBy").or_else(|| name.strip_prefix("findBy"));
    rest.is_some_and(|r| r.as_bytes().first().is_some_and(u8::is_ascii_uppercase))
}

fn is_testing_library_binding(
    ctx: &mut RuleContext<'_>,
    node: P<Node>,
    imported_name: &str,
) -> bool {
    testinglibrary::is_direct_testing_library_binding(
        ctx,
        node,
        imported_name,
        DirectTestingLibraryBindingOptions {
            allow_namespace_import: true,
            allow_subpath_import: true,
        },
    )
}

fn get_query(ctx: &mut RuleContext<'_>, node: P<Node>) -> Option<Query> {
    let node = sonar::unwrap_typescript_expression(node);
    if node.kind() != Kind::CallExpression
        || node.expression().is_some_and(|e| e.kind() == Kind::ImportKeyword)
    {
        return None;
    }
    // A call ending an optional chain is a ChainExpression in ESTree.
    if sonar::has_chain_expression_parent(node) {
        return None;
    }
    let callee = sonar::callee(node)?;
    // `(screen?.getByRole)(...)`: the callee is a ChainExpression in ESTree.
    if !sonar::is_dot_notation(callee)
        || sonar::has_chain_expression_parent(callee)
        || !is_testing_library_binding(ctx, sonar::member_object(callee)?, "screen")
    {
        return None;
    }
    let method = callee.name()?;
    let name = method.text();
    if is_get_query_name(name) {
        return Some(Query { kind: QueryKind::Get, method });
    }
    if is_find_query_name(name) {
        return Some(Query { kind: QueryKind::Find, method });
    }
    None
}

fn get_simple_callback_query(ctx: &mut RuleContext<'_>, node: P<Node>) -> Option<Query> {
    let node = sonar::unparen(node);
    if !matches!(node.kind(), Kind::ArrowFunction | Kind::FunctionExpression) {
        return None;
    }
    let flags = ast::get_function_flags(Some(node));
    if flags.intersects(FunctionFlags::Async | FunctionFlags::Generator) {
        return None;
    }

    let body = node.body()?;
    if body.kind() != Kind::Block {
        return get_query(ctx, body);
    }

    let statements = body.statements();
    if statements.len() != 1 {
        return None;
    }

    let statement = statements[0];
    if statement.kind() != Kind::ReturnStatement {
        return None;
    }
    let expr = statement.expression()?;
    get_query(ctx, expr)
}

fn report(ctx: &mut RuleContext<'_>, query: Query, message: RuleMessage) {
    if query.kind == QueryKind::Get {
        let file = ctx.source_file;
        let replacement = query.method.text().replacen("get", "query", 1);
        ctx.report_node_with_fixes(query.method, message, || {
            vec![replace_node(file, query.method, replacement)]
        });
        return;
    }
    ctx.report_node(query.method, message);
}

#[derive(Default)]
pub struct TestingLibraryPreferQueryByDisappearance {
    enabled: bool,
}

impl Rule for TestingLibraryPreferQueryByDisappearance {
    fn initialize(&mut self, ctx: &mut RuleContext<'_>) {
        self.enabled = testinglibrary::imports_testing_library(ctx);
    }

    fn listens_to(&self, listener: Listener) -> bool {
        self.enabled && matches!(listener, Listener::Enter(Kind::CallExpression))
    }

    fn visit(&mut self, _listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        let Some(expr) = node.expression() else {
            return;
        };
        // `import(...)` is an ESTree ImportExpression.
        if expr.kind() == Kind::ImportKeyword {
            return;
        }
        // `wait?.(...)` is a ChainExpression in ESTree.
        if sonar::has_chain_expression_parent(node)
            || !is_testing_library_binding(ctx, expr, "waitForElementToBeRemoved")
        {
            return;
        }

        let arguments = node.arguments();
        if arguments.is_empty() || arguments[0].kind() == Kind::SpreadElement {
            return;
        }
        let first_argument = arguments[0];

        if let Some(direct_query) = get_query(ctx, first_argument) {
            if direct_query.kind == QueryKind::Find {
                report(ctx, direct_query, build_async_query_message());
            }
            return;
        }

        let Some(callback_query) = get_simple_callback_query(ctx, first_argument) else {
            return;
        };

        if callback_query.kind == QueryKind::Get {
            report(ctx, callback_query, build_throwing_query_message());
        } else {
            report(ctx, callback_query, build_async_query_message());
        }
    }
}
