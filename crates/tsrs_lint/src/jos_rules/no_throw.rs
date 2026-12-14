//! Port of `J-Floor/tsgolint`'s `internal/rules/no_throw/no_throw.go`.
//!
//! Port of J-OS-oxlint's `eslint-js/no-restricted-syntax` selector `ThrowStatement`.

use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};

const MESSAGE: &str = "Don't throw. Wrap a throwing call with Result.fromThrowable or ResultAsync.fromPromise, return err(...) for an expected failure, or call invariant(...) from @j-os/result for a bug.";

pub struct NoThrow;

impl Rule for NoThrow {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(listener, Listener::Enter(Kind::ThrowStatement))
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, context: &mut RuleContext<'_>) {
        if listener == Listener::Enter(Kind::ThrowStatement) {
            context.report_node(
                node,
                RuleMessage {
                    id: "noThrow".into(),
                    description: MESSAGE.into(),
                    help: String::new(),
                },
            );
        }
    }
}
