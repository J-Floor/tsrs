//! Library sub-rule for `weak-ssl` (S4423),
//! ported from `internal/rules/weak_ssl/rule_lib.go`
//! (`SonarJS` `rules/S4423/rule.lib.ts`).

use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};
use crate::sonar_rules::shared as sonar;

const SECURE_PROTOCOL_ALLOWED_VALUES: &[&str] = &[
    "TLSv1_2_method",
    "TLSv1_2_client_method",
    "TLSv1_2_server_method",
    "TLS_method",
    "TLS_client_method",
    "TLS_server_method",
];

fn build_use_minimum_tls_message(option: &str) -> RuleMessage {
    RuleMessage {
        id: "useMinimumTLS".to_owned(),
        description: format!("Change '{option}' to use at least TLS v1.2."),
        help: String::new(),
    }
}

fn build_use_secure_tls_message(option: &str) -> RuleMessage {
    RuleMessage {
        id: "useSecureTLS".to_owned(),
        description: format!("Change '{option}' to allow only secure TLS versions."),
        help: String::new(),
    }
}

fn get_value_of_property(
    ctx: &mut RuleContext<'_>,
    object_expression: Option<P<Node>>,
    property_name: &str,
) -> Option<P<Node>> {
    let obj = object_expression?;
    let (Some(unsafe_property), _) = sonar::get_property(ctx, obj, property_name) else {
        return None;
    };
    let prop_val = sonar::property_value(unsafe_property)?;
    sonar::get_value_of_expression(ctx, prop_val, &sonar::is_literal, false)
}

fn check_min_max_version(
    ctx: &mut RuleContext<'_>,
    property_name: &str,
    property: Option<P<Node>>,
) {
    if let Some(prop) = property
        && prop.kind() == Kind::StringLiteral
        && matches!(prop.text(), "TLSv1.1" | "TLSv1")
    {
        ctx.report_node(prop, build_use_minimum_tls_message(property_name));
    }
}

fn collect_identifiers_from_binary(
    ctx: &mut RuleContext<'_>,
    node: P<Node>,
    acc: &mut Vec<Option<&'static str>>,
) {
    let node = sonar::unparen(node);
    if sonar::is_estree_binary_expression(node) && !sonar::has_chain_expression_parent(node) {
        let binary = node.as_binary_expression();
        collect_identifiers_from_binary(ctx, binary.left, acc);
        collect_identifiers_from_binary(ctx, binary.right(), acc);
        return;
    }
    if sonar::is_member_expression(node)
        && !sonar::has_chain_expression_parent(node)
        && let Some(obj) = sonar::member_object(node)
        && sonar::get_fully_qualified_name(ctx, obj).as_deref() == Some("constants")
        && let Some(prop) = sonar::member_property(node)
        && sonar::is_identifier(Some(prop), &[])
    {
        acc.push(Some(prop.text()));
        return;
    }
    // If part of the expression is a complex node like a function call, record `None` at index 0.
    if acc.is_empty() {
        acc.push(None);
    } else {
        acc[0] = None;
    }
}

fn is_valid_secure_options(ctx: &mut RuleContext<'_>, options: Option<P<Node>>) -> bool {
    let Some(options) = options else {
        return true;
    };
    let mut flags: Vec<Option<&'static str>> = Vec::new();
    collect_identifiers_from_binary(ctx, options, &mut flags);
    let includes = |name: &str| flags.contains(&Some(name));
    matches!(flags.first(), Some(None))
        || (includes("SSL_OP_NO_TLSv1") && includes("SSL_OP_NO_TLSv1_1"))
}

fn check_ssl_options(ctx: &mut RuleContext<'_>, options_node: Option<P<Node>>) {
    let options = options_node.and_then(|n| {
        sonar::get_value_of_expression(ctx, n, &sonar::is_object_expression, false)
    });
    let min_version = get_value_of_property(ctx, options, "minVersion");
    let max_version = get_value_of_property(ctx, options, "maxVersion");
    check_min_max_version(ctx, "minVersion", min_version);
    check_min_max_version(ctx, "maxVersion", max_version);

    let secure_protocol = get_value_of_property(ctx, options, "secureProtocol");
    if let Some(sp) = secure_protocol
        && !(sp.kind() == Kind::StringLiteral
            && SECURE_PROTOCOL_ALLOWED_VALUES.contains(&sp.text()))
    {
        ctx.report_node(sp, build_use_minimum_tls_message("secureProtocol"));
    }

    let secure_options = options.and_then(|o| sonar::get_property(ctx, o, "secureOptions").0);
    if let Some(so) = secure_options
        && !is_valid_secure_options(ctx, sonar::property_value(so))
    {
        ctx.report_node(so, build_use_secure_tls_message("secureOptions"));
    }
}

fn argument(call_expression: P<Node>, index: usize) -> Option<P<Node>> {
    call_expression.arguments().get(index).copied()
}

#[derive(Default)]
pub struct WeakSslLib;

impl Rule for WeakSslLib {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(listener, Listener::Enter(Kind::CallExpression))
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        if listener != Listener::Enter(Kind::CallExpression) {
            return;
        }
        if node.expression().is_some_and(|e| e.kind() == Kind::ImportKeyword) {
            return;
        }
        let fqn = sonar::get_fully_qualified_name(ctx, node);
        match fqn.as_deref() {
            // https://nodejs.org/api/https.html#https_https_get_options_callback
            Some("https.request") => {
                check_ssl_options(ctx, argument(node, 0));
                check_ssl_options(ctx, argument(node, 1));
            }
            // https://github.com/request/request#tlsssl-protocol
            // https://nodejs.org/api/tls.html#tls_tls_createsecurecontext_options
            Some("request.get" | "tls.createSecureContext") => {
                check_ssl_options(ctx, argument(node, 0));
            }
            // https://nodejs.org/api/tls.html#tls_tls_connect_options_callback
            Some("tls.connect") => {
                check_ssl_options(ctx, argument(node, 0));
                check_ssl_options(ctx, argument(node, 1));
                check_ssl_options(ctx, argument(node, 2));
            }
            _ => {}
        }
    }
}
