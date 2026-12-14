//! Port of `J-Floor/tsgolint`'s `internal/rules/no_cast_to_object/no_cast_to_object.go`.
//!
//! Port of J-OS-oxlint's `eslint-js/no-restricted-syntax` selector
//! `TSAsExpression > TSObjectKeyword`: an `as object` cast, parentheses skipped.

use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};

const MESSAGE: &str = "Don't cast to `object` to silence a prop mismatch. Pass Ark asChild props to the component built for them (Button's `triggerProps`, Tooltip.Anchor) or fix the type.";

pub struct NoCastToObject;

impl Rule for NoCastToObject {
    fn listens_to(&self, listener: Listener) -> bool {
        listener == Listener::Enter(Kind::AsExpression)
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, context: &mut RuleContext<'_>) {
        if listener != Listener::Enter(Kind::AsExpression) {
            return;
        }
        let mut type_node = node.as_as_expression().type_;
        while type_node.kind() == Kind::ParenthesizedType {
            type_node = type_node.as_parenthesized_type_node().type_;
        }
        if type_node.kind() == Kind::ObjectKeyword {
            context.report_node(
                type_node,
                RuleMessage {
                    id: "castToObject".into(),
                    description: MESSAGE.into(),
                    help: String::new(),
                },
            );
        }
    }
}
