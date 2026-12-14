//! Network-protocol library sub-rule for `no-clear-text-protocols` (S5332),
//! ported from `internal/rules/no_clear_text_protocols/no_clear_text_protocols_lib.go`
//! (`SonarJS` `rules/S5332/rule.lib.ts`).

use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext, trim_node_range};
use crate::sonar_rules::shared::{self as sonar, aws};

use super::exclusions::{
    cleartext_protocols, is_safe_without_tls, js_lower, strip_java_whitespace,
};

fn cleartext_protocol_alternative(protocol: &str) -> &'static str {
    match protocol {
        "http" | "gopher" => "https",
        "ftp" => "sftp, scp or ftps",
        "ws" => "wss",
        "telnet" => "ssh",
        "tftp" => "sftp",
        "smtp" => "smtps",
        "ldap" => "ldaps",
        "imap" => "imaps",
        "pop3" => "pop3s",
        "amqp" => "amqps",
        "mqtt" => "mqtts",
        "sip" => "sips",
        "rtmp" => "rtmps",
        "irc" => "ircs",
        "nntp" => "nntps",
        "stomp" => "stomps",
        _ => "",
    }
}

fn insecure_protocol_message(protocol: &str) -> RuleMessage {
    let alternative = cleartext_protocol_alternative(protocol);
    RuleMessage {
        id: "insecureProtocol".to_owned(),
        description: format!(
            "Using {protocol} protocol is insecure. Use {alternative} instead."
        ),
        help: String::new(),
    }
}

fn is_new_expression(node: P<Node>) -> bool {
    node.kind() == Kind::NewExpression
}

