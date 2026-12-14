//! Port of `SonarJS` rule `no-async-constructor` (S7059) from `internal/rules/no_async_constructor`.

use rustc_hash::FxHashSet;
use tsrs_ast::{self as ast, Kind, Node};
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};
use crate::sonar_rules::shared as sonar;

fn build_no_async_constructor_message() -> RuleMessage {
    RuleMessage {
        id: "noAsyncConstructor".into(),
        description: "Refactor this asynchronous operation outside of the constructor.".into(),
        help: String::new(),
    }
}

fn is_estree_statement(node: P<Node>) -> bool {
    match node.kind() {
        Kind::ExpressionStatement
        | Kind::EmptyStatement
        | Kind::DebuggerStatement
        | Kind::WithStatement
        | Kind::ReturnStatement
        | Kind::LabeledStatement
        | Kind::BreakStatement
        | Kind::ContinueStatement
        | Kind::IfStatement
        | Kind::SwitchStatement
        | Kind::ThrowStatement
        | Kind::TryStatement
        | Kind::WhileStatement
        | Kind::DoStatement
        | Kind::ForStatement
        | Kind::ForInStatement
        | Kind::ForOfStatement => true,
        Kind::Block => {
            node.parent().is_none_or(|p| p.kind() != Kind::ClassStaticBlockDeclaration)
        }
        _ => false,
    }
}

fn is_function_ancestor(ancestor: P<Node>, child: P<Node>) -> bool {
    if !sonar::is_function_node(ancestor) {
        return false;
    }
    if matches!(
        ancestor.kind(),
        Kind::MethodDeclaration | Kind::GetAccessor | Kind::SetAccessor | Kind::Constructor
    ) {
        return ancestor.name() != Some(child)
            && !ast::is_decorator(child)
            && !ast::is_modifier(child);
    }
    true
}

fn async_statement_inside_constructor(node: P<Node>) -> Option<P<Node>> {
    let mut ancestors = Vec::new();
    let mut children = Vec::new();
    let mut child = node;
    let mut ancestor = node.parent();
    while let Some(anc) = ancestor {
        ancestors.push(anc);
        children.push(child);
        child = anc;
        ancestor = anc.parent();
    }
    let mut class_constructor: Option<P<Node>> = None;
    let mut statement: Option<P<Node>> = None;
    for (&anc, &ch) in ancestors.iter().rev().zip(children.iter().rev()) {
        if anc.kind() == Kind::Constructor {
            class_constructor = Some(anc);
        }
        if class_constructor.is_some() && is_estree_statement(anc) {
            statement = Some(anc);
        }
        if class_constructor.is_some() && statement.is_some() && is_function_ancestor(anc, ch) {
            statement = None;
            class_constructor = None;
        }
    }
    statement
}

fn is_default_library_symbol(ctx: &mut RuleContext<'_>, node: P<Node>) -> bool {
    let Some(symbol) = ctx.checker.get_symbol_at_location_exported(node) else {
        return false;
    };
    let decls = symbol.declarations();
    if decls.is_empty() {
        return false;
    }
    for &declaration in decls {
        let Some(source_file) = ast::get_source_file_of_node(declaration) else {
            return false;
        };
        if !ctx.program.is_source_file_default_library(source_file.path()) {
            return false;
        }
    }
    true
}

fn is_resolved_promise_sentinel(
    ctx: &mut RuleContext<'_>,
    node: P<Node>,
    statement: P<Node>,
) -> bool {
    if statement.kind() != Kind::ExpressionStatement {
        return false;
    }
    let Some(expr) = statement.expression() else {
        return false;
    };
    let assignment = sonar::unparen(expr);
    if assignment.kind() != Kind::BinaryExpression
        || assignment.as_binary_expression().operator_token.kind() != Kind::EqualsToken
    {
        return false;
    }
    let binary = assignment.as_binary_expression();
    let left = sonar::unparen(binary.left);
    if sonar::unwrap_typescript_expression(binary.right()) != node
        || !sonar::is_member_expression(left)
        || sonar::member_object(left).is_none_or(|o| o.kind() != Kind::ThisKeyword)
    {
        return false;
    }
    let Some(property) = sonar::member_property(left) else {
        return false;
    };
    if sonar::is_computed_member(left) {
        if !sonar::is_literal(property) {
            return false;
        }
    } else if !matches!(property.kind(), Kind::Identifier | Kind::PrivateIdentifier) {
        return false;
    }
    if ast::is_optional_chain(node) {
        return false;
    }
    if !node.arguments().is_empty() || !sonar::is_static_method_call(node, "Promise", "resolve") {
        return false;
    }
    let Some(c) = sonar::callee(node) else {
        return false;
    };
    let (Some(obj), Some(prop)) = (sonar::member_object(c), sonar::member_property(c)) else {
        return false;
    };
    is_default_library_symbol(ctx, obj) && is_default_library_symbol(ctx, prop)
}

#[derive(Default)]
pub struct NoAsyncConstructor {
    flagged_statements: FxHashSet<P<Node>>,
}

impl Rule for NoAsyncConstructor {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(listener, Listener::Enter(Kind::CallExpression))
    }

    fn visit(&mut self, _listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        if !sonar::is_required_parser_services(ctx) {
            return;
        }
        if node.expression().is_some_and(|e| e.kind() == Kind::ImportKeyword) {
            return;
        }
        if !sonar::is_thenable(ctx, node) {
            return;
        }
        let Some(statement) = async_statement_inside_constructor(node) else {
            return;
        };
        if self.flagged_statements.contains(&statement)
            || is_resolved_promise_sentinel(ctx, node, statement)
        {
            return;
        }
        self.flagged_statements.insert(statement);
        ctx.report_node(statement, build_no_async_constructor_message());
    }
}
