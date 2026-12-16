//! Port of `J-Floor/tsgolint`'s `internal/rules/unicorn_prefer_combined_guards/unicorn_prefer_combined_guards.go`.
//!
//! Prefer combining consecutive guards with identical exit statements.

use tsrs_ast::{self as ast, Kind, Node, SourceFile};
use tsrs_checker::Checker;
use tsrs_core::P;
use tsrs_core::json::Value;

use super::shared::unicorn_shared::{
    contains_node, has_comment_in_range, is_process_exit_call, trimmed_range, trimmed_text,
    unparen, unwrap_expression,
};
use crate::protocol::{Fix, Range, RuleMessage};
use crate::rule::{Listener, Rule, RuleContext};

const MESSAGE_ID: &str = "prefer-combined-guards";

pub struct UnicornPreferCombinedGuards {
    check_compound_conditions: bool,
    check_multi_statement_bodies: bool,
}

impl UnicornPreferCombinedGuards {
    pub fn new(options: &Value) -> Result<Self, String> {
        let mut check_compound_conditions = false;
        let mut check_multi_statement_bodies = false;
        match options {
            Value::Null => {}
            Value::Object(map) => {
                if let Some(raw) = map.get("checkCompoundConditions") {
                    match raw {
                        Value::Null => {}
                        Value::Bool(b) => check_compound_conditions = *b,
                        _ => {
                            return Err(
                                "unicorn-prefer-combined-guards: checkCompoundConditions must be a boolean"
                                    .into(),
                            );
                        }
                    }
                }
                if let Some(raw) = map.get("checkMultiStatementBodies") {
                    match raw {
                        Value::Null => {}
                        Value::Bool(b) => check_multi_statement_bodies = *b,
                        _ => {
                            return Err(
                                "unicorn-prefer-combined-guards: checkMultiStatementBodies must be a boolean"
                                    .into(),
                            );
                        }
                    }
                }
            }
            _ => {
                return Err("unicorn-prefer-combined-guards: options must be an object".into());
            }
        }
        Ok(Self { check_compound_conditions, check_multi_statement_bodies })
    }
}

// Statements of an `if` without `else` whose last statement exits, or `None`.
fn guard_statements(
    node: Option<P<Node>>,
    checker: &mut Checker,
    check_multi: bool,
) -> Option<Vec<P<Node>>> {
    let node = node?;
    if node.kind() != Kind::IfStatement || node.as_if_statement().else_statement.is_some() {
        return None;
    }
    let consequent = node.as_if_statement().then_statement;
    let statements = if consequent.kind() == Kind::Block {
        consequent.as_block().statements.nodes().to_vec()
    } else {
        vec![consequent]
    };
    if statements.is_empty() || (statements.len() > 1 && !check_multi) {
        return None;
    }
    let exit = *statements.last()?;
    match exit.kind() {
        Kind::ReturnStatement
        | Kind::ThrowStatement
        | Kind::BreakStatement
        | Kind::ContinueStatement => Some(statements),
        Kind::ExpressionStatement
            if is_process_exit_call(exit.as_expression_statement().expression, checker) =>
        {
            Some(statements)
        }
        _ => None,
    }
}

// Node ESTree reads as `expression ?? argument ?? label`.
fn exit_value(exit: P<Node>) -> Option<P<Node>> {
    match exit.kind() {
        Kind::ReturnStatement => exit.as_return_statement().expression(),
        Kind::ThrowStatement => Some(exit.as_throw_statement().expression()),
        Kind::BreakStatement | Kind::ContinueStatement => exit.label(),
        Kind::ExpressionStatement => Some(exit.as_expression_statement().expression),
        _ => None,
    }
}

fn exit_text(file: P<SourceFile>, exit: P<Node>) -> &'static str {
    exit_value(exit).map_or("", |value| trimmed_text(file, unparen(value)))
}

// `node` is the name a declaration, binding, property key or import/export specifier introduces.
fn is_declaration_name(parent: P<Node>, node: P<Node>) -> bool {
    match parent.kind() {
        Kind::BreakStatement | Kind::ContinueStatement | Kind::LabeledStatement => {
            parent.label() == Some(node)
        }
        Kind::ImportSpecifier | Kind::ExportSpecifier | Kind::BindingElement => {
            parent.name() == Some(node) || parent.property_name() == Some(node)
        }
        Kind::PropertyAccessExpression
        | Kind::PropertyAssignment
        | Kind::JsxAttribute
        | Kind::PropertyDeclaration
        | Kind::MethodDeclaration
        | Kind::PropertySignature
        | Kind::MethodSignature
        | Kind::ImportClause
        | Kind::NamespaceImport
        | Kind::TypeAliasDeclaration
        | Kind::TypeParameter
        | Kind::EnumMember
        | Kind::Parameter
        | Kind::FunctionDeclaration
        | Kind::FunctionExpression
        | Kind::ClassDeclaration
        | Kind::ClassExpression
        | Kind::VariableDeclaration => parent.name() == Some(node),
        _ => false,
    }
}

