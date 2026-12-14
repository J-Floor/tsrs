//! Port of `SonarJS` rule `unverified-hostname` (S5527) from
//! `internal/rules/unverified_hostname`.

use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};
use crate::sonar_rules::shared as sonar;

const MESSAGE: &str = "Enable server hostname verification on this SSL/TLS connection.";
const SECONDARY_MESSAGE: &str = r#"Set "rejectUnauthorized" to "true"."#;

fn build_message() -> RuleMessage {
    RuleMessage { id: "message".into(), description: MESSAGE.into(), help: String::new() }
}

fn is_function_expression(node: P<Node>) -> bool {
    matches!(
        node.kind(),
        Kind::FunctionExpression | Kind::MethodDeclaration | Kind::GetAccessor | Kind::SetAccessor
    )
}

fn is_arrow_function_expression(node: P<Node>) -> bool {
    node.kind() == Kind::ArrowFunction
}

fn get_return_statements(root: P<Node>) -> Vec<P<Node>> {
    fn visit(node: P<Node>, return_statements: &mut Vec<P<Node>>) {
        match node.kind() {
            Kind::ReturnStatement => return_statements.push(node),
            Kind::FunctionDeclaration
            | Kind::FunctionExpression
            | Kind::ArrowFunction
            | Kind::MethodDeclaration
            | Kind::GetAccessor
            | Kind::SetAccessor
            | Kind::Constructor => return,
            _ => {}
        }
        for child in sonar::children_of(node) {
            visit(child, return_statements);
        }
    }
    let mut return_statements = Vec::new();
    visit(root, &mut return_statements);
    return_statements
}

#[derive(Default)]
pub struct UnverifiedHostname;

impl Rule for UnverifiedHostname {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(listener, Listener::Enter(Kind::CallExpression))
    }

    fn visit(&mut self, _listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        if node.expression().is_some_and(|e| e.kind() == Kind::ImportKeyword) {
            return;
        }
        let Some(fqn) = sonar::get_fully_qualified_name(ctx, node) else {
            return;
        };
        match fqn.as_str() {
            "https.request" | "request.get" => check_sensitive_argument(ctx, node, 0),
            "tls.connect" => check_sensitive_argument(ctx, node, 2),
            _ => {}
        }
    }
}

fn should_report_on_check_server_identity_callback(
    ctx: &mut RuleContext<'_>,
    check_server_identity_property: P<Node>,
) -> bool {
    let Some(value) = sonar::property_value(check_server_identity_property) else {
        return false;
    };
    let base_function = sonar::get_value_of_expression(ctx, value, &is_function_expression, false)
        .or_else(|| {
            sonar::get_value_of_expression(ctx, value, &is_arrow_function_expression, false)
        });
    if let Some(base_function) = base_function
        && let Some(body) = base_function.body()
        && body.kind() == Kind::Block
    {
        for ret in get_return_statements(body) {
            let Some(argument) = ret.expression() else {
                continue;
            };
            let literal = sonar::get_value_of_expression(ctx, argument, &sonar::is_literal, false);
            if literal.is_none_or(|lit| lit.kind() != Kind::TrueKeyword) {
                return false;
            }
        }
        return true;
    }
    false
}

fn check_sensitive_argument(
    ctx: &mut RuleContext<'_>,
    call_expression: P<Node>,
    sensitive_argument_index: usize,
) {
    let arguments = call_expression.arguments();
    let Some(&sensitive_argument) = arguments.get(sensitive_argument_index) else {
        return;
    };
    let mut secondary_locations = Vec::new();
    let mut should_report = false;
    let Some(argument_value) = sonar::get_value_of_expression(
        ctx,
        sensitive_argument,
        &|n| n.kind() == Kind::ObjectLiteralExpression,
        false,
    ) else {
        return;
    };
    if sonar::unparen(sensitive_argument) != argument_value {
        secondary_locations.push(sonar::to_secondary_location(ctx.source_file, argument_value, ""));
    }
    if let Some(unsafe_config) = sonar::get_property_with_value(
        ctx,
        argument_value,
        "rejectUnauthorized",
        sonar::LiteralPropertyValue::Bool(false),
    ) {
        secondary_locations.push(sonar::to_secondary_location(
            ctx.source_file,
            unsafe_config,
            SECONDARY_MESSAGE,
        ));
        should_report = true;
    }
    let (check_server_identity_property, _) =
        sonar::get_property(ctx, argument_value, "checkServerIdentity");
    if let Some(prop) = check_server_identity_property
        && should_report_on_check_server_identity_callback(ctx, prop)
    {
        secondary_locations.push(sonar::to_secondary_location(ctx.source_file, prop, ""));
        should_report = true;
    }
    if should_report
        && let Some(callee) = call_expression.expression().map(sonar::unparen)
    {
        sonar::report_node(ctx, callee, build_message(), &secondary_locations);
    }
}
