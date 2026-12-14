//! Port of `J-Floor/tsgolint`'s `internal/rules/unicorn_prefer_early_return/unicorn_prefer_early_return.go`.
//!
//! Prefer early returns over conditionals wrapping the remainder of the function body.

use rustc_hash::FxHashSet;
use tsrs_ast::{Kind, Node, NodeFlags, SourceFile};
use tsrs_checker::Checker;
use tsrs_core::P;
use tsrs_core::json::Value;

use super::shared::unicorn_shared::{
    contains_node, has_comment_between, has_comment_in_range, has_multiline_token, indent_unit,
    is_function, line_indent, linebreak, negated_condition_text, reindent_text,
    should_add_parentheses_to_unary_argument, source_file_of, tokens, trimmed_range, trimmed_text,
    unparen, unwrap_expression,
};
use crate::protocol::{Diagnostic, Fix, Range, RuleMessage, Suggestion};
use crate::rule::{Listener, Rule, RuleContext};

const MESSAGE_ID: &str = "prefer-early-return";
const SUGGESTION_ID: &str = "prefer-early-return/suggestion";
const OPPOSITE_COMPARISON_ID: &str = "prefer-early-return/opposite-comparison";
const SHORT_BODY_ID: &str = "prefer-early-return/short-body";

pub struct UnicornPreferEarlyReturn {
    maximum_statements: usize,
    check_short_bodies: bool,
}

impl UnicornPreferEarlyReturn {
    pub fn new(options: &Value) -> Result<Self, String> {
        let mut maximum_statements = 1usize;
        let mut check_short_bodies = false;
        match options {
            Value::Null => {}
            Value::Object(map) => {
                if let Some(raw) = map.get("maximumStatements") {
                    match raw {
                        Value::Null => {}
                        Value::Integer(n) if *n >= 0 => maximum_statements = *n as usize,
                        Value::Number(n) if n.is_finite() && n.fract() == 0.0 && *n >= 0.0 => {
                            maximum_statements = *n as usize;
                        }
                        _ => {
                            return Err(
                                "unicorn-prefer-early-return: maximumStatements must be a non-negative integer"
                                    .into(),
                            );
                        }
                    }
                }
                if let Some(raw) = map.get("checkShortBodies") {
                    match raw {
                        Value::Null => {}
                        Value::Bool(b) => check_short_bodies = *b,
                        _ => {
                            return Err(
                                "unicorn-prefer-early-return: checkShortBodies must be a boolean"
                                    .into(),
                            );
                        }
                    }
                }
            }
            _ => {
                return Err("unicorn-prefer-early-return: options must be an object".into());
            }
        }
        Ok(Self { maximum_statements, check_short_bodies })
    }
}

fn consequent_statement_count(if_statement: P<Node>) -> usize {
    let consequent = if_statement.as_if_statement().then_statement;
    match consequent.kind() {
        Kind::EmptyStatement => 0,
        Kind::Block => consequent
            .as_block()
            .statements
            .nodes()
            .iter()
            .filter(|&&stmt| stmt.kind() != Kind::EmptyStatement)
            .count(),
        _ => 1,
    }
}

// `let`, `const`, `using`, `class`, `function` and TypeScript declarations.
fn is_block_scoped_declaration(node: P<Node>) -> bool {
    match node.kind() {
        Kind::VariableStatement => {
            let flags = node.as_variable_statement().declaration_list.flags();
            flags.intersects(NodeFlags::Let | NodeFlags::Const | NodeFlags::Using)
        }
        Kind::ClassDeclaration
        | Kind::FunctionDeclaration
        | Kind::EnumDeclaration
        | Kind::InterfaceDeclaration
        | Kind::ModuleDeclaration
        | Kind::TypeAliasDeclaration
        | Kind::ImportEqualsDeclaration => true,
        _ => false,
    }
}

// Block-scoped, but not a plain `let` or `const`.
fn is_unsupported_block_scoped_declaration(node: P<Node>) -> bool {
    if !is_block_scoped_declaration(node) {
        return false;
    }
    if node.kind() == Kind::VariableStatement {
        let flags = node.as_variable_statement().declaration_list.flags();
        return flags.intersects(NodeFlags::Using)
            || !flags.intersects(NodeFlags::Let | NodeFlags::Const);
    }
    true
}

fn block_statements(node: P<Node>) -> &'static [P<Node>] {
    if node.kind() == Kind::Block { node.as_block().statements.nodes() } else { &[] }
}

