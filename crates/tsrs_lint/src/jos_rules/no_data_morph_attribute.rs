//! Port of `J-Floor/tsgolint`'s `internal/rules/no_data_morph_attribute/no_data_morph_attribute.go`.
//!
//! Port of J-OS-oxlint's `eslint-js/no-restricted-syntax` selector
//! `JSXAttribute[name.name=/^data-morph-/]`.

use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};

const MESSAGE: &str = "Don't write data-morph-* attributes. Use morphId on Card.Root, List.Item or <Morph>, morphPart for a field and morphTitle for a title.";

pub struct NoDataMorphAttribute;

impl Rule for NoDataMorphAttribute {
    fn listens_to(&self, listener: Listener) -> bool {
        listener == Listener::Enter(Kind::JsxAttribute)
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, context: &mut RuleContext<'_>) {
        if listener != Listener::Enter(Kind::JsxAttribute) {
            return;
        }
        let name = node.as_jsx_attribute().name();
        if name.kind() == Kind::Identifier && name.text().starts_with("data-morph-") {
            context.report_node(
                node,
                RuleMessage {
                    id: "dataMorph".into(),
                    description: MESSAGE.into(),
                    help: String::new(),
                },
            );
        }
    }
}
