//! Port of `J-Floor/tsgolint`'s `internal/rules/no_client_transactions/no_client_transactions.go`.
//!
//! Reports `Promise.all` / `Promise.allSettled` calls in view files that fire multiple writes at
//! once.

use rustc_hash::FxHashSet;
use tsrs_ast::{self as ast, Kind, Node};
use tsrs_core::P;
use tsrs_core::json::Value;

use super::shared::thin_view_scope::Scope;
use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};

const MESSAGE: &str = "Several writes fired together can half-succeed. Add one batch mutation that validates every item, then writes them all.";

pub struct NoClientTransactions {
    scope: Scope,
    view_files: Vec<String>,
    writes: FxHashSet<String>,
    skip: bool,
}

impl NoClientTransactions {
    pub fn new(options: &Value) -> Result<Self, String> {
        let Value::Object(map) = options else {
            return Err("no-client-transactions: root is required".into());
        };
        let root = match map.get("root") {
            Some(Value::String(s)) if !s.is_empty() => s.as_str(),
            _ => return Err("no-client-transactions: root is required".into()),
        };
        let view_files = parse_non_empty_string_array(
            map.get("viewFiles"),
            "no-client-transactions: viewFiles needs at least one glob",
        )?;
        let mutation_callees = parse_non_empty_string_array(
            map.get("mutationCallees"),
            "no-client-transactions: mutationCallees needs at least one name",
        )?;
        let scope = Scope::new(root)?;
        let writes: FxHashSet<String> = mutation_callees.into_iter().collect();
        Ok(Self { scope, view_files, writes, skip: false })
    }
}

fn parse_non_empty_string_array(
    value: Option<&Value>,
    err_msg: &str,
) -> Result<Vec<String>, String> {
    let Some(Value::Array(items)) = value else {
        return Err(err_msg.into());
    };
    if items.is_empty() {
        return Err(err_msg.into());
    }
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let Value::String(s) = item else {
            return Err(err_msg.into());
        };
        out.push(s.clone());
    }
    Ok(out)
}

impl Rule for NoClientTransactions {
    fn initialize(&mut self, context: &mut RuleContext<'_>) {
        self.skip = !self.scope.matches(context.source_file.file_name(), &self.view_files);
    }

    fn listens_to(&self, listener: Listener) -> bool {
        !self.skip && listener == Listener::Enter(Kind::CallExpression)
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, context: &mut RuleContext<'_>) {
        if self.skip || listener != Listener::Enter(Kind::CallExpression) {
            return;
        }
        if is_promise_batch(node) && starts_writes(first_argument(node), &self.writes) {
            context.report_node(
                node,
                RuleMessage {
                    id: "addBatchMutation".into(),
                    description: MESSAGE.into(),
                    help: String::new(),
                },
            );
        }
    }
}

fn unparen(mut node: P<Node>) -> P<Node> {
    while node.kind() == Kind::ParenthesizedExpression {
        node = node.as_parenthesized_expression().expression();
    }
    node
}

fn first_argument(call: P<Node>) -> Option<P<Node>> {
    call.as_call_expression().arguments.nodes().first().copied()
}

fn member_name(node: P<Node>) -> &'static str {
    let node = unparen(node);
    if node.kind() != Kind::PropertyAccessExpression {
        return "";
    }
    node.as_property_access_expression().name().text()
}

fn callee_name(callee: P<Node>) -> &'static str {
    let callee = unparen(callee);
    if callee.kind() == Kind::Identifier {
        return callee.text();
    }
    member_name(callee)
}

fn is_write_call(node: P<Node>, writes: &FxHashSet<String>) -> bool {
    if node.kind() != Kind::CallExpression {
        return false;
    }
    let name = callee_name(node.as_call_expression().expression);
    !name.is_empty() && writes.contains(name)
}

fn contains_write(node: P<Node>, writes: &FxHashSet<String>) -> bool {
    if is_write_call(node, writes) {
        return true;
    }
    let mut found = false;
    node.for_each_child(&mut |child| {
        found = contains_write(child, writes);
        found
    });
    found
}

fn is_promise_batch(node: P<Node>) -> bool {
    let callee = unparen(node.as_call_expression().expression);
    if callee.kind() != Kind::PropertyAccessExpression {
        return false;
    }
    let access = callee.as_property_access_expression();
    let object = unparen(access.expression);
    if object.kind() != Kind::Identifier || object.text() != "Promise" {
        return false;
    }
    matches!(access.name().text(), "all" | "allSettled")
}

fn is_map_call(node: P<Node>) -> bool {
    if node.kind() != Kind::CallExpression {
        return false;
    }
    matches!(member_name(node.as_call_expression().expression), "map" | "flatMap")
}

fn starts_writes(argument: Option<P<Node>>, writes: &FxHashSet<String>) -> bool {
    let Some(argument) = argument else {
        return false;
    };
    let argument = unparen(argument);
    if argument.kind() == Kind::ArrayLiteralExpression {
        for &element in argument.as_array_literal_expression().elements.nodes() {
            if element.kind() != Kind::OmittedExpression && contains_write(element, writes) {
                return true;
            }
        }
        return false;
    }
    if ast::is_optional_chain(argument) || !is_map_call(argument) {
        return false;
    }
    first_argument(argument).is_some_and(|callback| contains_write(callback, writes))
}