fn has_direct_unsupported_block_scoped_declaration(consequent: P<Node>) -> bool {
    if is_unsupported_block_scoped_declaration(consequent) {
        return true;
    }
    block_statements(consequent)
        .iter()
        .any(|&stmt| is_unsupported_block_scoped_declaration(stmt))
}

fn collect_binding_names(name: Option<P<Node>>, names: &mut Vec<&'static str>) {
    let Some(name) = name else {
        return;
    };
    match name.kind() {
        Kind::Identifier => names.push(name.text()),
        Kind::ObjectBindingPattern | Kind::ArrayBindingPattern => {
            for &element in name.elements() {
                if element.kind() == Kind::BindingElement {
                    collect_binding_names(element.name(), names);
                }
            }
        }
        _ => {}
    }
}

// Names declared by `let` and `const` statements directly in a block.
fn lexical_names(consequent: P<Node>) -> FxHashSet<&'static str> {
    let mut list = Vec::new();
    for &statement in block_statements(consequent) {
        if statement.kind() != Kind::VariableStatement {
            continue;
        }
        let decl_list = statement.as_variable_statement().declaration_list;
        if !decl_list.flags().intersects(NodeFlags::Let | NodeFlags::Const) {
            continue;
        }
        for &declaration in decl_list.as_variable_declaration_list().declarations.nodes() {
            collect_binding_names(declaration.name(), &mut list);
        }
    }
    list.into_iter().collect()
}

// Names the function scope holds: parameters and the top-level declarations of its body.
fn function_scope_names(function: P<Node>) -> Vec<&'static str> {
    let mut names = Vec::new();
    for &parameter in function.parameters() {
        collect_binding_names(parameter.name(), &mut names);
    }
    let Some(body) = function.body() else {
        return names;
    };
    if body.kind() != Kind::Block {
        return names;
    }
    for &statement in body.as_block().statements.nodes() {
        match statement.kind() {
            Kind::VariableStatement => {
                for &declaration in statement
                    .as_variable_statement()
                    .declaration_list
                    .as_variable_declaration_list()
                    .declarations
                    .nodes()
                {
                    collect_binding_names(declaration.name(), &mut names);
                }
            }
            Kind::FunctionDeclaration | Kind::ClassDeclaration => {
                if let Some(name) = statement.name()
                    && name.kind() == Kind::Identifier
                {
                    names.push(name.text());
                }
            }
            _ => {}
        }
    }
    names
}

fn is_direct_eval_call(node: P<Node>) -> bool {
    if node.kind() != Kind::CallExpression {
        return false;
    }
    let callee = unwrap_expression(node.as_call_expression().expression);
    callee.kind() == Kind::Identifier && callee.text() == "eval"
}

// An identifier in the test that reads one of `names`. Property names do not count.
fn references_name(checker: &mut Checker, test: P<Node>, names: &FxHashSet<&'static str>) -> bool {
    let Some(sf) = source_file_of(test) else {
        return false;
    };
    let test_range = trimmed_range(sf, test);
    contains_node(test, &mut |node| {
        if node.kind() != Kind::Identifier || !names.contains(node.text()) {
            return false;
        }
        if let Some(parent) = node.parent()
            && parent.kind() == Kind::PropertyAccessExpression
            && parent.name() == Some(node)
        {
            return false;
        }
        // A name the test declares itself (an arrow parameter, say) does not read the moved declaration.
        if let Some(symbol) = checker.get_symbol_at_location_exported(node) {
            for &decl in symbol.declarations() {
                if source_file_of(decl) == Some(sf)
                    && let (Some(dp), Some(de)) =
                        (decl.pos().source_offset(), decl.end().source_offset())
                    && dp >= test_range.pos
                    && de <= test_range.end
                {
                    return false;
                }
            }
        }
        true
    })
}

// The declarations of the wrapped block can move up to the function body without a clash,
// and the test does not read them.
fn can_safely_move_lexical_declarations(checker: &mut Checker, if_statement: P<Node>) -> bool {
    let names = lexical_names(if_statement.as_if_statement().then_statement);
    if names.is_empty() {
        return true;
    }
    let Some(body) = if_statement.parent() else {
        return false;
    };
    if body.as_block().statements.nodes().len() > 1 {
        return false;
    }
    let test = if_statement.as_if_statement().expression;
    if contains_node(test, &mut is_direct_eval_call) {
        return false;
    }
    if let Some(function) = body.parent()
        && is_function(function)
    {
        for name in function_scope_names(function) {
            if names.contains(name) {
                return false;
            }
        }
    }
    !references_name(checker, test, &names)
}

