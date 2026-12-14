//! Port of `SonarJS` rule `encryption-secure-mode` (S5542) from `internal/rules/encryption_secure_mode`.

use std::sync::OnceLock;

use regex::Regex;
use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};
use crate::sonar_rules::shared as sonar;

const ALIASES: &[&str] = &[
    "AES128",
    "AES192",
    "AES256",
    "BF",
    "blowfish",
    "CAMELLIA128",
    "CAMELLIA192",
    "CAMELLIA256",
    "CAST",
    "DES",
    "DES-EDE",
    "DES-EDE3",
    "DES3",
    "DESX",
    "RC2",
    "RC2-40",
    "RC2-64",
    "RC2-128",
    "SEED",
];

fn build_message() -> RuleMessage {
    RuleMessage {
        id: "useSecureMode".into(),
        description: "Use a secure mode and padding scheme.".into(),
        help: String::new(),
    }
}

/// Rewrites a literal so that it matches case-insensitively for ASCII letters only,
/// matching JS `/i` without the `u` flag.
fn ascii_case_insensitive(literal: &str) -> String {
    let mut out = String::with_capacity(literal.len() * 4);
    for ch in literal.chars() {
        if ch.is_ascii_lowercase() {
            out.push('[');
            out.push(ch.to_ascii_uppercase());
            out.push(ch);
            out.push(']');
        } else if ch.is_ascii_uppercase() {
            out.push('[');
            out.push(ch);
            out.push(ch.to_ascii_lowercase());
            out.push(']');
        } else {
            let mut buf = [0u8; 4];
            out.push_str(&regex::escape(ch.encode_utf8(&mut buf)));
        }
    }
    out
}

fn patterns() -> &'static [Regex] {
    static PATTERNS: OnceLock<Vec<Regex>> = OnceLock::new();
    PATTERNS.get_or_init(|| {
        let mut result = Vec::with_capacity(2 + ALIASES.len());
        result.push(Regex::new(&ascii_case_insensitive("CBC")).expect("valid CBC regex"));
        result.push(Regex::new(&ascii_case_insensitive("ECB")).expect("valid ECB regex"));
        for &alias in ALIASES {
            let pattern = format!("^{}$", ascii_case_insensitive(alias));
            result.push(Regex::new(&pattern).expect("valid cipher alias regex"));
        }
        result
    })
}

#[derive(Default)]
pub struct EncryptionSecureMode;

impl Rule for EncryptionSecureMode {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(listener, Listener::Enter(Kind::CallExpression))
    }

    fn visit(&mut self, _listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        // `import(...)` is an ESTree ImportExpression, not a CallExpression.
        if node.expression().is_some_and(|e| e.kind() == Kind::ImportKeyword) {
            return;
        }
        let Some(fqn) = sonar::get_fully_qualified_name(ctx, node) else {
            return;
        };
        if fqn != "crypto.createCipheriv" {
            return;
        }
        let Some(&sensitive_argument) = node.arguments().first() else {
            return;
        };
        let Some(sensitive_argument_value) =
            sonar::get_value_of_expression(ctx, sensitive_argument, &sonar::is_literal, false)
        else {
            return;
        };
        if !sonar::is_string_literal(sensitive_argument_value) {
            return;
        }
        let value = sensitive_argument_value.text();
        if patterns().iter().any(|pattern| pattern.is_match(value)) {
            ctx.report_node(sonar::unparen(sensitive_argument), build_message());
        }
    }
}
