//! Port of `SonarJS` rule `no-nested-functions` (S2004) from `internal/rules/no_nested_functions`.

use tsrs_ast::{Kind, Node};
use tsrs_core::P;
use tsrs_core::json::Value;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};
use crate::sonar_rules::shared as sonar;
use crate::sonar_rules::shared::testing::is_test_framework_call;

const DEFAULT_THRESHOLD: i64 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NoNestedFunctionsOptions {
    pub threshold: i64,
}

impl Default for NoNestedFunctionsOptions {
    fn default() -> Self {
        Self { threshold: DEFAULT_THRESHOLD }
    }
}

impl NoNestedFunctionsOptions {
    pub fn from_value(options: &Value) -> Self {
        let mut threshold = DEFAULT_THRESHOLD;
        let obj = match options {
            Value::Array(items) => items.first().and_then(|v| match v {
                Value::Object(map) => Some(map),
                _ => None,
            }),
            Value::Object(map) => Some(map),
            _ => None,
        };
        if let Some(map) = obj {
            match map.get("threshold") {
                Some(&Value::Integer(n)) => threshold = n,
                Some(&Value::Number(n)) if n.is_finite() => threshold = n as i64,
                _ => {}
            }
        }
        Self { threshold }
    }
}

fn is_test_framework_callback(node: P<Node>) -> bool {
    let Some(parent) = sonar::estree_parent(node) else {
        return false;
    };
    if parent.kind() != Kind::CallExpression {
        return false;
    }
    is_test_framework_call(parent)
}

#[derive(Default)]
pub struct NoNestedFunctions {
    options: NoNestedFunctionsOptions,
    nested_stack: Vec<P<Node>>,
}

impl NoNestedFunctions {
    pub fn new(options: &Value) -> Self {
        Self { options: NoNestedFunctionsOptions::from_value(options), nested_stack: Vec::new() }
    }
}

impl Rule for NoNestedFunctions {
    fn initialize(&mut self, _ctx: &mut RuleContext<'_>) {
        self.nested_stack.clear();
    }

    fn listens_to(&self, listener: Listener) -> bool {
        matches!(
            listener,
            Listener::Enter(
                Kind::FunctionDeclaration
                    | Kind::FunctionExpression
                    | Kind::ArrowFunction
                    | Kind::MethodDeclaration
                    | Kind::GetAccessor
                    | Kind::SetAccessor
                    | Kind::Constructor
            ) | Listener::Exit(
                Kind::FunctionDeclaration
                    | Kind::FunctionExpression
                    | Kind::ArrowFunction
                    | Kind::MethodDeclaration
                    | Kind::GetAccessor
                    | Kind::SetAccessor
                    | Kind::Constructor
            )
        )
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        if !sonar::is_function_node(node) {
            return;
        }
        match listener {
            Listener::Enter(_) => {
                if is_test_framework_callback(node) {
                    return;
                }
                self.nested_stack.push(node);
                let max = self.options.threshold;
                if self.nested_stack.len() as i64 == max + 1 {
                    let secondaries = &self.nested_stack[..self.nested_stack.len() - 1];
                    let Some(loc) = sonar::get_main_function_token_location(
                        ctx.source_file,
                        node,
                        sonar::get_parent(node),
                    ) else {
                        return;
                    };
                    let mut secondary_locations = Vec::with_capacity(secondaries.len());
                    for &n in secondaries {
                        if let Some(range) = sonar::get_main_function_token_location(
                            ctx.source_file,
                            n,
                            sonar::get_parent(n),
                        ) {
                            secondary_locations
                                .push(sonar::to_secondary_location_range(range, "Nesting +1"));
                        }
                    }
                    sonar::report_range(
                        ctx,
                        loc,
                        RuleMessage {
                            id: "message".into(),
                            description: format!(
                                "Refactor this code to not nest functions more than {max} levels deep."
                            ),
                            help: String::new(),
                        },
                        &secondary_locations,
                    );
                }
            }
            Listener::Exit(_) if self.nested_stack.last() == Some(&node) => {
                self.nested_stack.pop();
            }
            _ => {}
        }
    }
}