// Text between the parentheses of the `if` condition.
fn condition_range(file: P<SourceFile>, if_statement: P<Node>) -> Range {
    let statement = if_statement.as_if_statement();
    let if_start = trimmed_range(file, if_statement).pos;
    let then_start = trimmed_range(file, statement.then_statement).pos;
    let open = tokens(file, if_start, then_start);
    let open_end = open[1].end;
    let expr_end = statement.expression.end().expect_source("lint nodes are parsed source nodes");
    for token in tokens(file, expr_end, then_start) {
        if token.kind == Kind::CloseParenToken {
            return Range { pos: open_end, end: token.pos };
        }
    }
    Range { pos: open_end, end: then_start }
}

// A braced body that ends with a line comment, followed by a token on the same line as its closing brace.
fn has_line_comment_before_same_line_token(file: P<SourceFile>, if_statement: P<Node>) -> bool {
    let consequent = if_statement.as_if_statement().then_statement;
    if consequent.kind() != Kind::Block {
        return false;
    }
    let r = trimmed_range(file, consequent);
    let closing_brace = r.end - 1;
    let before = tokens(file, r.pos, closing_brace);
    if before.last().is_none_or(|t| t.kind != Kind::SingleLineCommentTrivia) {
        return false;
    }
    let after = tokens(file, r.end, file.text().len() as u32);
    let Some(first_after) = after.first() else {
        return false;
    };
    !file.text()[closing_brace as usize..first_after.pos as usize]
        .contains(['\r', '\n', '\u{2028}', '\u{2029}'])
}

// The `if` statement can become an early return without changing behavior or losing comments.
fn can_rewrite_to_early_exit(
    file: P<SourceFile>,
    checker: &mut Checker,
    if_statement: P<Node>,
) -> bool {
    let statement = if_statement.as_if_statement();
    let consequent = statement.then_statement;
    if has_direct_unsupported_block_scoped_declaration(consequent)
        || !can_safely_move_lexical_declarations(checker, if_statement)
    {
        return false;
    }
    if has_multiline_token(file, consequent) {
        return false;
    }
    let if_range = trimmed_range(file, if_statement);
    let condition = condition_range(file, if_statement);
    let consequent_range = trimmed_range(file, consequent);
    if has_comment_in_range(file, Range { pos: if_range.pos, end: condition.pos })
        || has_comment_in_range(file, Range { pos: condition.end, end: consequent_range.pos })
        || has_comment_in_range(file, Range { pos: consequent_range.end, end: if_range.end })
    {
        return false;
    }
    if consequent.kind() != Kind::Block && trimmed_text(file, consequent).contains('\n') {
        return false;
    }
    !has_line_comment_before_same_line_token(file, if_statement)
}

// The branch without its braces, re-indented to the line of the `if` statement.
fn unwrapped_branch_text(file: P<SourceFile>, branch: P<Node>) -> String {
    let parent = branch.parent().expect("if consequent has parent");
    let if_indent = line_indent(file, trimmed_range(file, parent).pos);
    if branch.kind() != Kind::Block {
        return format!("{if_indent}{}", trimmed_text(file, branch));
    }
    let r = trimmed_range(file, branch);
    let open_end = r.pos + 1;
    let close_start = r.end - 1;
    let body_indent = tokens(file, open_end, close_start)
        .first()
        .map_or("", |t| line_indent(file, t.pos));
    let reindented = reindent_text(
        &file.text()[open_end as usize..close_start as usize],
        body_indent,
        if_indent,
    );
    let text = reindented.trim();
    if text.is_empty() {
        return String::new();
    }
    format!("{if_indent}{text}")
}

fn early_exit_replacement(file: P<SourceFile>, if_statement: P<Node>, condition: &str) -> String {
    let if_indent = line_indent(file, trimmed_range(file, if_statement).pos);
    let lb = linebreak(file);
    let unit = indent_unit(file);
    let unwrapped = unwrapped_branch_text(file, if_statement.as_if_statement().then_statement);
    format!(
        "if ({condition}) {{{lb}{if_indent}{unit}return;{lb}{if_indent}}}{lb}{lb}{unwrapped}"
    )
}

fn negated_if_condition_text(file: P<SourceFile>, if_statement: P<Node>) -> String {
    let statement = if_statement.as_if_statement();
    let r = condition_range(file, if_statement);
    let inner_range = trimmed_range(file, unparen(statement.expression));
    if has_comment_between(file, r.pos, r.end, inner_range.pos, inner_range.end) {
        let trimmed = file.text()[r.pos as usize..r.end as usize]
            .trim_start_matches([' ', '\t', '\r', '\n']);
        return format!("!({trimmed})");
    }
    negated_condition_text(file, statement.expression)
}

