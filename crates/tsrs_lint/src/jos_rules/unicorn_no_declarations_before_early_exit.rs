//! Port of `J-Floor/tsgolint`'s `internal/rules/unicorn_no_declarations_before_early_exit/unicorn_no_declarations_before_early_exit.go`.
//!
//! Disallow declarations before conditional early exits when they are only used after the exit.

use rustc_hash::FxHashSet;
use tsrs_ast::{
    self as ast, Kind, ModifierFlags, Node, NodeFlags, SourceFile, Symbol, SymbolFlags,
};
use tsrs_checker::Checker;
use tsrs_core::P;

use super::shared::unicorn_shared::{
    Token, contains_node, contains_node_skipping, has_comment_in_range, is_function, is_literal,
    is_process_exit_call, symbol_of_identifier, tokens, trimmed_range, trimmed_text, unparen,
};
use crate::protocol::{Diagnostic, Fix, Range, RuleMessage};
use crate::rule::{Listener, Rule, RuleContext};

const MESSAGE_ID: &str = "no-declarations-before-early-exit";

#[derive(Default)]
pub struct UnicornNoDeclarationsBeforeEarlyExit;

// Every path through the branch leaves the enclosing code.
fn branch_always_exits(checker: &mut Checker, node: P<Node>) -> bool {
    exits_node(checker, node, true)
}

// A `break` counts as an exit only when it leaves the branch itself, not the switch a clause is in.
fn exits_node(checker: &mut Checker, node: P<Node>, break_exits: bool) -> bool {
    match node.kind() {
        Kind::ReturnStatement | Kind::ThrowStatement | Kind::ContinueStatement => true,
        Kind::BreakStatement => break_exits,
        Kind::Block => exits_list(checker, node.as_block().statements.nodes(), break_exits),
        Kind::ExpressionStatement => {
            is_process_exit_call(node.as_expression_statement().expression, checker)
        }
        Kind::IfStatement => {
            let statement = node.as_if_statement();
            if let Some(value) = static_condition(checker, statement.expression) {
                if value {
                    return exits_node(checker, statement.then_statement, break_exits);
                }
                return statement
                    .else_statement
                    .is_some_and(|else_stmt| exits_node(checker, else_stmt, break_exits));
            }
            statement.else_statement.is_some_and(|else_stmt| {
                exits_node(checker, statement.then_statement, break_exits)
                    && exits_node(checker, else_stmt, break_exits)
            })
        }
        Kind::LabeledStatement => {
            let statement = node.as_labeled_statement();
            exits_node(checker, statement.statement, break_exits)
                && !contains_labeled_break(statement.statement, statement.label.text())
        }
        Kind::WhileStatement => {
            let loop_stmt = node.as_while_statement();
            is_statically_true(checker, loop_stmt.expression)
                && !contains_break(loop_stmt.statement())
        }
        Kind::DoStatement => {
            let loop_stmt = node.as_do_statement();
            if is_statically_true(checker, loop_stmt.expression) {
                return !contains_break(loop_stmt.statement());
            }
            exits_node(checker, loop_stmt.statement(), false)
                && !contains_break(loop_stmt.statement())
                && !contains_continue(loop_stmt.statement())
        }
        Kind::ForStatement => {
            let loop_stmt = node.as_for_statement();
            loop_stmt.condition.is_none_or(|c| is_statically_true(checker, c))
                && !contains_break(loop_stmt.statement())
        }
        Kind::TryStatement => {
            let statement = node.as_try_statement();
            if statement
                .finally_block
                .is_some_and(|finally_block| exits_node(checker, finally_block, break_exits))
            {
                return true;
            }
            if !exits_node(checker, statement.try_block, break_exits) {
                return false;
            }
            // Without a throwable point in the try block, the catch clause is unreachable.
            statement.catch_clause.is_none_or(|catch_clause| {
                !may_throw(checker, statement.try_block)
                    || exits_node(checker, catch_clause.as_catch_clause().block, break_exits)
            })
        }
        Kind::SwitchStatement => switch_exits(
            checker,
            node.as_switch_statement().case_block.as_case_block().clauses.nodes(),
        ),
        _ => false,
    }
}

