// SonarQube JavaScript Plugin
// Copyright (C) SonarSource Sàrl
// mailto:info AT sonarsource DOT com
//
// You can redistribute and/or modify this program under the terms of
// the Sonar Source-Available License Version 1, as published by SonarSource Sàrl.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.
// See the Sonar Source-Available License for more details.
//
// You should have received a copy of the Sonar Source-Available License
// along with this program; if not, see https://sonarsource.com/license/ssal/

//! Port of `SonarJS` rule `hardcoded-secret-signatures` (S6437) from
//! `internal/rules/hardcoded_secret_signatures`.

use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};
use crate::sonar_rules::shared as sonar;
use crate::sonar_rules::shared::secrets;

fn build_message() -> RuleMessage {
    RuleMessage {
        id: "message".into(),
        description: "Revoke and change this password, as it is compromised.".into(),
        help: String::new(),
    }
}

/// Dictionary with fully qualified names of functions and indices of their
/// parameters to analyze for hardcoded credentials.
fn secret_signatures(fqn: &str) -> Option<&'static [usize]> {
    match fqn {
        "cookie-parser"
        | "crypto.X509Certificate.checkPrivateKey"
        | "crypto.createDiffieHellman.setPrivateKey"
        | "crypto.createECDH.setPrivateKey"
        | "crypto.createSecretKey"
        | "crypto.createSign.sign"
        | "crypto.createVerify.verify"
        | "crypto.privateDecrypt"
        | "crypto.privateEncrypt"
        | "jose.SignJWT"
        | "node-jose.JWK.asKey"
        | "superagent.auth" => Some(&[0]),
        "cookie-parser.JSONCookie"
        | "cookie-parser.signedCookies"
        | "cookie-parser.signedCookie"
        | "crypto.createHmac"
        | "jose.jwtVerify"
        | "jsonwebtoken.sign"
        | "jsonwebtoken.verify"
        | "ldapjs.createClient.bind" => Some(&[1]),
        "crypto.sign" | "crypto.verify" => Some(&[2]),
        _ => None,
    }
}

#[derive(Clone, Copy)]
struct SecretObjectSignature {
    arg_index: usize,
    property_name: &'static str,
}

/// Dictionary with fully qualified names of functions, argument index containing
/// the options object, and property name(s) that hold the secret.
fn secret_object_signatures(fqn: &str) -> Option<SecretObjectSignature> {
    match fqn {
        "cookie-session" => Some(SecretObjectSignature { arg_index: 0, property_name: "keys" }),
        "express-session" => Some(SecretObjectSignature { arg_index: 0, property_name: "secret" }),
        "typeorm.createConnection"
        | "mysql.createConnection"
        | "mysql.createPool"
        | "mysql2.createConnection"
        | "mysql2.createPool" => {
            Some(SecretObjectSignature { arg_index: 0, property_name: "password" })
        }
        _ => None,
    }
}

fn is_literal_string_or_template(node: P<Node>) -> bool {
    sonar::is_string_literal(node) || sonar::is_static_template_literal(node)
}

fn resolve_hardcoded_node(ctx: &mut RuleContext<'_>, expr: P<Node>) -> Option<P<Node>> {
    let resolved = sonar::get_unique_write_usage_or_node(ctx, expr, true);
    is_literal_string_or_template(resolved).then_some(resolved)
}

fn is_hardcoded_string(ctx: &mut RuleContext<'_>, expr: P<Node>) -> bool {
    resolve_hardcoded_node(ctx, expr).is_some()
}

fn get_secondary_locations(ctx: &mut RuleContext<'_>, expr: P<Node>) -> Vec<sonar::IssueLocation> {
    if sonar::is_identifier(Some(expr), &[]) {
        let resolved = sonar::get_unique_write_usage_or_node(ctx, expr, true);
        if resolved != expr {
            return vec![sonar::to_secondary_location(
                ctx.source_file,
                resolved,
                "Hardcoded value assigned here",
            )];
        }
    }
    Vec::new()
}

fn get_hardcoded_string_value(ctx: &mut RuleContext<'_>, expr: P<Node>) -> Option<String> {
    let resolved = resolve_hardcoded_node(ctx, expr)?;
    if resolved.kind() == Kind::StringLiteral {
        return Some(resolved.text().to_owned());
    }
    sonar::cook_template_literal(resolved)
}

fn report_issue(ctx: &mut RuleContext<'_>, call_expression: P<Node>, secret_expr: P<Node>) {
    if let Some(value) = get_hardcoded_string_value(ctx, secret_expr)
        && secrets::is_excluded_secret_value(&value)
    {
        return;
    }
    let Some(callee) = sonar::callee(call_expression) else {
        return;
    };
    let secondary = get_secondary_locations(ctx, secret_expr);
    sonar::report_node(ctx, callee, build_message(), &secondary);
}

fn check_secret_argument(ctx: &mut RuleContext<'_>, call_expression: P<Node>, indices: &[usize]) {
    let args = call_expression.arguments();
    for &index in indices {
        let Some(&raw_arg) = args.get(index) else {
            continue;
        };
        let arg = sonar::unparen(raw_arg);
        if arg.kind() != Kind::SpreadElement && is_hardcoded_string(ctx, arg) {
            report_issue(ctx, call_expression, arg);
        }
    }
}

fn check_secret_property(
    ctx: &mut RuleContext<'_>,
    call_expression: P<Node>,
    signature: SecretObjectSignature,
) {
    let args = call_expression.arguments();
    let Some(&raw_arg) = args.get(signature.arg_index) else {
        return;
    };
    let arg = sonar::unparen(raw_arg);
    let Some(object_expr) =
        sonar::get_value_of_expression(ctx, arg, &sonar::is_object_expression, false)
    else {
        return;
    };
    let (Some(secret_property), _) = sonar::get_property(ctx, object_expr, signature.property_name)
    else {
        return;
    };
    let Some(secret_value) = sonar::property_value(secret_property) else {
        return;
    };
    if is_hardcoded_string(ctx, secret_value) {
        report_issue(ctx, call_expression, secret_value);
    } else if sonar::is_array_expression(secret_value) {
        for &raw_element in secret_value.as_array_literal_expression().elements.nodes() {
            let element = sonar::unparen(raw_element);
            if !matches!(element.kind(), Kind::OmittedExpression | Kind::SpreadElement)
                && is_hardcoded_string(ctx, element)
            {
                report_issue(ctx, call_expression, element);
            }
        }
    }
}

#[derive(Default)]
pub struct HardcodedSecretSignatures;

impl Rule for HardcodedSecretSignatures {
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
        if !node.arguments().is_empty()
            && let Some(indices) = secret_signatures(&fqn)
        {
            check_secret_argument(ctx, node, indices);
        }
        if let Some(signature) = secret_object_signatures(&fqn) {
            check_secret_property(ctx, node, signature);
        }
    }
}