fn is_reference_identifier(node: P<Node>) -> bool {
    node.kind() == Kind::Identifier
        && node.parent().is_some_and(|parent| !is_declaration_name(parent, node))
}

// A name inside a JSX tag (ESTree `JSXIdentifier`), but not an attribute name.
fn is_jsx_tag_identifier(node: P<Node>) -> bool {
    let mut child = node;
    let mut current = node.parent();
    while let Some(parent) = current {
        match parent.kind() {
            Kind::PropertyAccessExpression => {
                child = parent;
                current = parent.parent();
            }
            Kind::JsxOpeningElement | Kind::JsxSelfClosingElement | Kind::JsxClosingElement => {
                return parent.tag_name() == child;
            }
            _ => return false,
        }
    }
    false
}

fn is_type_compared_node(node: P<Node>) -> bool {
    match node.kind() {
        Kind::PropertyAccessExpression | Kind::ElementAccessExpression | Kind::ThisKeyword => true,
        Kind::Identifier => is_reference_identifier(node) || is_jsx_tag_identifier(node),
        _ => false,
    }
}

fn child_nodes(node: P<Node>) -> Vec<P<Node>> {
    let mut children = Vec::new();
    node.for_each_child(&mut |child| {
        children.push(unparen(child));
        false
    });
    children
}

// Walks both trees in step: each reference or member access must have the same checker type
// at the same position in the two guards.
fn has_same_reference_types(checker: &mut Checker, previous: P<Node>, node: P<Node>) -> bool {
    let previous = unparen(previous);
    let node = unparen(node);
    if is_type_compared_node(node)
        && checker.get_type_at_location(previous) != checker.get_type_at_location(node)
    {
        return false;
    }
    let previous_children = child_nodes(previous);
    let children = child_nodes(node);
    if previous_children.len() != children.len() {
        return false;
    }
    for (prev_child, child) in previous_children.into_iter().zip(children) {
        if !has_same_reference_types(checker, prev_child, child) {
            return false;
        }
    }
    true
}

fn is_narrowing_preserved(
    checker: &mut Checker,
    previous_statements: &[P<Node>],
    statements: &[P<Node>],
) -> bool {
    for (&prev, &stmt) in previous_statements.iter().zip(statements) {
        if !has_same_reference_types(checker, prev, stmt) {
            return false;
        }
    }
    true
}

fn is_tagged_template(node: P<Node>) -> bool {
    node.kind() == Kind::TaggedTemplateExpression
}

// An exit whose arguments contain a tagged template is never combined.
fn exit_is_unsafe(exit: P<Node>) -> bool {
    if exit.kind() == Kind::ExpressionStatement {
        let expr = exit.as_expression_statement().expression;
        return expr
            .as_call_expression()
            .arguments
            .nodes()
            .iter()
            .any(|&arg| contains_node(arg, &mut is_tagged_template));
    }
    exit_value(exit).is_some_and(|value| contains_node(value, &mut is_tagged_template))
}

fn can_combine_bodies(file: P<SourceFile>, previous: &[P<Node>], statements: &[P<Node>]) -> bool {
    if previous.len() != statements.len() {
        return false;
    }
    for (&stmt, &prev) in statements[..statements.len() - 1].iter().zip(previous) {
        if trimmed_text(file, stmt) != trimmed_text(file, prev)
            || contains_node(stmt, &mut is_tagged_template)
        {
            return false;
        }
    }
    true
}

// A condition that can be joined with `||` without parentheses changing its meaning.
fn is_simple_condition(node: P<Node>, allow_logical_or: bool) -> bool {
    let node = unwrap_expression(node);
    match node.kind() {
        Kind::BinaryExpression => {
            let binary = node.as_binary_expression();
            let operator = binary.operator_token.kind();
            match operator {
                Kind::BarBarToken => {
                    allow_logical_or
                        && is_simple_condition(binary.left, true)
                        && is_simple_condition(binary.right(), true)
                }
                Kind::AmpersandAmpersandToken | Kind::QuestionQuestionToken | Kind::CommaToken => {
                    false
                }
                _ if ast::is_assignment_operator(operator) => false,
                _ => true,
            }
        }
        Kind::PrefixUnaryExpression => {
            let unary = node.as_prefix_unary_expression();
            if matches!(unary.operator, Kind::PlusPlusToken | Kind::MinusMinusToken) {
                return true;
            }
            is_simple_condition(unary.operand, false)
        }
        Kind::TypeOfExpression => {
            is_simple_condition(node.as_type_of_expression().expression(), false)
        }
        Kind::VoidExpression => is_simple_condition(node.as_void_expression().expression(), false),
        Kind::DeleteExpression => {
            is_simple_condition(node.as_delete_expression().expression(), false)
        }
        Kind::AwaitExpression => {
            is_simple_condition(node.as_await_expression().expression(), false)
        }
        Kind::ConditionalExpression | Kind::ArrowFunction | Kind::YieldExpression => false,
        _ => true,
    }
}