// Every entry into the switch leaves it. A clause without an exit falls through into the next one.
fn switch_exits(checker: &mut Checker, clauses: &[P<Node>]) -> bool {
    if !clauses.iter().any(|&clause| clause.kind() == Kind::DefaultClause) {
        return false;
    }
    let mut falls_through_exits = false;
    for (index, &clause) in clauses.iter().enumerate().rev() {
        let statements = clause.statements();
        if exits_list(checker, statements, false) {
            falls_through_exits = true;
        } else if contains_break_in(statements) {
            falls_through_exits = false;
        } else {
            // Nothing in the clause leaves it: control continues into the next clause.
            falls_through_exits = falls_through_exits && index < clauses.len() - 1;
        }
        if !falls_through_exits {
            return false;
        }
    }
    true
}

// A `break` in the clause statements that leaves the switch.
fn contains_break_in(statements: &[P<Node>]) -> bool {
    statements.iter().any(|&statement| contains_break(statement))
}

// Truthiness of a literal, or of a `const` bound to a literal, when it is known.
fn static_condition(checker: &mut Checker, node: P<Node>) -> Option<bool> {
    let node = unparen(node);
    if node.kind() == Kind::Identifier {
        let symbol = symbol_of_identifier(checker, node)?;
        let decl = symbol.value_declaration()?;
        if decl.kind() != Kind::VariableDeclaration {
            return None;
        }
        let parent = decl.parent()?;
        if !parent.flags().intersects(NodeFlags::Const) {
            return None;
        }
        let init = decl.as_variable_declaration().initializer()?;
        return literal_truthiness(init);
    }
    literal_truthiness(node)
}

fn literal_truthiness(node: P<Node>) -> Option<bool> {
    let node = unparen(node);
    match node.kind() {
        Kind::TrueKeyword => Some(true),
        Kind::FalseKeyword | Kind::NullKeyword => Some(false),
        Kind::NumericLiteral => node.text().parse::<f64>().ok().map(|v| v != 0.0),
        Kind::StringLiteral => Some(!node.text().is_empty()),
        _ => None,
    }
}

fn is_statically_true(checker: &mut Checker, node: P<Node>) -> bool {
    static_condition(checker, node) == Some(true)
}

// A `break` that leaves the loop or switch the body belongs to, outside nested functions.
fn contains_break(body: P<Node>) -> bool {
    jump_leaves(body, Kind::BreakStatement, false, is_loop_or_switch)
}

// A `continue` that targets the loop the body belongs to.
fn contains_continue(body: P<Node>) -> bool {
    jump_leaves(body, Kind::ContinueStatement, false, is_loop_node)
}

// An unlabeled jump of the kind that is not absorbed by a nested boundary. A labeled jump is treated as leaving.
fn jump_leaves(node: P<Node>, kind: Kind, nested: bool, boundary: fn(P<Node>) -> bool) -> bool {
    if node.kind() == kind && (node.label().is_some() || !nested) {
        return true;
    }
    if is_function(node) {
        return false;
    }
    let child_nested = nested || boundary(node);
    let mut found = false;
    node.for_each_child(&mut |child| {
        if jump_leaves(child, kind, child_nested, boundary) {
            found = true;
        }
        found
    });
    found
}

fn is_loop_node(node: P<Node>) -> bool {
    ast::is_iteration_statement(node, false)
}

fn is_loop_or_switch(node: P<Node>) -> bool {
    is_loop_node(node) || node.kind() == Kind::SwitchStatement
}

// A `break` with the label, outside nested functions.
fn contains_labeled_break(body: P<Node>, label: &str) -> bool {
    contains_node_skipping(
        body,
        &mut |child| {
            child.kind() == Kind::BreakStatement
                && child.label().is_some_and(|l| l.text() == label)
        },
        &mut is_function,
    )
}

