//! Port of `SonarJS` rule `updated-loop-counter` (S2310) from `internal/rules/updated_loop_counter`.

use tsrs_ast::{Kind, Node, SourceFile};
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext, trim_node_range};
use crate::sonar_rules::shared as sonar;

fn build_message(name: &str) -> RuleMessage {
    RuleMessage {
        id: "message".into(),
        description: format!(r#"Remove this assignment of "{name}"."#),
        help: String::new(),
    }
}

#[derive(Default)]
pub struct UpdatedLoopCounter;

impl Rule for UpdatedLoopCounter {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(listener, Listener::Enter(Kind::Block))
    }

    fn visit(&mut self, _listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        let Some(for_loop) = sonar::get_parent(node) else {
            return;
        };
        if for_loop.kind() != Kind::ForStatement {
            return;
        }
        if let Some(update) = for_loop.as_for_statement().incrementor {
            let mut counters = Vec::new();
            collect_counters_for(update, &mut counters);
            for counter in counters {
                check_counter(ctx, counter, node);
            }
        }
    }
}

fn check_counter(ctx: &mut RuleContext<'_>, counter: P<Node>, block: P<Node>) {
    let Some(var_id) = sonar::get_variable_from_name(ctx, counter.text(), block) else {
        return;
    };
    let write_idents: Vec<P<Node>> = {
        let sm_rc = sonar::get_scope_manager(ctx);
        let sm = sm_rc.borrow();
        sm.var(var_id)
            .references
            .iter()
            .filter_map(|&ref_id| {
                let r = sm.reference(ref_id);
                r.is_write().then_some(r.identifier)
            })
            .collect()
    };
    for ident in write_idents {
        if is_used_inside_body(ctx.source_file, ident, block)
            && !is_intentional_skip_ahead(ctx.source_file, ident, block)
        {
            let secondary =
                [sonar::to_secondary_location(ctx.source_file, counter, "Counter variable update")];
            sonar::report_node(ctx, ident, build_message(counter.text()), &secondary);
        }
    }
}

fn collect_counters_for(update_expression: P<Node>, counters: &mut Vec<P<Node>>) {
    let update_expression = sonar::unparen(update_expression);
    let mut counter: Option<P<Node>> = None;

    if sonar::is_assignment_expression(update_expression) {
        counter = Some(update_expression.as_binary_expression().left);
    } else if is_update_expression(update_expression) {
        counter = Some(update_expression_argument(update_expression));
    } else if sonar::is_sequence_expression(update_expression) {
        let binary = update_expression.as_binary_expression();
        collect_counters_for(binary.left, counters);
        collect_counters_for(binary.right(), counters);
    }

    if let Some(c) = counter.map(sonar::unparen)
        && sonar::is_identifier(Some(c), &[])
    {
        counters.push(c);
    }
}

fn is_update_expression(node: P<Node>) -> bool {
    match node.kind() {
        Kind::PostfixUnaryExpression => true,
        Kind::PrefixUnaryExpression => matches!(
            node.as_prefix_unary_expression().operator,
            Kind::PlusPlusToken | Kind::MinusMinusToken
        ),
        _ => false,
    }
}

fn update_expression_argument(node: P<Node>) -> P<Node> {
    if node.kind() == Kind::PostfixUnaryExpression {
        node.as_postfix_unary_expression().operand
    } else {
        node.as_prefix_unary_expression().operand
    }
}

fn is_assignment_expression_node(node: P<Node>) -> bool {
    if !sonar::is_assignment_expression(node) {
        return false;
    }
    if node.as_binary_expression().operator_token.kind() != Kind::EqualsToken {
        return true;
    }
    let Some(parent) = node.parent() else {
        return true;
    };
    match parent.kind() {
        Kind::ArrayLiteralExpression => !sonar::is_destructuring_pattern(parent),
        Kind::PropertyAssignment => {
            !(parent.parent().is_some_and(sonar::is_destructuring_pattern)
                && parent.as_property_assignment().initializer.get() == node)
        }
        _ => true,
    }
}

