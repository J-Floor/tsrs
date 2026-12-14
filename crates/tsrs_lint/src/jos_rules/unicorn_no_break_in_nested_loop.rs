//! Port of `J-Floor/tsgolint`'s `internal/rules/unicorn_no_break_in_nested_loop/unicorn_no_break_in_nested_loop.go`.
//!
//! Disallow `break` and optionally `continue` in nested loops and switches inside loops.

use tsrs_ast::{Kind, Node};
use tsrs_core::P;
use tsrs_core::json::Value;

use super::shared::unicorn_shared::{ancestors, is_function, is_loop};
use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};

const MESSAGE_ID: &str = "no-break-in-nested-loop";
const SWITCH_CONTINUE_ID: &str = "switch-continue";

pub struct UnicornNoBreakInNestedLoop {
    check_continue: bool,
}

impl UnicornNoBreakInNestedLoop {
    pub fn new(options: &Value) -> Result<Self, String> {
        let mut check_continue = false;
        match options {
            Value::Null => {}
            Value::Object(map) => {
                if let Some(raw) = map.get("checkContinue") {
                    match raw {
                        Value::Null => {}
                        Value::Bool(b) => check_continue = *b,
                        _ => {
                            return Err(
                                "unicorn-no-break-in-nested-loop: checkContinue must be a boolean"
                                    .into(),
                            );
                        }
                    }
                }
            }
            _ => {
                return Err("unicorn-no-break-in-nested-loop: options must be an object".into());
            }
        }
        Ok(Self { check_continue })
    }
}

fn is_control_flow(node: P<Node>) -> bool {
    is_loop(node) || node.kind() == Kind::SwitchStatement
}

// A `break` targets the nearest loop or switch, a `continue` the nearest loop.
fn is_target(node: P<Node>, ancestor: P<Node>) -> bool {
    if node.kind() == Kind::BreakStatement {
        is_control_flow(ancestor)
    } else {
        is_loop(ancestor)
    }
}

// True when a loop encloses the statement's target, or when the target is a loop
// with a switch in between it and the statement.
fn is_nested_control_flow_statement(node: P<Node>) -> bool {
    if node.label().is_some() {
        return false;
    }
    let mut has_inner_control_flow = false;
    let mut has_target = false;
    for ancestor in ancestors(node) {
        if is_function(ancestor) {
            return false;
        }
        if has_target {
            if is_loop(ancestor) {
                return true;
            }
            continue;
        }
        if is_target(node, ancestor) {
            if has_inner_control_flow && is_loop(ancestor) {
                return true;
            }
            has_target = true;
            continue;
        }
        if is_control_flow(ancestor) {
            has_inner_control_flow = true;
        }
    }
    false
}

// The nearest loop or switch is a switch.
fn is_continue_in_switch_inside_loop(node: P<Node>) -> bool {
    if node.kind() != Kind::ContinueStatement {
        return false;
    }
    for ancestor in ancestors(node) {
        if is_loop(ancestor) {
            return false;
        }
        if ancestor.kind() == Kind::SwitchStatement {
            return true;
        }
    }
    false
}

impl Rule for UnicornNoBreakInNestedLoop {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(listener, Listener::Enter(Kind::BreakStatement | Kind::ContinueStatement))
    }

    fn visit(&mut self, _listener: Listener, node: P<Node>, context: &mut RuleContext<'_>) {
        if node.kind() == Kind::ContinueStatement && !self.check_continue {
            return;
        }
        if !is_nested_control_flow_statement(node) {
            return;
        }
        if is_continue_in_switch_inside_loop(node) {
            context.report_node(
                node,
                RuleMessage {
                    id: SWITCH_CONTINUE_ID.into(),
                    description: "An unlabeled `continue` inside a `switch` continues the surrounding loop, not the next `case`. Use a labeled `continue` if that is intentional.".into(),
                    help: String::new(),
                },
            );
            return;
        }
        let keyword = if node.kind() == Kind::BreakStatement { "break" } else { "continue" };
        context.report_node(
            node,
            RuleMessage {
                id: MESSAGE_ID.into(),
                description: format!(
                    "Move this nested loop or switch into a function instead of using `{keyword}` here."
                ),
                help: String::new(),
            },
        );
    }
}
