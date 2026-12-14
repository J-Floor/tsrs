//! Port of `SonarJS` rule `unverified-certificate` (S4830) from
//! `internal/rules/unverified_certificate`.

use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};
use crate::sonar_rules::shared as sonar;

const MESSAGE: &str = "Enable server certificate validation on this SSL/TLS connection.";
const SECONDARY_MESSAGE: &str = r#"Set "rejectUnauthorized" to "true"."#;

fn build_message() -> RuleMessage {
    RuleMessage { id: "message".into(), description: MESSAGE.into(), help: String::new() }
}

#[derive(Default)]
pub struct UnverifiedCertificate;

impl Rule for UnverifiedCertificate {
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
        if let Some(callee) = call_expression.expression().map(sonar::unparen) {
            sonar::report_node(ctx, callee, build_message(), &secondary_locations);
        }
    }
}
