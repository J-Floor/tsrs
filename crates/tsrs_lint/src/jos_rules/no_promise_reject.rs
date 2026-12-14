//! Port of `J-Floor/tsgolint`'s `internal/rules/no_promise_reject/no_promise_reject.go`.
//!
//! Port of J-OS-oxlint's `eslint-js/no-restricted-syntax` selector
//! `CallExpression[callee.object.name='Promise'][callee.property.name='reject']`.

use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use super::shared::estree_shape;
use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};

const MESSAGE: &str = "Don't reject. Wrap a throwing call with Result.fromThrowable or ResultAsync.fromPromise, return err(...) for an expected failure, or call invariant(...) from @j-os/result for a bug.";

pub struct NoPromiseReject;

impl Rule for NoPromiseReject {
    fn listens_to(&self, listener: Listener) -> bool {
        listener == Listener::Enter(Kind::CallExpression)
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, context: &mut RuleContext<'_>) {
        if listener != Listener::Enter(Kind::CallExpression) {
            return;
        }
        let callee = estree_shape::unparen(node.as_call_expression().expression);
        if !estree_shape::is_identifier_named(estree_shape::member_object(callee), "Promise") {
            return;
        }
        if estree_shape::member_property_name(callee) == Some("reject") {
            context.report_node(
                node,
                RuleMessage {
                    id: "noPromiseReject".into(),
                    description: MESSAGE.into(),
                    help: String::new(),
                },
            );
        }
    }
}
