//! Port of `SonarJS` rule `no-table-as-layout` (S5257) from `internal/rules/no_table_as_layout`.

use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};
use crate::sonar_rules::shared::jsx;

pub struct NoTableAsLayout;

impl Rule for NoTableAsLayout {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(
            listener,
            Listener::Enter(Kind::JsxOpeningElement | Kind::JsxSelfClosingElement)
        )
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        if !matches!(
            listener,
            Listener::Enter(Kind::JsxOpeningElement | Kind::JsxSelfClosingElement)
        ) {
            return;
        }
        if jsx::is_presentation_table(node) {
            ctx.report_node(
                node,
                RuleMessage {
                    id: "noLayoutTable".into(),
                    description: "Replace this layout table with a CSS layout.".into(),
                    help: String::new(),
                },
            );
        }
    }
}
