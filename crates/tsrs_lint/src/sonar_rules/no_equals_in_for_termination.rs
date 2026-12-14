//! Port of `SonarJS` rule `no-equals-in-for-termination` (S888) from `internal/rules/no_equals_in_for_termination`.

use tsrs_ast::{ForStatement, Kind, Node};
use tsrs_core::{P, jsnum};

use crate::protocol::{Range, RuleMessage};
use crate::rule::{Listener, Rule, RuleContext, trim_node_range};
use crate::sonar_rules::shared as sonar;

fn build_replace_operator_message(operator: &str) -> RuleMessage {
    RuleMessage {
        id: "replaceOperator".into(),
        description: format!(
            "Replace '{operator}' operator with one of '<=', '>=', '<', or '>' comparison operators."
        ),
        help: String::new(),
    }
}

fn equality_operator(kind: Kind) -> Option<&'static str> {
    match kind {
        Kind::ExclamationEqualsToken => Some("!="),
        Kind::EqualsEqualsToken => Some("=="),
        Kind::ExclamationEqualsEqualsToken => Some("!=="),
        Kind::EqualsEqualsEqualsToken => Some("==="),
        _ => None,
    }
}

fn equality_expression_operator(expression: P<Node>) -> Option<&'static str> {
    if sonar::is_estree_binary_expression(expression) {
        return equality_operator(expression.as_binary_expression().operator_token.kind());
    }
    None
}

fn is_update_inc_dec(expression: P<Node>) -> bool {
    if is_inc_dec(expression) || is_update_expression(expression) {
        return true;
    }
    if sonar::is_sequence_expression(expression) {
        let binary = expression.as_binary_expression();
        return is_update_inc_dec(sonar::unparen(binary.left))
            && is_update_inc_dec(sonar::unparen(binary.right()));
    }
    false
}

fn is_inc_dec(expression: P<Node>) -> bool {
    if !sonar::is_assignment_expression(expression) {
        return false;
    }
    matches!(
        expression.as_binary_expression().operator_token.kind(),
        Kind::PlusEqualsToken | Kind::MinusEqualsToken
    )
}

fn update_expression_argument(expression: P<Node>) -> Option<P<Node>> {
    match expression.kind() {
        Kind::PrefixUnaryExpression => {
            let prefix = expression.as_prefix_unary_expression();
            if matches!(prefix.operator, Kind::PlusPlusToken | Kind::MinusMinusToken) {
                return Some(sonar::unparen(prefix.operand));
            }
            None
        }
        Kind::PostfixUnaryExpression => {
            let postfix = expression.as_postfix_unary_expression();
            Some(sonar::unparen(postfix.operand))
        }
        _ => None,
    }
}

fn is_update_expression(expression: P<Node>) -> bool {
    update_expression_argument(expression).is_some()
}

fn update_operator_kind(update: P<Node>) -> Kind {
    match update.kind() {
        Kind::PrefixUnaryExpression => update.as_prefix_unary_expression().operator,
        Kind::PostfixUnaryExpression => update.as_postfix_unary_expression().operator,
        _ => update.as_binary_expression().operator_token.kind(),
    }
}

fn is_nontrivial_condition_exception(for_stmt: &ForStatement) -> bool {
    let Some(cond) = for_stmt.condition else {
        return true;
    };
    let Some(inc) = for_stmt.incrementor else {
        return true;
    };
    let condition = sonar::unparen(cond);
    let mut counters = Vec::new();
    collect_counters(sonar::unparen(inc), &mut counters);
    let left = sonar::unparen(condition.as_binary_expression().left);
    if left.kind() != Kind::Identifier {
        return true;
    }
    let left_name = left.text();
    !counters.iter().any(|c| c == left_name)
}

fn collect_counters(expression: P<Node>, counters: &mut Vec<String>) {
    let counter = if is_inc_dec(expression) {
        Some(sonar::unparen(expression.as_binary_expression().left))
    } else if let Some(arg) = update_expression_argument(expression) {
        Some(arg)
    } else if sonar::is_sequence_expression(expression) {
        let binary = expression.as_binary_expression();
        collect_counters(sonar::unparen(binary.left), counters);
        collect_counters(sonar::unparen(binary.right()), counters);
        None
    } else {
        None
    };

    if let Some(c) = counter
        && c.kind() == Kind::Identifier
    {
        counters.push(c.text().to_owned());
    }
}

fn is_not_equal(node: P<Node>) -> bool {
    sonar::is_estree_binary_expression(node)
        && matches!(
            node.as_binary_expression().operator_token.kind(),
            Kind::ExclamationEqualsEqualsToken | Kind::ExclamationEqualsToken
        )
}

