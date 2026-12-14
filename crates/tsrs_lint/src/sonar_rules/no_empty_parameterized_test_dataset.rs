//! Port of `SonarJS` rule `no-empty-parameterized-test-dataset` (S8998) from
//! `internal/rules/no_empty_parameterized_test_dataset`.

use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext, trim_node_range};
use crate::sonar_rules::shared as sonar;
use crate::sonar_rules::shared::testing;

fn build_empty_dataset_message() -> RuleMessage {
    RuleMessage {
        id: "emptyDataset".into(),
        description: "This parameterized test has no cases, so its body never runs.".into(),
        help: String::new(),
    }
}

#[derive(Default)]
pub struct NoEmptyParameterizedTestDataset {
    active_frameworks: testing::ParameterizedTestFrameworks,
    enabled: bool,
}

impl Rule for NoEmptyParameterizedTestDataset {
    fn initialize(&mut self, ctx: &mut RuleContext<'_>) {
        self.active_frameworks = testing::get_parameterized_test_frameworks(ctx);
        self.enabled = self.active_frameworks.bun
            || self.active_frameworks.jest
            || self.active_frameworks.vitest;
    }

    fn listens_to(&self, listener: Listener) -> bool {
        self.enabled && listener == Listener::Enter(Kind::CallExpression)
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        if listener != Listener::Enter(Kind::CallExpression) {
            return;
        }
        let Some(dataset) = get_dataset(node) else {
            return;
        };
        if !testing::has_supported_parameterized_callback(ctx, node)
            || node.arguments().len() < 2
            || !testing::is_supported_parameterized_declaration(ctx, node, self.active_frameworks)
        {
            return;
        }
        if is_empty_array(Some(dataset)) || is_known_empty_dataset(ctx, dataset) {
            ctx.report_node(dataset, build_empty_dataset_message());
        }
    }
}

fn get_dataset(node: P<Node>) -> Option<P<Node>> {
    let inner = sonar::callee(node)?;
    if inner.kind() != Kind::CallExpression || sonar::has_chain_expression_parent(inner) {
        return None;
    }

    let callee = sonar::callee(inner)?;
    let args = inner.arguments();
    if callee.kind() != Kind::PropertyAccessExpression
        || sonar::has_chain_expression_parent(callee)
        || !sonar::is_identifier(callee.name(), &["each"])
        || args.is_empty()
    {
        return None;
    }

    let dataset = sonar::unparen(args[0]);
    (dataset.kind() != Kind::SpreadElement).then_some(dataset)
}

fn is_empty_array(node: Option<P<Node>>) -> bool {
    let Some(node) = node else {
        return false;
    };
    let unwrapped = sonar::unwrap_typescript_expression(node);
    unwrapped.kind() == Kind::ArrayLiteralExpression
        && unwrapped.as_array_literal_expression().elements.nodes().is_empty()
}

fn start_of(ctx: &RuleContext<'_>, node: P<Node>) -> u32 {
    trim_node_range(ctx.source_file, node).pos
}

fn is_known_empty_dataset(ctx: &mut RuleContext<'_>, dataset: P<Node>) -> bool {
    if !sonar::is_identifier(Some(dataset), &[]) {
        return false;
    }

    let scope_id = sonar::get_scope(ctx, dataset);
    let Some(var_id) = sonar::get_variable_from_scope(ctx, scope_id, dataset.text()) else {
        return false;
    };

    let sm_rc = sonar::get_scope_manager(ctx);
    let sm = sm_rc.borrow();
    let variable = sm.var(var_id);
    let var_variable_scope = sm.scope(variable.scope).variable_scope;
    if var_variable_scope != sm.scope(scope_id).variable_scope {
        return false;
    }

    let dataset_start = start_of(ctx, dataset);
    let mut writes = Vec::new();
    for &ref_id in &variable.references {
        let reference = sm.reference(ref_id);
        let write_start = start_of(ctx, reference.identifier);
        if reference.is_write()
            && (write_start < dataset_start
                || sm.scope(reference.from).variable_scope != var_variable_scope)
        {
            writes.push(ref_id);
        }
    }
    if writes.len() != 1 || !is_empty_array(sm.reference(writes[0]).write_expr) {
        return false;
    }

    has_no_intervening_reference(ctx, &sm, variable, writes[0], dataset)
}

fn has_no_intervening_reference(
    ctx: &RuleContext<'_>,
    sm: &sonar::ScopeManager,
    variable: &sonar::Variable,
    write_id: sonar::ReferenceId,
    dataset: P<Node>,
) -> bool {
    let write = sm.reference(write_id);
    let write_start = start_of(ctx, write.identifier);
    let dataset_start = start_of(ctx, dataset);
    if write_start >= dataset_start {
        return false;
    }

    let var_variable_scope = sm.scope(variable.scope).variable_scope;
    for &ref_id in &variable.references {
        let reference = sm.reference(ref_id);
        let start = start_of(ctx, reference.identifier);
        if ref_id != write_id
            && reference.identifier != dataset
            && (sm.scope(reference.from).variable_scope != var_variable_scope
                || (write_start < start && start < dataset_start))
        {
            return false;
        }
    }
    true
}