fn is_call_expression_node(node: P<Node>) -> bool {
    node.kind() == Kind::CallExpression
        && node.expression().is_none_or(|e| e.kind() != Kind::ImportKeyword)
        && !sonar::has_chain_expression_parent(node)
}

fn is_intentional_skip_ahead(
    file: P<SourceFile>,
    id: P<Node>,
    outer_loop_body: P<Node>,
) -> bool {
    if is_in_nested_for_loop_update(file, id, outer_loop_body) {
        return false;
    }
    let Some(parent) = sonar::estree_parent(id) else {
        return false;
    };
    if is_update_expression(parent) {
        return true;
    }
    if is_assignment_expression_node(parent) {
        let op = parent.as_binary_expression().operator_token.kind();
        if op != Kind::EqualsToken {
            return true;
        }
        if let Some(block) = find_enclosing_block(id)
            && block_contains_splice_with_counter(block, id.text())
        {
            return true;
        }
    }
    false
}

fn find_enclosing_block(node: P<Node>) -> Option<P<Node>> {
    let mut current = sonar::estree_parent(node);
    while let Some(curr) = current {
        if curr.kind() == Kind::Block
            && curr.parent().is_none_or(|p| p.kind() != Kind::ClassStaticBlockDeclaration)
        {
            return Some(curr);
        }
        current = sonar::estree_parent(curr);
    }
    None
}

fn block_contains_splice_with_counter(block: P<Node>, counter_name: &str) -> bool {
    block
        .as_block()
        .statements
        .nodes()
        .iter()
        .any(|&stmt| contains_splice_with_counter(stmt, counter_name))
}

fn contains_splice_with_counter(node: P<Node>, counter_name: &str) -> bool {
    if node.kind() == Kind::ExpressionStatement
        && let Some(expr) = node.expression()
    {
        return expression_contains_splice(sonar::unparen(expr), counter_name);
    }
    if node.kind() == Kind::VariableStatement {
        let declarations = node
            .as_variable_statement()
            .declaration_list
            .as_variable_declaration_list()
            .declarations
            .nodes();
        for &d in declarations {
            if let Some(init_node) = sonar::init(d)
                && is_call_expression_node(init_node)
                && is_splice_call_with_counter(init_node, counter_name)
            {
                return true;
            }
        }
    }
    false
}

fn expression_contains_splice(expr: P<Node>, counter_name: &str) -> bool {
    if is_call_expression_node(expr) {
        return is_splice_call_with_counter(expr, counter_name);
    }
    if !is_assignment_expression_node(expr) {
        return false;
    }
    let right = sonar::unparen(expr.as_binary_expression().right());
    is_call_expression_node(right) && is_splice_call_with_counter(right, counter_name)
}

fn is_splice_call_with_counter(call: P<Node>, counter_name: &str) -> bool {
    let Some(c) = sonar::callee(call) else {
        return false;
    };
    if !sonar::is_member_expression(c) || sonar::has_chain_expression_parent(c) {
        return false;
    }
    if !sonar::is_identifier(sonar::member_property(c), &["splice"]) {
        return false;
    }
    let args = call.arguments();
    !args.is_empty() && sonar::is_identifier(Some(sonar::unparen(args[0])), &[counter_name])
}

fn is_used_inside_body(file: P<SourceFile>, id: P<Node>, loop_body: P<Node>) -> bool {
    let body_range = trim_node_range(file, loop_body);
    let id_range = trim_node_range(file, id);
    id_range.pos > body_range.pos && id_range.end < body_range.end
}

fn is_in_nested_for_loop_update(
    file: P<SourceFile>,
    id: P<Node>,
    outer_loop_body: P<Node>,
) -> bool {
    let id_range = trim_node_range(file, id);
    let mut parent = sonar::estree_parent(id);
    while let Some(p) = parent {
        if p == outer_loop_body {
            return false;
        }
        if p.kind() == Kind::ForStatement
            && let Some(inc) = p.as_for_statement().incrementor
        {
            let update_range = trim_node_range(file, sonar::unparen(inc));
            if id_range.pos >= update_range.pos && id_range.end <= update_range.end {
                return true;
            }
        }
        parent = sonar::estree_parent(p);
    }
    false
}