fn get_value(node: P<Node>) -> Option<f64> {
    if is_not_equal(node) {
        return get_integer(Some(sonar::unparen(node.as_binary_expression().right())));
    }
    if is_one_var_declaration(node) {
        let variable = node.as_variable_declaration_list().declarations.nodes()[0];
        return get_integer(sonar::init(variable));
    }
    if sonar::is_assignment_expression(node) {
        return get_integer(Some(sonar::unparen(node.as_binary_expression().right())));
    }
    None
}

fn get_integer(node: Option<P<Node>>) -> Option<f64> {
    let node = node?;
    if node.kind() == Kind::NumericLiteral {
        return Some(jsnum::from_string(node.text()).0);
    }
    None
}

fn is_one_var_declaration(node: P<Node>) -> bool {
    node.kind() == Kind::VariableDeclarationList
        && node.as_variable_declaration_list().declarations.nodes().len() == 1
}

fn is_update_on_one_with_assign(expression: P<Node>) -> bool {
    if is_inc_dec(expression) {
        let right = sonar::unparen(expression.as_binary_expression().right());
        return right.kind() == Kind::NumericLiteral
            && (jsnum::from_string(right.text()).0 - 1.0).abs() == 0.0;
    }
    false
}

fn math_sign(value: f64) -> f64 {
    if value.is_nan() {
        value
    } else if value > 0.0 {
        1.0
    } else if value < 0.0 {
        -1.0
    } else {
        value
    }
}

fn is_in_body(ctx: &RuleContext<'_>, id: P<Node>, body_range: Range) -> bool {
    let id_range = trim_node_range(ctx.source_file, id);
    id_range.pos > body_range.pos && id_range.end < body_range.end
}

fn is_used_inside_body(ctx: &mut RuleContext<'_>, id: P<Node>, loop_body: P<Node>) -> bool {
    if id.kind() != Kind::Identifier {
        return false;
    }
    let Some(var_id) = sonar::get_variable_from_name(ctx, id.text(), id) else {
        return false;
    };
    let body_range = trim_node_range(ctx.source_file, loop_body);
    let sm_rc = sonar::get_scope_manager(ctx);
    let sm = sm_rc.borrow();
    sm.var(var_id).references.iter().any(|&rid| {
        let ident = sm.reference(rid).identifier;
        is_in_body(ctx, ident, body_range)
    })
}

fn is_update_by_one(ctx: &mut RuleContext<'_>, update: P<Node>, loop_body: P<Node>) -> bool {
    if let Some(argument) = update_expression_argument(update)
        && !is_used_inside_body(ctx, argument, loop_body)
    {
        return true;
    }
    is_update_on_one_with_assign(update)
        && !is_used_inside_body(ctx, sonar::unparen(update.as_binary_expression().left), loop_body)
}

fn check_for_update_by_one(ctx: &mut RuleContext<'_>, update: P<Node>, loop_body: P<Node>) -> i32 {
    if is_update_by_one(ctx, update, loop_body) {
        let operator = update_operator_kind(update);
        if matches!(operator, Kind::PlusPlusToken | Kind::PlusEqualsToken) {
            return 1;
        }
        if matches!(operator, Kind::MinusMinusToken | Kind::MinusEqualsToken) {
            return -1;
        }
    }
    0
}

fn is_trivial_iterator_exception(ctx: &mut RuleContext<'_>, for_stmt: &ForStatement) -> bool {
    let Some(init) = for_stmt.initializer.map(sonar::unparen) else {
        return false;
    };
    let Some(condition) = for_stmt.condition.map(sonar::unparen) else {
        return false;
    };
    let Some(inc) = for_stmt.incrementor.map(sonar::unparen) else {
        return false;
    };
    if is_not_equal(condition) {
        let updated_by_one = check_for_update_by_one(ctx, inc, for_stmt.statement());
        if updated_by_one != 0
            && let (Some(begin_val), Some(end_val)) = (get_value(init), get_value(condition))
        {
            return (f64::from(updated_by_one) - math_sign(end_val - begin_val)).abs() == 0.0;
        }
    }
    false
}

#[derive(Default)]
pub struct NoEqualsInForTermination;

impl Rule for NoEqualsInForTermination {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(listener, Listener::Enter(Kind::ForStatement))
    }

    fn visit(&mut self, _listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        let for_stmt = node.as_for_statement();
        let (Some(cond_raw), Some(inc_raw)) = (for_stmt.condition, for_stmt.incrementor) else {
            return;
        };
        let condition = sonar::unparen(cond_raw);
        if let Some(operator) = equality_expression_operator(condition)
            && is_update_inc_dec(sonar::unparen(inc_raw))
            && !is_nontrivial_condition_exception(for_stmt)
            && !is_trivial_iterator_exception(ctx, for_stmt)
        {
            ctx.report_node(condition, build_replace_operator_message(operator));
        }
    }
}