// Condition text with the relational operator negated.
fn opposite_comparison_condition(file: P<SourceFile>, if_statement: P<Node>) -> Option<String> {
    let statement = if_statement.as_if_statement();
    let comparison = unwrap_expression(statement.expression);
    if comparison.kind() != Kind::BinaryExpression {
        return None;
    }
    let operator = comparison.as_binary_expression().operator_token;
    let replacement = match operator.kind() {
        Kind::LessThanToken => ">=",
        Kind::LessThanEqualsToken => ">",
        Kind::GreaterThanToken => "<=",
        Kind::GreaterThanEqualsToken => "<",
        _ => return None,
    };
    let r = condition_range(file, if_statement);
    let operator_range = trimmed_range(file, operator);
    let text = file.text();
    let left = text[r.pos as usize..operator_range.pos as usize]
        .trim_start_matches([' ', '\t', '\r', '\n']);
    let right = &text[operator_range.end as usize..r.end as usize];
    Some(format!("{left}{replacement}{right}"))
}

fn statements_of(node: P<Node>) -> Vec<P<Node>> {
    if node.kind() == Kind::Block {
        node.as_block().statements.nodes().to_vec()
    } else {
        vec![node]
    }
}

// An `if` without an `else if` whose consequent is a bare `return;`.
fn is_exit_guard(node: Option<P<Node>>) -> bool {
    let Some(node) = node else {
        return false;
    };
    if node.kind() != Kind::IfStatement {
        return false;
    }
    let statement = node.as_if_statement();
    if statement.else_statement.is_some_and(|e| e.kind() == Kind::IfStatement) {
        return false;
    }
    let exits = statements_of(statement.then_statement);
    exits.len() == 1
        && exits[0].kind() == Kind::ReturnStatement
        && exits[0].as_return_statement().expression().is_none()
}

fn short_body_negated_text(file: P<SourceFile>, test: P<Node>) -> String {
    let inner = unparen(test);
    if inner.kind() == Kind::PrefixUnaryExpression {
        let unary = inner.as_prefix_unary_expression();
        if unary.operator == Kind::ExclamationToken {
            return trimmed_text(file, unary.operand).to_owned();
        }
    }
    let text = trimmed_text(file, inner);
    if should_add_parentheses_to_unary_argument(inner) {
        format!("!({text})")
    } else {
        format!("!{text}")
    }
}

fn is_labeled_function_declaration(node: P<Node>) -> bool {
    if node.kind() != Kind::LabeledStatement {
        return false;
    }
    let body = node.as_labeled_statement().statement;
    body.kind() == Kind::FunctionDeclaration || is_labeled_function_declaration(body)
}

fn short_body_fix(file: P<SourceFile>, guard: P<Node>, statements: &[P<Node>]) -> Vec<Fix> {
    let statement = guard.as_if_statement();
    let last = if statement.else_statement.is_some() {
        guard
    } else {
        statements[statements.len() - 1]
    };
    let guard_range = trimmed_range(file, guard);
    let last_range = trimmed_range(file, last);
    let fix_range = Range { pos: guard_range.pos, end: last_range.end };
    let parent_end = trimmed_range(file, guard.parent().expect("guard has parent")).end - 1;
    if has_comment_in_range(file, fix_range)
        || has_comment_in_range(file, Range { pos: last_range.end, end: parent_end })
    {
        return Vec::new();
    }
    let condition = short_body_negated_text(file, statement.expression);
    if let Some(else_stmt) = statement.else_statement
        && else_stmt.kind() == Kind::Block
    {
        return vec![Fix {
            range: fix_range,
            text: format!("if ({condition}) {}", trimmed_text(file, else_stmt)),
        }];
    }
    for &s in statements {
        if is_block_scoped_declaration(s)
            || is_labeled_function_declaration(s)
            || has_multiline_token(file, s)
        {
            return Vec::new();
        }
    }
    let indent = line_indent(file, guard_range.pos);
    let body_indent = format!("{indent}{}", indent_unit(file));
    let body_start = trimmed_range(file, statements[0]).pos;
    let body_end = trimmed_range(file, statements[statements.len() - 1]).end;
    let body_text = reindent_text(
        &file.text()[body_start as usize..body_end as usize],
        line_indent(file, body_start),
        &body_indent,
    );
    let lb = linebreak(file);
    vec![Fix {
        range: fix_range,
        text: format!("if ({condition}) {{{lb}{body_indent}{body_text}{lb}{indent}}}"),
    }]
}