/// `ESTree` `Literal.raw`: the trimmed source text of `node`.
fn raw_of(ctx: &RuleContext<'_>, node: P<Node>) -> &'static str {
    let range = trim_node_range(ctx.source_file, node);
    &ctx.source_file.text()[range.pos as usize..range.end as usize]
}

/// `node.type === 'Literal' && node.raw === raw`.
fn is_literal_with_raw(ctx: &RuleContext<'_>, node: Option<P<Node>>, raw: &str) -> bool {
    node.is_some_and(|n| sonar::is_literal(n) && raw_of(ctx, n) == raw)
}

/// `getProperty(...)` where TS `null` and `undefined` are both treated as absent.
fn get_property_or_none(
    ctx: &mut RuleContext<'_>,
    expr: Option<P<Node>>,
    key: &str,
) -> Option<P<Node>> {
    let expr = expr?;
    sonar::get_property(ctx, expr, key).0
}

/// First argument of a call expression (unparenthesised).
fn first_argument(call_expression: P<Node>) -> Option<P<Node>> {
    call_expression.arguments().first().copied().map(sonar::unparen)
}

fn uses_ses_communication(ctx: &mut RuleContext<'_>, ses_property: P<Node>) -> bool {
    let Some(ses_prop_value) = sonar::property_value(ses_property) else {
        return false;
    };
    let Some(configuration) =
        sonar::get_value_of_expression(ctx, ses_prop_value, &sonar::is_object_expression, false)
    else {
        return false;
    };

    let ses_value =
        get_property_or_none(ctx, Some(configuration), "ses").and_then(sonar::property_value);
    let Some(ses) =
        ses_value.and_then(|v| sonar::get_value_of_expression(ctx, v, &is_new_expression, false))
    else {
        return false;
    };
    if sonar::get_fully_qualified_name(ctx, ses)
        .is_none_or(|fqn| aws::normalize_fqn(&fqn) != "@aws_sdk.client_ses.SES")
    {
        return false;
    }

    let Some(aws_property) = get_property_or_none(ctx, Some(configuration), "aws") else {
        return false;
    };
    let Some(aws_prop_value) = sonar::property_value(aws_property) else {
        return false;
    };
    sonar::get_fully_qualified_name(ctx, aws_prop_value)
        .is_some_and(|fqn| aws::normalize_fqn(&fqn) == "@aws_sdk.client_ses")
}

fn check_nodemailer(ctx: &mut RuleContext<'_>, call_expression: P<Node>) {
    let Some(first_arg) = first_argument(call_expression) else {
        return;
    };

    let first_arg_value =
        sonar::get_value_of_expression(ctx, first_arg, &sonar::is_object_expression, false);

    if let Some(ses) = get_property_or_none(ctx, first_arg_value, "SES")
        && uses_ses_communication(ctx, ses)
    {
        return;
    }

    if let Some(secure) = get_property_or_none(ctx, first_arg_value, "secure")
        && !is_literal_with_raw(ctx, sonar::property_value(secure), "false")
    {
        return;
    }

    if let Some(require_tls) = get_property_or_none(ctx, first_arg_value, "requireTLS")
        && !is_literal_with_raw(ctx, sonar::property_value(require_tls), "false")
    {
        return;
    }

    if let Some(port) = get_property_or_none(ctx, first_arg_value, "port") {
        let port_value = sonar::property_value(port);
        if port_value.is_none_or(|v| !sonar::is_literal(v) || raw_of(ctx, v) == "465") {
            return;
        }
    }

    if let Some(callee) = sonar::callee(call_expression) {
        ctx.report_node(callee, insecure_protocol_message("http"));
    }
}

fn check_call_to_ftp(ctx: &mut RuleContext<'_>, call_expression: P<Node>) {
    let Some(callee) = sonar::callee(call_expression) else {
        return;
    };
    if sonar::is_member_expression(callee)
        && !sonar::has_chain_expression_parent(callee)
        && sonar::is_identifier(sonar::member_property(callee), &["connect"])
        && let Some(member_obj) = sonar::member_object(callee)
        && let Some(new_expression) =
            sonar::get_value_of_expression(ctx, member_obj, &is_new_expression, false)
        && let Some(new_callee) = sonar::callee(new_expression)
        && sonar::get_fully_qualified_name(ctx, new_callee).as_deref() == Some("ftp")
    {
        let Some(first_arg) = first_argument(call_expression) else {
            return;
        };
        let first_arg_value =
            sonar::get_value_of_expression(ctx, first_arg, &sonar::is_object_expression, false);
        if let Some(secure) = get_property_or_none(ctx, first_arg_value, "secure")
            && is_literal_with_raw(ctx, sonar::property_value(secure), "false")
        {
            ctx.report_node(callee, insecure_protocol_message("ftp"));
        }
    }
}

fn check_call_to_require(ctx: &mut RuleContext<'_>, call_expression: P<Node>) {
    let Some(callee) = sonar::callee(call_expression) else {
        return;
    };
    if sonar::is_identifier(Some(callee), &["require"])
        && let Some(first_arg) = first_argument(call_expression)
        && first_arg.kind() == Kind::StringLiteral
        && first_arg.text() == "telnet-client"
    {
        ctx.report_node(first_arg, insecure_protocol_message("telnet"));
    }
}

fn is_exception_url(value: &str, node: P<Node>) -> bool {
    let normalized = js_lower(strip_java_whitespace(value));
    for protocol in cleartext_protocols() {
        if protocol.as_str() == normalized {
            let parent = sonar::get_parent(node);
            return !parent.is_some_and(|p| {
                sonar::is_estree_binary_expression(p)
                    && p.as_binary_expression().operator_token.kind() == Kind::PlusToken
            });
        }
    }
    is_safe_without_tls(value)
}

#[derive(Default)]
pub struct NoClearTextProtocolsLib;

impl Rule for NoClearTextProtocolsLib {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(
            listener,
            Listener::Enter(
                Kind::StringLiteral | Kind::CallExpression | Kind::ImportDeclaration
            )
        )
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        match listener {
            Listener::Enter(Kind::StringLiteral) => {
                let text = node.text();
                let value = js_lower(strip_java_whitespace(text));
                let insecure = cleartext_protocols()
                    .iter()
                    .find(|protocol| value.starts_with(protocol.as_str()))
                    .map(String::as_str);
                if let Some(insecure) = insecure
                    && !is_exception_url(text, node)
                    && let Some(colon) = insecure.find(':')
                {
                    let protocol = &insecure[..colon];
                    ctx.report_node(node, insecure_protocol_message(protocol));
                }
            }
            Listener::Enter(Kind::CallExpression) => {
                if node.expression().is_some_and(|e| e.kind() == Kind::ImportKeyword) {
                    return;
                }
                if sonar::get_fully_qualified_name(ctx, node).as_deref()
                    == Some("nodemailer.createTransport")
                {
                    check_nodemailer(ctx, node);
                }
                check_call_to_ftp(ctx, node);
                check_call_to_require(ctx, node);
            }
            Listener::Enter(Kind::ImportDeclaration) => {
                let source = node.as_import_declaration().module_specifier;
                if source.kind() == Kind::StringLiteral && source.text() == "telnet-client" {
                    ctx.report_node(source, insecure_protocol_message("telnet"));
                }
            }
            _ => {}
        }
    }
}
