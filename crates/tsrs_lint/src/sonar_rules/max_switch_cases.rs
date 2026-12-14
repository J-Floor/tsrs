//! Port of `SonarJS` rule `max-switch-cases` (S1479) from `internal/rules/max_switch_cases`.

use tsrs_ast::{Kind, Node};
use tsrs_core::P;
use tsrs_core::json::Value;

use crate::protocol::{Range, RuleMessage};
use crate::rule::{Listener, Rule, RuleContext, trim_node_range};

const DEFAULT_MAX_SWITCH_CASES: i64 = 30;

fn build_reduce_number_of_non_empty_switch_cases_message(
    num_switch_cases: usize,
    max_switch_cases: i64,
) -> RuleMessage {
    RuleMessage {
        id: "reduceNumberOfNonEmptySwitchCases".into(),
        description: format!(
            "Reduce the number of non-empty switch cases from {num_switch_cases} to at most {max_switch_cases}."
        ),
        help: String::new(),
    }
}

pub struct MaxSwitchCases {
    maximum: i64,
}

impl MaxSwitchCases {
    pub fn new(options: &Value) -> Self {
        let mut maximum = DEFAULT_MAX_SWITCH_CASES;
        let target = match options {
            Value::Array(items) => items.first(),
            other => Some(other),
        };
        if let Some(val) = target {
            match val {
                Value::Integer(n) => maximum = *n,
                #[expect(clippy::cast_possible_truncation, reason = "JSON integer threshold")]
                Value::Number(n) => maximum = *n as i64,
                Value::Object(map) => match map.get("maximum") {
                    Some(Value::Integer(n)) => maximum = *n,
                    #[expect(clippy::cast_possible_truncation, reason = "JSON integer threshold")]
                    Some(Value::Number(n)) => maximum = *n as i64,
                    _ => {}
                },
                _ => {}
            }
        }
        Self { maximum }
    }
}

impl Rule for MaxSwitchCases {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(listener, Listener::Enter(Kind::SwitchStatement))
    }

    fn visit(&mut self, _listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        let mut non_empty_cases = 0usize;
        for &switch_case in node.as_switch_statement().case_block.as_case_block().clauses.nodes()
        {
            if switch_case.kind() == Kind::CaseClause && !switch_case.statements().is_empty() {
                non_empty_cases += 1;
            }
        }
        #[expect(clippy::cast_possible_wrap, reason = "case count is small")]
        if (non_empty_cases as i64) > self.maximum {
            let start = trim_node_range(ctx.source_file, node).pos;
            ctx.report_range(
                Range { pos: start, end: start + 6 },
                build_reduce_number_of_non_empty_switch_cases_message(
                    non_empty_cases,
                    self.maximum,
                ),
            );
        }
    }
}