// A trailing guard whose wrapped remainder is short.
fn short_body_problem(
    block: P<Node>,
    check_short_bodies: bool,
    maximum_statements: usize,
) -> Option<(P<Node>, Vec<P<Node>>)> {
    if !check_short_bodies || maximum_statements == 0 {
        return None;
    }
    let body = block.as_block().statements.nodes();
    let guard_index = body.iter().rposition(|&stmt| is_exit_guard(Some(stmt)))?;
    let guard = body[guard_index];
    let guard_statement = guard.as_if_statement();
    let previous = body[..guard_index]
        .iter()
        .rev()
        .copied()
        .find(|&stmt| stmt.kind() != Kind::EmptyStatement);
    if (guard_statement.else_statement.is_some() && guard_index != body.len() - 1)
        || is_exit_guard(previous)
    {
        return None;
    }
    let statements = match guard_statement.else_statement {
        Some(else_stmt) => statements_of(else_stmt),
        None => body[guard_index + 1..].to_vec(),
    };
    let count = statements.iter().filter(|&&s| s.kind() != Kind::EmptyStatement).count();
    if count == 0 || count > maximum_statements {
        return None;
    }
    Some((guard, statements))
}

impl Rule for UnicornPreferEarlyReturn {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(
            listener,
            Listener::Enter(
                Kind::FunctionDeclaration
                    | Kind::FunctionExpression
                    | Kind::ArrowFunction
                    | Kind::MethodDeclaration
                    | Kind::Constructor
                    | Kind::GetAccessor
                    | Kind::SetAccessor
            )
        )
    }

    fn visit(&mut self, _listener: Listener, node: P<Node>, context: &mut RuleContext<'_>) {
        let Some(body) = node.body() else {
            return;
        };
        if body.kind() != Kind::Block {
            return;
        }
        let statements = body.as_block().statements.nodes();
        let Some(&statement) = statements.last() else {
            return;
        };
        let file = context.source_file;
        if statement.kind() != Kind::IfStatement
            || statement.as_if_statement().else_statement.is_some()
            || consequent_statement_count(statement) <= self.maximum_statements
        {
            let Some((guard, short_statements)) =
                short_body_problem(body, self.check_short_bodies, self.maximum_statements)
            else {
                return;
            };
            context.report_node_with_fixes(
                guard,
                RuleMessage {
                    id: SHORT_BODY_ID.into(),
                    description:
                        "Prefer conditional wrapping over an early return for a short body."
                            .into(),
                    help: String::new(),
                },
                || short_body_fix(file, guard, &short_statements),
            );
            return;
        }

        let can_rewrite = can_rewrite_to_early_exit(file, context.checker, statement);
        let if_range = trimmed_range(file, statement);
        let closing_brace = trimmed_range(file, body).end - 1;
        let has_comment_after =
            has_comment_in_range(file, Range { pos: if_range.end, end: closing_brace });
        let message = RuleMessage {
            id: MESSAGE_ID.into(),
            description: "Prefer an early return over wrapping the remainder of the function body in an `if` statement.".into(),
            help: String::new(),
        };

        let has_fix = can_rewrite && !has_comment_after;
        let fixes = if context.options.fix && has_fix {
            vec![Fix {
                range: if_range,
                text: early_exit_replacement(
                    file,
                    statement,
                    &negated_if_condition_text(file, statement),
                ),
            }]
        } else {
            Vec::new()
        };

        let suggestions = if context.options.fix_suggestions {
            if has_fix {
                opposite_comparison_condition(file, statement).map_or_else(Vec::new, |condition| {
                    vec![Suggestion {
                        message: RuleMessage {
                            id: OPPOSITE_COMPARISON_ID.into(),
                            description: "Rewrite to an early return using the opposite comparison (changes behavior for NaN and values coerced to NaN).".into(),
                            help: String::new(),
                        },
                        fixes: vec![Fix {
                            range: if_range,
                            text: early_exit_replacement(file, statement, &condition),
                        }],
                    }]
                })
            } else if can_rewrite {
                vec![Suggestion {
                    message: RuleMessage {
                        id: SUGGESTION_ID.into(),
                        description: "Rewrite to an early return.".into(),
                        help: String::new(),
                    },
                    fixes: vec![Fix {
                        range: if_range,
                        text: early_exit_replacement(
                            file,
                            statement,
                            &negated_if_condition_text(file, statement),
                        ),
                    }],
                }]
            } else {
                Vec::new()
            }
        } else {
            Vec::new()
        };

        context.report_diagnostic(Diagnostic {
            range: Some(if_range),
            message,
            fixes,
            suggestions,
            ..Default::default()
        });
    }
}
