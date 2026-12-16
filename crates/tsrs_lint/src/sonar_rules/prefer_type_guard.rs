//! Port of `SonarJS` rule `prefer-type-guard` (S4322) from `internal/rules/prefer_type_guard`.

use tsrs_ast::{Kind, ModifierFlags, Node};
use tsrs_core::P;

use crate::protocol::{Fix, Range, RuleMessage, Suggestion};
use crate::rule::{Listener, Rule, RuleContext, trim_node_range};
use crate::sonar_rules::shared as sonar;

fn build_use_type_predicate_message(
    casted_expression_text: &str,
    casted_type_text: &str,
) -> RuleMessage {
    RuleMessage {
        id: "useTypePredicate".into(),
        description: format!(
            r#"Declare this function return type using type predicate "{casted_expression_text} is {casted_type_text}"."#
        ),
        help: String::new(),
    }
}

fn build_suggest_type_predicate_message() -> RuleMessage {
    RuleMessage {
        id: "suggestTypePredicate".into(),
        description: "Use type predicate".into(),
        help: String::new(),
    }
}

fn is_class_method(node: P<Node>) -> bool {
    if node.kind() != Kind::MethodDeclaration {
        return false;
    }
    let Some(parent) = node.parent() else {
        return false;
    };
    if !matches!(parent.kind(), Kind::ClassDeclaration | Kind::ClassExpression) {
        return false;
    }
    !tsrs_ast::has_syntactic_modifier(node, ModifierFlags::Abstract)
}

fn matches_selector(node: P<Node>) -> bool {
    if is_class_method(node) {
        return true;
    }
    let mut ancestor = node.parent();
    while let Some(anc) = ancestor {
        if is_class_method(anc) {
            return true;
        }
        ancestor = anc.parent();
    }
    false
}

fn check_function_like_declaration(function_decl: P<Node>, ctx: &mut RuleContext<'_>) {
    if sonar::estree_type_annotation(function_decl.type_node())
        .is_some_and(|rt| rt.kind() == Kind::TypePredicate)
    {
        return;
    }

    let Some(returned_expr) = sonar::get_returned_expression(function_decl) else {
        return;
    };

    if is_inequality_binary_expression(returned_expr) {
        let binary = returned_expr.as_binary_expression();
        let left = sonar::unparen(binary.left);
        let right = sonar::unparen(binary.right());
        if sonar::is_undefined(right) {
            check_casted_type(function_decl, left, ctx);
        } else if sonar::is_undefined(left) {
            check_casted_type(function_decl, right, ctx);
        }
    } else if is_boolean_call(returned_expr) {
        if let Some(&arg) = returned_expr.arguments().first() {
            check_casted_type(function_decl, sonar::unparen(arg), ctx);
        }
    } else if is_negation(Some(returned_expr)) {
        let inner = sonar::unparen(returned_expr.as_prefix_unary_expression().operand);
        if is_negation(Some(inner)) {
            let target = sonar::unparen(inner.as_prefix_unary_expression().operand);
            check_casted_type(function_decl, target, ctx);
        }
    }
}

fn is_inequality_binary_expression(return_expr: P<Node>) -> bool {
    sonar::is_estree_binary_expression(return_expr)
        && matches!(
            return_expr.as_binary_expression().operator_token.kind(),
            Kind::ExclamationEqualsEqualsToken | Kind::ExclamationEqualsToken
        )
}

fn check_casted_type(node: P<Node>, expression: P<Node>, ctx: &mut RuleContext<'_>) {
    let Some((casted_expr, casted_type_node)) = get_cast_tuple_from_member_expression(expression)
    else {
        return;
    };
    if casted_type_node.kind() == Kind::AnyKeyword {
        return;
    }
    let n_of_param = node.parameters().len();
    if n_of_param == 1 || (n_of_param == 0 && casted_expr.kind() == Kind::ThisKeyword) {
        let file = ctx.source_file;
        let expr_r = trim_node_range(file, casted_expr);
        let type_r = trim_node_range(file, casted_type_node);
        let casted_expr_text = file.text()[expr_r.pos as usize..expr_r.end as usize].to_owned();
        let casted_type_text = file.text()[type_r.pos as usize..type_r.end as usize].to_owned();
        let predicate = format!(": {casted_expr_text} is {casted_type_text}");
        let Some(loc) =
            sonar::get_main_function_token_location(file, node, sonar::get_parent(node))
        else {
            return;
        };
        let suggestions = get_type_predicate_suggestion(node, ctx, &predicate);
        sonar::report_range_with_suggestions(
            ctx,
            loc,
            build_use_type_predicate_message(&casted_expr_text, &casted_type_text),
            &[],
            || suggestions,
        );
    }
}

