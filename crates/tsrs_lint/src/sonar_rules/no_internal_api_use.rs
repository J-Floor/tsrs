//! Port of `SonarJS` rule `no-internal-api-use` (S6627) from `internal/rules/no_internal_api_use`.

use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};
use crate::sonar_rules::shared as sonar;

fn build_message() -> RuleMessage {
    RuleMessage {
        id: "default".into(),
        description: "Do not use internal APIs of your dependencies".into(),
        help: String::new(),
    }
}

#[derive(Default)]
pub struct NoInternalApiUse;

impl Rule for NoInternalApiUse {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(listener, Listener::Enter(Kind::CallExpression | Kind::ImportDeclaration))
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        match listener {
            Listener::Enter(Kind::CallExpression) => {
                if sonar::is_require(node)
                    && let Some(&first_arg) = node.arguments().first()
                {
                    let arg = sonar::unparen(first_arg);
                    if sonar::is_string_literal(arg) && arg.text().contains("node_modules") {
                        ctx.report_node(node, build_message());
                    }
                }
            }
            Listener::Enter(Kind::ImportDeclaration) => {
                let module_name = node.as_import_declaration().module_specifier.text();
                if module_name.contains("node_modules") {
                    ctx.report_node(node, build_message());
                }
            }
            _ => {}
        }
    }
}