// The block has a point ESLint's code path analysis treats as throwable.
fn may_throw(checker: &mut Checker, block: P<Node>) -> bool {
    contains_node_skipping(
        block,
        &mut |child| match child.kind() {
            Kind::CallExpression
            | Kind::NewExpression
            | Kind::PropertyAccessExpression
            | Kind::ElementAccessExpression
            | Kind::ThrowStatement => true,
            Kind::Identifier => {
                is_reference_identifier(child) && symbol_of_identifier(checker, child).is_some()
            }
            _ => false,
        },
        &mut is_function,
    )
}

// An identifier in expression position, not a declared name or a property name.
fn is_reference_identifier(node: P<Node>) -> bool {
    let Some(parent) = node.parent() else {
        return false;
    };
    match parent.kind() {
        Kind::BreakStatement
        | Kind::ContinueStatement
        | Kind::LabeledStatement
        | Kind::CatchClause => false,
        Kind::PropertyAccessExpression
        | Kind::VariableDeclaration
        | Kind::Parameter
        | Kind::BindingElement
        | Kind::FunctionDeclaration
        | Kind::ClassDeclaration => parent.name() != Some(node),
        _ => true,
    }
}

fn exits_list(checker: &mut Checker, statements: &[P<Node>], break_exits: bool) -> bool {
    statements.iter().any(|&statement| exits_node(checker, statement, break_exits))
}

// An `if` where exactly one branch always exits.
fn is_guard_statement(checker: &mut Checker, node: P<Node>) -> bool {
    if node.kind() != Kind::IfStatement {
        return false;
    }
    let statement = node.as_if_statement();
    let consequent_exits = branch_always_exits(checker, statement.then_statement);
    let alternate_exits = statement
        .else_statement
        .is_some_and(|else_stmt| branch_always_exits(checker, else_stmt));
    consequent_exits != alternate_exits
}

fn is_let_or_const_statement(node: P<Node>) -> bool {
    if node.kind() != Kind::VariableStatement
        || ast::has_syntactic_modifier(node, ModifierFlags::Export)
    {
        return false;
    }
    let flags = node.as_variable_statement().declaration_list.flags();
    flags.intersects(NodeFlags::Let | NodeFlags::Const)
        && !flags.intersects(NodeFlags::Using)
        && !ast::has_syntactic_modifier(node, ModifierFlags::Ambient)
}

// `useFoo(...)` or `React.useFoo(...)`.
fn is_react_hook_call(node: Option<P<Node>>) -> bool {
    let Some(node) = node else {
        return false;
    };
    if node.kind() != Kind::CallExpression {
        return false;
    }
    let callee = unparen(node.as_call_expression().expression);
    if callee.kind() == Kind::Identifier {
        return is_react_hook_name(callee.text());
    }
    if callee.kind() != Kind::PropertyAccessExpression {
        return false;
    }
    let access = callee.as_property_access_expression();
    if access.question_dot_token().is_some() {
        return false;
    }
    let object = access.expression;
    let name = access.name();
    object.kind() == Kind::Identifier
        && object.text().as_bytes().first().is_some_and(u8::is_ascii_uppercase)
        && name.kind() == Kind::Identifier
        && is_react_hook_name(name.text())
}

fn is_react_hook_name(name: &str) -> bool {
    name == "use"
        || name
            .strip_prefix("use")
            .and_then(|rest| rest.as_bytes().first())
            .is_some_and(|&b| b == b'_' || b.is_ascii_uppercase() || b.is_ascii_digit())
}

// `await`, `yield`, or `for await`, outside nested functions.
fn contains_suspension_point(node: P<Node>) -> bool {
    contains_node_skipping(
        node,
        &mut |child| {
            matches!(child.kind(), Kind::AwaitExpression | Kind::YieldExpression)
                || (child.kind() == Kind::ForOfStatement
                    && child.as_for_in_or_of_statement().await_modifier.is_some())
        },
        &mut is_function,
    )
}

