//! Port of `SonarJS` rule `prefer-promise-shorthand` (S4634) from `internal/rules/prefer_promise_shorthand`.

use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use crate::protocol::{RuleMessage, Suggestion};
use crate::rule::{Listener, Rule, RuleContext, replace_node, trim_node_range};
use crate::sonar_rules::shared as sonar;

fn build_promise_action_message(action: &str) -> RuleMessage {
    RuleMessage {
        id: "promiseAction".into(),
        description: format!(r#"Replace this trivial promise with "Promise.{action}"."#),
        help: String::new(),
    }
}

fn build_suggest_promise_action_message(action: &str) -> RuleMessage {
    RuleMessage {
        id: "suggestPromiseAction".into(),
        description: format!(r#"Replace with "Promise.{action}""#),
        help: String::new(),
    }
}

fn get_promise_executor(node: P<Node>) -> Option<P<Node>> {
    let callee = sonar::callee(node)?;
    let args = node.arguments();
    if callee.kind() == Kind::Identifier && callee.text() == "Promise" && args.len() == 1 {
        return Some(sonar::unparen(args[0]));
    }
    None
}

fn get_only_body_expression(node: Option<P<Node>>) -> Option<P<Node>> {
    let node = node?;
    if node.kind() == Kind::Block {
        let statements = node.statements();
        if statements.len() == 1 && statements[0].kind() == Kind::ExpressionStatement {
            return statements[0].expression().map(sonar::unparen);
        }
        return None;
    }
    Some(sonar::unparen(node))
}

fn get_promise_action(
    callee: &str,
    resolve_param: Option<&str>,
    reject_param: Option<&str>,
) -> Option<&'static str> {
    if resolve_param == Some(callee) {
        return Some("resolve");
    }
    if reject_param == Some(callee) {
        return Some("reject");
    }
    None
}

fn get_parameter_name(node: Option<P<Node>>) -> Option<&'static str> {
    let node = node?;
    let param = node.as_parameter_declaration();
    if param.dot_dot_dot_token().is_some() || param.initializer().is_some() {
        return None;
    }
    let name = param.name();
    (name.kind() == Kind::Identifier).then(|| name.text())
}

fn check_executor(new_expr: P<Node>, executor: P<Node>, ctx: &mut RuleContext<'_>) {
    if !sonar::is_function_node(executor) {
        return;
    }
    let params = executor.parameters();
    let resolve_param = get_parameter_name(params.first().copied());
    let reject_param = get_parameter_name(params.get(1).copied());

    let Some(body_expr) = get_only_body_expression(executor.body()) else {
        return;
    };
    if body_expr.kind() != Kind::CallExpression
        || body_expr.expression().is_some_and(|e| e.kind() == Kind::ImportKeyword)
        || sonar::has_chain_expression_parent(body_expr)
    {
        return;
    }
    let Some(callee) = sonar::callee(body_expr) else {
        return;
    };
    let args = body_expr.arguments();
    if callee.kind() == Kind::Identifier
        && let Some(action) = get_promise_action(callee.text(), resolve_param, reject_param)
        && args.len() == 1
        && let Some(report_callee) = sonar::callee(new_expr)
    {
        let arg = sonar::unparen(args[0]);
        let file = ctx.source_file;
        let arg_range = trim_node_range(file, arg);
        let arg_text = file.text()[arg_range.pos as usize..arg_range.end as usize].to_owned();
        ctx.report_node_with_suggestions(
            report_callee,
            build_promise_action_message(action),
            || {
                vec![Suggestion {
                    message: build_suggest_promise_action_message(action),
                    fixes: vec![replace_node(
                        file,
                        new_expr,
                        format!("Promise.{action}({arg_text})"),
                    )],
                }]
            },
        );
    }
}

#[derive(Default)]
pub struct PreferPromiseShorthand;

impl Rule for PreferPromiseShorthand {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(listener, Listener::Enter(Kind::NewExpression))
    }

    fn visit(&mut self, _listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        if let Some(executor) = get_promise_executor(node) {
            check_executor(node, executor, ctx);
        }
    }
}