// The child of `||` binds looser or tighter than `||`.
fn should_add_parentheses(node: P<Node>) -> bool {
    match node.kind() {
        Kind::BinaryExpression => {
            node.as_binary_expression().operator_token.kind() != Kind::BarBarToken
        }
        Kind::AwaitExpression
        | Kind::ConditionalExpression
        | Kind::ArrowFunction
        | Kind::YieldExpression => true,
        _ => false,
    }
}

fn is_typescript_wrapper(node: P<Node>) -> bool {
    matches!(
        node.kind(),
        Kind::AsExpression
            | Kind::SatisfiesExpression
            | Kind::NonNullExpression
            | Kind::TypeAssertionExpression
            | Kind::ExpressionWithTypeArguments
    )
}

// The test as a child of `||`, with the parentheses it needs.
fn condition_text(file: P<SourceFile>, test: P<Node>) -> String {
    let inner = unparen(test);
    let parenthesized = inner != test;
    if is_typescript_wrapper(inner) && !parenthesized {
        return format!("({})", trimmed_text(file, inner));
    }
    let text = trimmed_text(file, test);
    if !parenthesized && should_add_parentheses(inner) {
        return format!("({text})");
    }
    text.to_owned()
}

// The statement before `node` in its statement list.
fn previous_sibling(node: P<Node>) -> Option<P<Node>> {
    let parent = node.parent()?;
    let list: &[P<Node>] = match parent.kind() {
        Kind::SourceFile => parent.as_source_file().statements.nodes(),
        Kind::Block => parent.as_block().statements.nodes(),
        Kind::ModuleBlock => parent.as_module_block().statements.nodes(),
        Kind::CaseClause | Kind::DefaultClause => parent.statements(),
        _ => return None,
    };
    for (index, &statement) in list.iter().enumerate() {
        if statement == node && index > 0 {
            return Some(list[index - 1]);
        }
    }
    None
}

impl Rule for UnicornPreferCombinedGuards {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(listener, Listener::Enter(Kind::IfStatement))
    }

    fn visit(&mut self, _listener: Listener, node: P<Node>, context: &mut RuleContext<'_>) {
        let file = context.source_file;
        let Some(statements) =
            guard_statements(Some(node), context.checker, self.check_multi_statement_bodies)
        else {
            return;
        };
        let previous = previous_sibling(node);
        let Some(previous_statements) =
            guard_statements(previous, context.checker, self.check_multi_statement_bodies)
        else {
            return;
        };
        let previous = previous.expect("previous_statements implies previous is Some");
        let exit = statements[statements.len() - 1];
        let previous_exit = previous_statements[previous_statements.len() - 1];
        if previous_exit.kind() != exit.kind()
            || exit_text(file, previous_exit) != exit_text(file, exit)
            || exit_is_unsafe(exit)
            || !can_combine_bodies(file, &previous_statements, &statements)
            || (!self.check_compound_conditions
                && (!is_simple_condition(previous.as_if_statement().expression, true)
                    || !is_simple_condition(node.as_if_statement().expression, true)))
            || !is_narrowing_preserved(context.checker, &previous_statements, &statements)
        {
            return;
        }

        let start = trimmed_range(file, previous).pos;
        let end = trimmed_range(file, node).end;
        let prev_pos = previous.pos().expect_source("lint nodes are parsed source nodes");
        // The fix replaces everything from the first comment before the previous guard,
        // so a comment anywhere in that span withholds it.
        let message = RuleMessage {
            id: MESSAGE_ID.into(),
            description: "Combine this guard with the previous one using `||`.".into(),
            help: String::new(),
        };
        if has_comment_in_range(file, Range { pos: prev_pos, end }) {
            context.report_node(node, message);
            return;
        }

        context.report_node_with_fixes(node, message, || {
            let left = condition_text(file, previous.as_if_statement().expression);
            let right = condition_text(file, node.as_if_statement().expression);
            let text = file.text();
            let expression_end =
                node.as_if_statement()
                    .expression
                    .end()
                    .expect_source("lint nodes are parsed source nodes") as usize;
            let consequent_start =
                trimmed_range(file, node.as_if_statement().then_statement).pos as usize;
            let close_offset = text[expression_end..consequent_start]
                .find(')')
                .expect("if statement must have closing parenthesis");
            let close_end = expression_end + close_offset + 1;
            let suffix = &text[close_end..end as usize];
            vec![Fix {
                range: Range { pos: start, end },
                text: format!("if ({left} || {right}){suffix}"),
            }]
        });
    }
}