// Calls, construction, assignment, update, delete, tagged templates and suspension points.
fn has_side_effect(node: P<Node>) -> bool {
    contains_node_skipping(
        node,
        &mut |child| match child.kind() {
            Kind::CallExpression
            | Kind::NewExpression
            | Kind::TaggedTemplateExpression
            | Kind::AwaitExpression
            | Kind::YieldExpression
            | Kind::DeleteExpression
            | Kind::PostfixUnaryExpression => true,
            Kind::BinaryExpression => {
                ast::is_assignment_operator(child.as_binary_expression().operator_token.kind())
            }
            Kind::PrefixUnaryExpression => matches!(
                child.as_prefix_unary_expression().operator,
                Kind::PlusPlusToken | Kind::MinusMinusToken
            ),
            _ => false,
        },
        &mut is_function,
    )
}

// Nothing, a literal, or a template without substitutions.
fn is_simple_initializer(node: Option<P<Node>>) -> bool {
    node.is_none_or(|n| is_literal(n) || n.kind() == Kind::NoSubstitutionTemplateLiteral)
}

// Variable an identifier reads or writes. An export specifier's local name refers to the local binding.
fn referenced_symbol(checker: &mut Checker, node: P<Node>) -> Option<P<Symbol>> {
    if let Some(parent) = node.parent()
        && parent.kind() == Kind::ExportSpecifier
    {
        let local = parent.property_name().or_else(|| parent.name());
        if local == Some(node) {
            return checker.get_export_specifier_local_target_symbol(parent);
        }
    }
    symbol_of_identifier(checker, node)
}

// A binding, not a property or method, so `a.size` and `b.size` do not share a variable.
fn is_variable_symbol(symbol: P<Symbol>) -> bool {
    symbol.flags().intersects(
        SymbolFlags::Variable
            | SymbolFlags::Function
            | SymbolFlags::Class
            | SymbolFlags::Enum
            | SymbolFlags::ValueModule
            | SymbolFlags::Alias,
    )
}

// The two nodes read a common variable.
fn has_common_referenced_variable(checker: &mut Checker, node_a: P<Node>, node_b: P<Node>) -> bool {
    let mut in_b = FxHashSet::default();
    contains_node(node_b, &mut |child| {
        if child.kind() == Kind::Identifier
            && let Some(symbol) = referenced_symbol(checker, child)
            && is_variable_symbol(symbol)
        {
            in_b.insert(symbol);
        }
        false
    });
    contains_node(node_a, &mut |child| {
        child.kind() == Kind::Identifier
            && referenced_symbol(checker, child)
                .is_some_and(|symbol| is_variable_symbol(symbol) && in_b.contains(&symbol))
    })
}

fn is_in_function_declaration(reference: P<Node>, container: P<Node>) -> bool {
    let mut current = reference.parent();
    while let Some(ancestor) = current {
        if ancestor == container {
            break;
        }
        if ancestor.kind() == Kind::FunctionDeclaration {
            return true;
        }
        current = ancestor.parent();
    }
    false
}

// Identifiers in `container` that resolve to `symbol`, except `declaration_name` itself.
fn references(
    checker: &mut Checker,
    container: P<Node>,
    symbol: P<Symbol>,
    declaration_name: P<Node>,
) -> Vec<P<Node>> {
    fn visit(
        checker: &mut Checker,
        node: P<Node>,
        symbol: P<Symbol>,
        declaration_name: P<Node>,
        found: &mut Vec<P<Node>>,
    ) {
        if node.kind() == Kind::Identifier
            && node != declaration_name
            && referenced_symbol(checker, node) == Some(symbol)
        {
            let mut in_type_query = false;
            let mut ancestor = node.parent();
            while let Some(a) = ancestor {
                if a.kind() == Kind::TypeQuery {
                    in_type_query = true;
                    break;
                }
                ancestor = a.parent();
            }
            if !in_type_query {
                found.push(node);
            }
        }
        node.for_each_child(&mut |child| {
            visit(checker, child, symbol, declaration_name, found);
            false
        });
    }
    let mut found = Vec::new();
    visit(checker, container, symbol, declaration_name, &mut found);
    found
}

