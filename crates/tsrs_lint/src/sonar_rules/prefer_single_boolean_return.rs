//! Port of `SonarJS` rule `prefer-single-boolean-return` (S1126) from
//! `internal/rules/prefer_single_boolean_return`.

use tsrs_ast::{Kind, Node, SourceFile};
use tsrs_core::P;

use crate::protocol::{Fix, Range, RuleMessage, Suggestion};
use crate::rule::{Listener, Rule, RuleContext, trim_node_range};
use crate::sonar_rules::shared as sonar;

fn build_replace_if_then_else_by_return_message() -> RuleMessage {
    RuleMessage {
        id: "replaceIfThenElseByReturn".into(),
        description: "Replace this if-then-else flow by a single return statement.".into(),
        help: String::new(),
    }
}

fn build_suggest_message() -> RuleMessage {
    RuleMessage {
        id: "suggest".into(),
        description: "Replace with single return statement".into(),
        help: String::new(),
    }
}

fn build_suggest_cast_message() -> RuleMessage {
    RuleMessage {
        id: "suggestCast".into(),
        description: r#"Replace with single return statement using "!!" cast"#.into(),
        help: String::new(),
    }
}

fn build_suggest_boolean_message() -> RuleMessage {
    RuleMessage {
        id: "suggestBoolean".into(),
        description:
            "Replace with single return statement without cast (condition should be boolean!)"
                .into(),
        help: String::new(),
    }
}

#[derive(Default)]
pub struct PreferSingleBooleanReturn;

impl Rule for PreferSingleBooleanReturn {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(listener, Listener::Enter(Kind::IfStatement))
    }

    fn visit(&mut self, _listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        let Some(parent) = sonar::estree_parent(node) else {
            return;
        };
        if parent.kind() != Kind::IfStatement
            && returns_boolean(Some(node.as_if_statement().then_statement))
            && alternate_returns_boolean(node)
        {
            let file = ctx.source_file;
            ctx.report_node_with_suggestions(
                node,
                build_replace_if_then_else_by_return_message(),
                || get_suggestion(file, node, parent),
            );
        }
    }
}

fn get_suggestion(file: P<SourceFile>, if_stmt: P<Node>, parent: P<Node>) -> Vec<Suggestion> {
    let Some(replacement_range) = get_replacement_range(file, if_stmt, parent) else {
        return Vec::new();
    };
    if has_comments_in_range(file, if_stmt, parent, replacement_range) {
        return Vec::new();
    }
    let make_fix = |condition: String| {
        vec![Fix { range: replacement_range, text: format!("return {condition};") }]
    };
    let if_data = if_stmt.as_if_statement();
    let test = sonar::unparen(if_data.expression);
    let should_negate = is_returning_false(if_data.then_statement);
    let should_cast = !is_boolean_expression(test);
    let test_range = trim_node_range(file, test);
    let test_text = &file.text()[test_range.pos as usize..test_range.end as usize];

    if should_negate {
        vec![Suggestion {
            message: build_suggest_message(),
            fixes: make_fix(format!("!({test_text})")),
        }]
    } else if should_cast {
        vec![
            Suggestion {
                message: build_suggest_cast_message(),
                fixes: make_fix(format!("!!({test_text})")),
            },
            Suggestion {
                message: build_suggest_boolean_message(),
                fixes: make_fix(test_text.to_owned()),
            },
        ]
    } else {
        vec![Suggestion {
            message: build_suggest_message(),
            fixes: make_fix(test_text.to_owned()),
        }]
    }
}

fn is_block_statement(node: P<Node>) -> bool {
    node.kind() == Kind::Block
        && node.parent().is_none_or(|p| p.kind() != Kind::ClassStaticBlockDeclaration)
}

fn block_body(node: P<Node>) -> &'static [P<Node>] {
    node.as_block().statements.nodes()
}

fn get_replacement_range(
    file: P<SourceFile>,
    if_stmt: P<Node>,
    parent: P<Node>,
) -> Option<Range> {
    let if_stmt_range = trim_node_range(file, if_stmt);
    if if_stmt.as_if_statement().else_statement.is_some() || !is_block_statement(parent) {
        return Some(if_stmt_range);
    }
    let body = block_body(parent);
    let idx = body.iter().position(|&n| n == if_stmt)?;
    let return_stmt = *body.get(idx + 1)?;
    let return_stmt_range = trim_node_range(file, return_stmt);
    Some(Range { pos: if_stmt_range.pos, end: return_stmt_range.end })
}

fn has_comments_in_range(
    file: P<SourceFile>,
    if_stmt: P<Node>,
    parent: P<Node>,
    rng: Range,
) -> bool {
    let mut found = false;
    collect_comments(file, if_stmt, &mut |pos, end| {
        if pos >= rng.pos && end <= rng.end {
            found = true;
        }
    });
    if !found
        && if_stmt.as_if_statement().else_statement.is_none()
        && is_block_statement(parent)
    {
        let body = block_body(parent);
        if let Some(i) = body.iter().position(|&n| n == if_stmt)
            && let Some(&next) = body.get(i + 1)
        {
            collect_comments(file, next, &mut |pos, end| {
                if pos >= rng.pos && end <= rng.end {
                    found = true;
                }
            });
        }
    }
    found
}

