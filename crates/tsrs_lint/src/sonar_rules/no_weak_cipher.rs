//! Port of `SonarJS` rule `no-weak-cipher` (S5547) from `internal/rules/no_weak_cipher`.

use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};
use crate::sonar_rules::shared as sonar;

const WEAK_CIPHERS: &[&str] = &["bf", "blowfish", "des", "rc2", "rc4"];

fn build_stronger_cipher_message() -> RuleMessage {
    RuleMessage {
        id: "strongerCipher".into(),
        description: "Use a strong cipher algorithm.".into(),
        help: String::new(),
    }
}

#[derive(Default)]
pub struct NoWeakCipher;

impl Rule for NoWeakCipher {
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
        if fqn != "crypto.createCipheriv" {
            return;
        }
        let Some(&first_argument) = node.arguments().first() else {
            return;
        };
        let Some(algorithm) =
            sonar::get_value_of_expression(ctx, first_argument, &sonar::is_literal, false)
        else {
            return;
        };
        if !sonar::is_string_literal(algorithm) {
            return;
        }
        let algorithm_value = algorithm.text().to_lowercase();
        if algorithm_value.is_empty() {
            return;
        }
        if WEAK_CIPHERS.iter().any(|&cipher| algorithm_value.starts_with(cipher)) {
            ctx.report_node(algorithm, build_stronger_cipher_message());
        }
    }
}
