//! Port of `SonarJS` rule `no-small-switch` (S1301) from `internal/rules/no_small_switch`.

use tsrs_ast::{Kind, Node};
use tsrs_checker::TypeFlags;
use tsrs_core::P;

use crate::protocol::{Range, RuleMessage};
use crate::rule::{Listener, Rule, RuleContext, trim_node_range};
use crate::sonar_rules::shared as sonar;

fn build_replace_switch_message() -> RuleMessage {
    RuleMessage {
        id: "replaceSwitch".into(),
        description:
            r#"Replace this "switch" statement by "if" statements to increase readability."#.into(),
        help: String::new(),
    }
}

fn is_exhaustiveness_check(ctx: &mut RuleContext<'_>, node: P<Node>) -> bool {
    let default_case = node
        .as_switch_statement()
        .case_block
        .as_case_block()
        .clauses
        .nodes()
        .iter()
        .copied()
        .find(|c| c.kind() == Kind::DefaultClause);
    let Some(default_case) = default_case else {
        return false;
    };
    let Some(expr) = node.expression() else {
        return false;
    };
    let discriminant = sonar::unparen(expr);
    for &stmt in default_case.statements() {
        if has_never_type_annotation(stmt, discriminant) {
            return true;
        }
        if sonar::is_required_parser_services(ctx)
            && has_never_typed_call_arg(ctx, stmt, discriminant)
        {
            return true;
        }
    }
    false
}

fn has_never_type_annotation(stmt: P<Node>, discriminant: P<Node>) -> bool {
    if stmt.kind() != Kind::VariableStatement {
        return false;
    }
    for &d in stmt
        .as_variable_statement()
        .declaration_list
        .as_variable_declaration_list()
        .declarations
        .nodes()
    {
        let decl = d.as_variable_declaration();
        if decl.name().kind() != Kind::Identifier {
            continue;
        }
        if sonar::estree_type_annotation(d.type_node())
            .is_none_or(|t| t.kind() != Kind::NeverKeyword)
        {
            continue;
        }
        if let Some(init) = sonar::init(d)
            && is_same_expression(init, discriminant)
        {
            return true;
        }
    }
    false
}

fn has_never_typed_call_arg(
    ctx: &mut RuleContext<'_>,
    stmt: P<Node>,
    discriminant: P<Node>,
) -> bool {
    let expr = match stmt.kind() {
        Kind::ExpressionStatement | Kind::ReturnStatement | Kind::ThrowStatement => {
            stmt.expression().map(sonar::unparen)
        }
        _ => None,
    };
    let Some(call_expr) = expr else {
        return false;
    };
    if call_expr.kind() != Kind::CallExpression
        || call_expr.expression().is_some_and(|e| e.kind() == Kind::ImportKeyword)
        || sonar::has_chain_expression_parent(call_expr)
    {
        return false;
    }
    let call_type = sonar::get_type_from_tree_node(ctx, call_expr);
    if !call_type.flags().contains(TypeFlags::Never) {
        return false;
    }
    let signature = ctx.checker.get_resolved_signature_exported(call_expr);
    for (index, &raw_arg) in call_expr.arguments().iter().enumerate() {
        let arg = sonar::unparen(raw_arg);
        if !is_same_expression(arg, discriminant) {
            continue;
        }
        let arg_type = sonar::get_type_from_tree_node(ctx, arg);
        if !arg_type.flags().contains(TypeFlags::Never) {
            continue;
        }
        let params = signature.parameters();
        if index >= params.len() {
            continue;
        }
        let param_type = ctx.checker.get_type_of_symbol(params[index]);
        if param_type.flags().contains(TypeFlags::Never) {
            return true;
        }
    }
    false
}

fn is_same_expression(a: P<Node>, b: P<Node>) -> bool {
    let a = sonar::unparen(a);
    let b = sonar::unparen(b);
    if sonar::has_chain_expression_parent(a) || sonar::has_chain_expression_parent(b) {
        return false;
    }
    is_same_expression_inner(a, b)
}

fn is_same_expression_inner(a: P<Node>, b: P<Node>) -> bool {
    let a = sonar::unparen(a);
    let b = sonar::unparen(b);
    if a.kind() == Kind::Identifier && b.kind() == Kind::Identifier {
        return a.text() == b.text();
    }
    if a.kind() == Kind::PropertyAccessExpression && b.kind() == Kind::PropertyAccessExpression {
        let (Some(pa), Some(pb), Some(ea), Some(eb)) =
            (a.name(), b.name(), a.expression(), b.expression())
        else {
            return false;
        };
        return pa.kind() == Kind::Identifier
            && pb.kind() == Kind::Identifier
            && pa.text() == pb.text()
            && is_same_expression_inner(ea, eb);
    }
    false
}

#[derive(Default)]
pub struct NoSmallSwitch;

impl Rule for NoSmallSwitch {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(listener, Listener::Enter(Kind::SwitchStatement))
    }

    fn visit(&mut self, _listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        let cases = node.as_switch_statement().case_block.as_case_block().clauses.nodes();
        let has_default = cases.iter().any(|c| c.kind() == Kind::DefaultClause);
        if cases.len() < 2 || (cases.len() == 2 && has_default) {
            if has_default && is_exhaustiveness_check(ctx, node) {
                return;
            }
            let start = trim_node_range(ctx.source_file, node).pos;
            ctx.report_range(Range { pos: start, end: start + 6 }, build_replace_switch_message());
        }
    }
}
