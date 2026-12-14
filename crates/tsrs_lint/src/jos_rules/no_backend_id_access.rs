//! Port of `J-Floor/tsgolint`'s `internal/rules/no_backend_id_access/no_backend_id_access.go`.
//!
//! Port of J-OS-oxlint's `eslint-js/no-restricted-syntax` selector
//! `MemberExpression[property.name='_id']`.

use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use super::shared::estree_shape;
use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};

const MESSAGE: &str = "The design system knows no backend: take an `id` (or a key accessor) from the caller instead of reading `._id`.";

pub struct NoBackendIdAccess;

impl Rule for NoBackendIdAccess {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(
            listener,
            Listener::Enter(Kind::PropertyAccessExpression | Kind::ElementAccessExpression)
        )
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, context: &mut RuleContext<'_>) {
        if matches!(
            listener,
            Listener::Enter(Kind::PropertyAccessExpression | Kind::ElementAccessExpression)
        ) && estree_shape::member_property_name(node) == Some("_id")
        {
            context.report_node(
                node,
                RuleMessage {
                    id: "backendId".into(),
                    description: MESSAGE.into(),
                    help: String::new(),
                },
            );
        }
    }
}