fn is_text_leaf(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::Identifier
            | Kind::PrivateIdentifier
            | Kind::StringLiteral
            | Kind::NumericLiteral
            | Kind::BigIntLiteral
            | Kind::RegularExpressionLiteral
            | Kind::NoSubstitutionTemplateLiteral
            | Kind::TemplateHead
            | Kind::TemplateMiddle
            | Kind::TemplateTail
    )
}

fn visit_comments_in_span(
    file: P<SourceFile>,
    start: u32,
    end: u32,
    visit: &mut impl FnMut(u32, u32),
) {
    if start >= end {
        return;
    }
    let text = file.text();
    for c in tsrs_scanner::get_leading_comment_ranges(text, start) {
        if c.pos() >= end {
            break;
        }
        if c.end() <= end {
            visit(c.pos(), c.end());
        }
    }
    for c in tsrs_scanner::get_trailing_comment_ranges(text, start) {
        if c.pos() >= end {
            break;
        }
        if c.end() <= end {
            visit(c.pos(), c.end());
        }
    }
}

fn scan_gap(
    file: P<SourceFile>,
    from: u32,
    to: u32,
    stop_at_first_token: bool,
    visit: &mut impl FnMut(u32, u32),
) {
    let mut prev_end = from;
    let mut s = tsrs_scanner::get_scanner_for_source_file(file, from);
    while s.token() != Kind::EndOfFile && s.token_end() <= to {
        visit_comments_in_span(file, prev_end, s.token_start(), visit);
        prev_end = s.token_end();
        if stop_at_first_token {
            return;
        }
        s.scan();
    }
    if stop_at_first_token {
        visit_comments_in_span(file, prev_end, s.token_start().min(to), visit);
    }
}

fn collect_comments(file: P<SourceFile>, node: P<Node>, visit: &mut impl FnMut(u32, u32)) {
    if node.kind() == Kind::JsxText {
        return;
    }
    let mut pos = node.pos().expect_source("node pos");
    let node_end = node.end().expect_source("node end");
    let mut has_child = false;
    node.for_each_child(&mut |child| {
        has_child = true;
        let child_pos = child.pos().expect_source("child pos");
        let child_end = child.end().expect_source("child end");
        scan_gap(file, pos, child_pos, false, visit);
        collect_comments(file, child, visit);
        pos = child_end;
        false
    });
    if has_child {
        scan_gap(file, pos, node_end, false, visit);
    } else {
        scan_gap(file, pos, node_end, is_text_leaf(node.kind()), visit);
    }
}

fn is_block_returning_boolean_literal(statement: P<Node>) -> bool {
    is_block_statement(statement)
        && block_body(statement).len() == 1
        && is_simple_return_boolean_literal(block_body(statement)[0])
}

fn is_simple_return_boolean_literal(statement: P<Node>) -> bool {
    if statement.kind() != Kind::ReturnStatement {
        return false;
    }
    statement
        .as_return_statement()
        .expression()
        .map(sonar::unparen)
        .is_some_and(|arg| matches!(arg.kind(), Kind::TrueKeyword | Kind::FalseKeyword))
}

fn is_returning_false(stmt: P<Node>) -> bool {
    let return_stmt = if is_block_statement(stmt) { block_body(stmt)[0] } else { stmt };
    return_stmt
        .as_return_statement()
        .expression()
        .map(sonar::unparen)
        .is_some_and(|arg| arg.kind() == Kind::FalseKeyword)
}

fn is_boolean_expression(expr: P<Node>) -> bool {
    if expr.kind() == Kind::PrefixUnaryExpression {
        return expr.as_prefix_unary_expression().operator == Kind::ExclamationToken;
    }
    if sonar::is_estree_binary_expression(expr) {
        return matches!(
            expr.as_binary_expression().operator_token.kind(),
            Kind::EqualsEqualsToken
                | Kind::EqualsEqualsEqualsToken
                | Kind::ExclamationEqualsToken
                | Kind::ExclamationEqualsEqualsToken
                | Kind::LessThanToken
                | Kind::LessThanEqualsToken
                | Kind::GreaterThanToken
                | Kind::GreaterThanEqualsToken
                | Kind::InKeyword
                | Kind::InstanceOfKeyword
        );
    }
    false
}

fn returns_boolean(statement: Option<P<Node>>) -> bool {
    statement
        .is_some_and(|s| is_block_returning_boolean_literal(s) || is_simple_return_boolean_literal(s))
}

fn alternate_returns_boolean(node: P<Node>) -> bool {
    if let Some(alternate) = node.as_if_statement().else_statement {
        return returns_boolean(Some(alternate));
    }
    if let Some(parent) = sonar::estree_parent(node)
        && is_block_statement(parent)
    {
        let body = block_body(parent);
        for (index, &stmt) in body.iter().enumerate() {
            if stmt == node {
                return body.get(index + 1).is_some_and(|&next| is_simple_return_boolean_literal(next));
            } else if stmt.kind() == Kind::IfStatement
                && returns_boolean(Some(stmt.as_if_statement().then_statement))
            {
                return false;
            }
        }
    }
    false
}