struct Problem {
    node: P<Node>,
    fixes: Vec<Fix>,
}

fn fix_for(
    file: P<SourceFile>,
    container: P<Node>,
    declaration: P<Node>,
    guard: P<Node>,
    declaration_index: usize,
    guard_index: usize,
) -> Vec<Fix> {
    let declaration_list =
        declaration.as_variable_statement().declaration_list.as_variable_declaration_list();
    let declarations = declaration_list.declarations.nodes();
    if guard_index != declaration_index + 1 || declarations.len() != 1 {
        return Vec::new();
    }
    if !is_simple_initializer(declarations[0].as_variable_declaration().initializer()) {
        return Vec::new();
    }
    let declaration_range = trimmed_range(file, declaration);
    let guard_range = trimmed_range(file, guard);
    if has_comment_in_range(file, declaration_range) {
        return Vec::new();
    }
    let container_pos = container.pos().expect_source("lint nodes are parsed source nodes");
    let container_end = container.end().expect_source("lint nodes are parsed source nodes");
    let before = tokens(file, container_pos, declaration_range.pos);
    if before.last().copied().is_some_and(Token::is_comment) {
        return Vec::new();
    }
    let after = tokens(file, guard_range.end, container_end);
    if after.first().copied().is_some_and(Token::is_comment) {
        return Vec::new();
    }
    if has_comment_in_range(file, Range { pos: declaration_range.end, end: guard_range.pos }) {
        return Vec::new();
    }
    let text = file.text();
    let separator = &text[declaration_range.end as usize..guard_range.pos as usize];
    let replacement =
        format!("{}{separator}{}", trimmed_text(file, guard), trimmed_text(file, declaration));
    vec![Fix {
        range: Range { pos: declaration_range.pos, end: guard_range.end },
        text: replacement,
    }]
}

fn problem_for(
    checker: &mut Checker,
    file: P<SourceFile>,
    container: P<Node>,
    statements: &[P<Node>],
    declaration_index: usize,
    guard_index: usize,
    declarator: P<Node>,
) -> Option<Problem> {
    let var_decl = declarator.as_variable_declaration();
    let name = var_decl.name();
    if name.kind() != Kind::Identifier {
        return None;
    }
    let initializer = var_decl.initializer();
    if is_react_hook_call(initializer) {
        return None;
    }
    if initializer.is_some_and(contains_suspension_point) {
        return None;
    }
    let guard = statements[guard_index];
    if guard_index > declaration_index + 1 && !is_simple_initializer(initializer) {
        return None;
    }
    if let Some(init) = initializer
        && has_common_referenced_variable(checker, init, guard)
        && (has_side_effect(init) || has_side_effect(guard.as_if_statement().expression))
    {
        return None;
    }
    let symbol = checker.get_symbol_at_location_exported(name)?;
    let refs = references(checker, container, symbol, name);
    if refs.is_empty() {
        return None;
    }
    let guard_end = trimmed_range(file, guard).end;
    if refs.iter().any(|&r| trimmed_range(file, r).pos < guard_end) {
        return None;
    }
    if refs.iter().any(|&r| is_in_function_declaration(r, container)) {
        for &statement in &statements[declaration_index + 1..=guard_index] {
            if contains_node(statement, &mut |child| {
                matches!(
                    child.kind(),
                    Kind::CallExpression
                        | Kind::NewExpression
                        | Kind::TaggedTemplateExpression
                )
            }) {
                return None;
            }
        }
    }
    let declaration = statements[declaration_index];
    Some(Problem {
        node: name,
        fixes: fix_for(file, container, declaration, guard, declaration_index, guard_index),
    })
}