fn get_type_predicate_suggestion(
    node: P<Node>,
    ctx: &RuleContext<'_>,
    predicate: &str,
) -> Vec<Suggestion> {
    let fix = if let Some(return_type) = sonar::estree_type_annotation(node.type_node()) {
        let rt_pos = return_type.pos().expect_source("parsed return type");
        let rt_end = return_type.end().expect_source("parsed return type");
        Fix { text: predicate.to_owned(), range: Range { pos: rt_pos - 1, end: rt_end } }
    } else {
        let Some(closing_paren) = get_closing_parenthesis(ctx, node) else {
            return Vec::new();
        };
        Fix {
            text: predicate.to_owned(),
            range: Range { pos: closing_paren.end, end: closing_paren.end },
        }
    };
    vec![Suggestion { message: build_suggest_type_predicate_message(), fixes: vec![fix] }]
}

fn get_closing_parenthesis(ctx: &RuleContext<'_>, node: P<Node>) -> Option<Range> {
    let start = if let Some(params) = node.parameter_list() {
        params.end().expect_source("parsed parameter list")
    } else {
        node.pos().expect_source("parsed function")
    };
    let node_end = node.end().expect_source("parsed function");
    let mut s = tsrs_scanner::get_scanner_for_source_file(ctx.source_file, start);
    while s.token() != Kind::EndOfFile && s.token_start() < node_end {
        if s.token() == Kind::CloseParenToken {
            return Some(Range { pos: s.token_start(), end: s.token_end() });
        }
        s.scan();
    }
    None
}

fn get_cast_tuple_from_member_expression(node: P<Node>) -> Option<(P<Node>, P<Node>)> {
    if sonar::is_member_expression(node) && !sonar::has_chain_expression_parent(node) {
        let object = sonar::member_object(node)?;
        if matches!(object.kind(), Kind::AsExpression | Kind::TypeAssertionExpression) {
            let expr = sonar::unparen(object.expression()?);
            let ty = tsrs_ast::skip_type_parentheses(object.type_node()?);
            return Some((expr, ty));
        }
    }
    None
}

fn is_negation(node: Option<P<Node>>) -> bool {
    node.is_some_and(|n| {
        n.kind() == Kind::PrefixUnaryExpression
            && n.as_prefix_unary_expression().operator == Kind::ExclamationToken
    })
}

fn is_boolean_call(node: P<Node>) -> bool {
    if node.kind() == Kind::CallExpression
        && node.expression().is_some_and(|e| e.kind() != Kind::ImportKeyword)
        && !sonar::has_chain_expression_parent(node)
    {
        return node.arguments().len() == 1
            && sonar::is_identifier(sonar::callee(node), &["Boolean"]);
    }
    false
}

#[derive(Default)]
pub struct PreferTypeGuard;

impl Rule for PreferTypeGuard {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(
            listener,
            Listener::Enter(
                Kind::FunctionExpression
                    | Kind::MethodDeclaration
                    | Kind::GetAccessor
                    | Kind::SetAccessor
                    | Kind::Constructor
                    | Kind::FunctionDeclaration
            )
        )
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        match listener {
            Listener::Enter(Kind::FunctionDeclaration) => {
                if sonar::is_function_node(node) {
                    check_function_like_declaration(node, ctx);
                }
            }
            Listener::Enter(_) if sonar::is_function_node(node) && matches_selector(node) => {
                check_function_like_declaration(node, ctx);
            }
            _ => {}
        }
    }
}