fn process_statement_list(
    checker: &mut Checker,
    file: P<SourceFile>,
    container: P<Node>,
    statements: &[P<Node>],
) -> Vec<Problem> {
    let mut problems = Vec::new();
    for (declaration_index, &declaration) in statements.iter().enumerate() {
        if declaration_index > 0 && exits_node(checker, statements[declaration_index - 1], true) {
            break;
        }
        if !is_let_or_const_statement(declaration) {
            continue;
        }
        // The first guard after the declaration; a statement that always exits makes
        // the ones after it unreachable, which the upstream does not report.
        let mut guard_index = None;
        for (index, &stmt) in statements.iter().enumerate().skip(declaration_index + 1) {
            if is_guard_statement(checker, stmt) {
                guard_index = Some(index);
                break;
            }
            if exits_node(checker, stmt, true) {
                break;
            }
        }
        let Some(guard_index) = guard_index else {
            continue;
        };
        for &declarator in declaration
            .as_variable_statement()
            .declaration_list
            .as_variable_declaration_list()
            .declarations
            .nodes()
        {
            if let Some(p) = problem_for(
                checker,
                file,
                container,
                statements,
                declaration_index,
                guard_index,
                declarator,
            ) {
                problems.push(p);
            }
        }
    }
    problems
}

// An earlier statement in the block or in an enclosing statement list always exits.
fn is_unreachable(checker: &mut Checker, node: P<Node>) -> bool {
    let mut child = node;
    while let Some(parent) = child.parent() {
        let siblings: &[P<Node>] = match parent.kind() {
            Kind::Block => parent.as_block().statements.nodes(),
            Kind::SourceFile => parent.as_source_file().statements.nodes(),
            Kind::CaseClause | Kind::DefaultClause => parent.statements(),
            _ => {
                child = parent;
                continue;
            }
        };
        for &sibling in siblings {
            if sibling == child {
                break;
            }
            if exits_node(checker, sibling, true) {
                return true;
            }
        }
        child = parent;
    }
    false
}

// Declared name's range; a name with a type annotation spans the annotation too, as ESTree's loc does.
fn report_range(file: P<SourceFile>, identifier: P<Node>) -> Range {
    let rng = trimmed_range(file, identifier);
    if let Some(parent) = identifier.parent()
        && parent.kind() == Kind::VariableDeclaration
        && parent.name() == Some(identifier)
        && let Some(type_node) = parent.type_node()
    {
        return Range { pos: rng.pos, end: trimmed_range(file, type_node).end };
    }
    rng
}

fn report(context: &mut RuleContext<'_>, mut problems: Vec<Problem>) {
    problems.sort_by_key(|p| p.node.pos());
    let file = context.source_file;
    let apply_fix = context.options.fix;
    for p in problems {
        let fixes = if apply_fix { p.fixes } else { Vec::new() };
        context.report_diagnostic(Diagnostic {
            range: Some(report_range(file, p.node)),
            message: RuleMessage {
                id: MESSAGE_ID.into(),
                description: "Move this declaration after the early exit.".into(),
                help: String::new(),
            },
            fixes,
            ..Default::default()
        });
    }
}

impl Rule for UnicornNoDeclarationsBeforeEarlyExit {
    fn initialize(&mut self, context: &mut RuleContext<'_>) {
        let file = context.source_file;
        let problems = process_statement_list(
            context.checker,
            file,
            file.as_node(),
            file.statements().nodes(),
        );
        report(context, problems);
    }

    fn listens_to(&self, listener: Listener) -> bool {
        matches!(listener, Listener::Enter(Kind::Block))
    }

    fn visit(&mut self, _listener: Listener, node: P<Node>, context: &mut RuleContext<'_>) {
        if node.parent().is_some_and(|p| p.kind() == Kind::ClassStaticBlockDeclaration) {
            return;
        }
        if is_unreachable(context.checker, node) {
            return;
        }
        let file = context.source_file;
        let problems = process_statement_list(
            context.checker,
            file,
            node,
            node.as_block().statements.nodes(),
        );
        report(context, problems);
    }
}
