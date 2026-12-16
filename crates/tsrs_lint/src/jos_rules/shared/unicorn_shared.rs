//! Port of `J-Floor/tsgolint`'s `internal/rules/unicorn_shared/`.
//!
//! Shared helpers for the `unicorn-*` rules ported from `eslint-plugin-unicorn`.

use std::collections::BTreeMap;

use rustc_hash::FxHashSet;
use tsrs_ast::{self as ast, Kind, ModifierFlags, Node, NodeFlags, SourceFile, Symbol};
use tsrs_checker::{Checker, Type, TypeFlags};
use tsrs_core::P;
use tsrs_scanner::Scanner;

use crate::protocol::Range;
use crate::rule::trim_node_range;

/// Precedence of unary operators and `await`.
pub const PRECEDENCE_UNARY: i32 = 16;

/// Precedence of calls and optional chains.
pub const PRECEDENCE_CALL: i32 = 18;

const ITERATOR_METHODS: &[&str] = &["entries", "keys", "values"];
const ITERATOR_HELPER_METHODS: &[&str] = &["drop", "filter", "flatMap", "map", "take"];
const ITERATOR_STATIC_METHODS: &[&str] = &["concat", "from", "zip", "zipKeyed"];
const LINE_BREAK_CHARS: &[char] = &['\r', '\n', '\u{2028}', '\u{2029}'];

/// `ESTree` function types (methods, accessors, and constructors included).
pub fn is_function(node: P<Node>) -> bool {
    matches!(
        node.kind(),
        Kind::ArrowFunction
            | Kind::FunctionExpression
            | Kind::FunctionDeclaration
            | Kind::MethodDeclaration
            | Kind::Constructor
            | Kind::GetAccessor
            | Kind::SetAccessor
    )
}

/// `ESTree` loop types: `do-while`, `for-in`, `for-of`, `for`, `while`.
pub fn is_loop(node: P<Node>) -> bool {
    matches!(
        node.kind(),
        Kind::DoStatement
            | Kind::ForInStatement
            | Kind::ForOfStatement
            | Kind::ForStatement
            | Kind::WhileStatement
    )
}

/// Parents of `node`, nearest first.
pub fn ancestors(node: P<Node>) -> Vec<P<Node>> {
    let mut result = Vec::new();
    let mut current = node.parent();
    while let Some(parent) = current {
        result.push(parent);
        current = parent.parent();
    }
    result
}

/// Skips parentheses, which `ESTree` does not have.
pub fn unparen(mut node: P<Node>) -> P<Node> {
    while node.kind() == Kind::ParenthesizedExpression {
        node = node.as_parenthesized_expression().expression();
    }
    node
}

/// Strips TypeScript expression wrappers and parentheses.
pub fn unwrap_expression(mut node: P<Node>) -> P<Node> {
    loop {
        match node.kind() {
            Kind::AsExpression => node = node.as_as_expression().expression,
            Kind::SatisfiesExpression => node = node.as_satisfies_expression().expression,
            Kind::NonNullExpression => node = node.as_non_null_expression().expression(),
            Kind::TypeAssertionExpression => {
                node = node.as_type_assertion().expression;
            }
            Kind::ExpressionWithTypeArguments => {
                node = node.as_expression_with_type_arguments().expression;
            }
            Kind::ParenthesizedExpression => {
                node = node.as_parenthesized_expression().expression();
            }
            _ => return node,
        }
    }
}

/// Reports whether any comment starts inside `range`.
pub fn has_comment_in_range(file: P<SourceFile>, range: Range) -> bool {
    if range.pos >= range.end {
        return false;
    }
    let mut scanner = Scanner::new();
    scanner.set_text(file.text());
    scanner.set_skip_trivia(false);
    scanner.reset_token_state(range.pos);
    loop {
        let kind = scanner.scan();
        if kind == Kind::EndOfFile || scanner.token_start() >= range.end {
            return false;
        }
        if matches!(kind, Kind::SingleLineCommentTrivia | Kind::MultiLineCommentTrivia) {
            return true;
        }
    }
}

/// Identifier resolves to no non-`.d.ts` declaration and is not shadowed by an enclosing local scope.
pub fn is_global_reference(checker: &mut Checker, node: P<Node>) -> bool {
    let name = node.text();
    let mut ancestor = node.parent();
    while let Some(a) = ancestor {
        if let Some(data) = a.locals_container_data()
            && let Some(locals) = data.locals.get()
            && locals.has(name)
        {
            return false;
        }
        ancestor = a.parent();
    }
    let Some(symbol) = checker.get_symbol_at_location_exported(node) else {
        return true;
    };
    for &decl in symbol.declarations() {
        if let Some(sf) = ast::get_source_file_of_node(decl)
            && !sf.is_declaration_file()
        {
            return false;
        }
    }
    true
}

/// `process.exit(...)` with a global `process`, without optional chaining.
pub fn is_process_exit_call(node: P<Node>, checker: &mut Checker) -> bool {
    if node.kind() != Kind::CallExpression || is_optional(node) {
        return false;
    }
    let callee = unwrap_expression(node.as_call_expression().expression);
    if callee.kind() != Kind::PropertyAccessExpression || is_optional(callee) {
        return false;
    }
    let access = callee.as_property_access_expression();
    let object = access.expression;
    let name = access.name();
    object.kind() == Kind::Identifier
        && object.text() == "process"
        && name.kind() == Kind::Identifier
        && name.text() == "exit"
        && is_global_reference(checker, object)
}

/// Reports whether `node` or any descendant matches `predicate`.
pub fn contains_node(node: P<Node>, predicate: &mut impl FnMut(P<Node>) -> bool) -> bool {
    if predicate(node) {
        return true;
    }
    let mut found = false;
    node.for_each_child(&mut |child| {
        if contains_node(child, predicate) {
            found = true;
        }
        found
    });
    found
}

/// `contains_node` that stops descending into nodes matched by `skip`.
pub fn contains_node_skipping(
    node: P<Node>,
    predicate: &mut impl FnMut(P<Node>) -> bool,
    skip: &mut impl FnMut(P<Node>) -> bool,
) -> bool {
    if predicate(node) {
        return true;
    }
    if skip(node) {
        return false;
    }
    let mut found = false;
    node.for_each_child(&mut |child| {
        if contains_node_skipping(child, predicate, skip) {
            found = true;
        }
        found
    });
    found
}

/// Node's source text without leading trivia.
pub fn trimmed_text(file: P<SourceFile>, node: P<Node>) -> &'static str {
    let r = trimmed_range(file, node);
    &file.text()[r.pos as usize..r.end as usize]
}

/// Node's range without leading trivia.
pub fn trimmed_range(file: P<SourceFile>, node: P<Node>) -> Range {
    trim_node_range(file, node)
}

/// Optional boolean constraint mirroring `undefined` / `true` / `false`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tri {
    #[default]
    Any,
    Yes,
    No,
}

impl Tri {
    const fn matches(self, actual: bool) -> bool {
        match self {
            Self::Any => true,
            Self::Yes => actual,
            Self::No => !actual,
        }
    }
}

/// Options for `is_method_call`.
#[derive(Clone, Debug)]
pub struct MethodCall<'a> {
    pub methods: &'a [&'a str],
    pub arguments_length: Option<usize>,
    pub minimum_arguments: Option<usize>,
    pub maximum_arguments: Option<usize>,
    pub optional_call: Tri,
    pub optional_member: Tri,
    pub computed: Tri,
}

impl Default for MethodCall<'_> {
    fn default() -> Self {
        Self {
            methods: &[],
            arguments_length: None,
            minimum_arguments: None,
            maximum_arguments: None,
            optional_call: Tri::Any,
            optional_member: Tri::Any,
            computed: Tri::Any,
        }
    }
}

/// Reports `?.` on the node's own token (`a?.()`, `a?.b`, `a?.[b]`).
pub fn is_optional(node: P<Node>) -> bool {
    match node.kind() {
        Kind::CallExpression => node.as_call_expression().question_dot_token().is_some(),
        Kind::PropertyAccessExpression => {
            node.as_property_access_expression().question_dot_token().is_some()
        }
        Kind::ElementAccessExpression => {
            node.as_element_access_expression().question_dot_token().is_some()
        }
        _ => false,
    }
}

/// `ESTree`'s `isMethodCall`.
pub fn is_method_call(node: P<Node>, o: &MethodCall<'_>) -> bool {
    if node.kind() != Kind::CallExpression {
        return false;
    }
    let call = node.as_call_expression();
    let callee = unparen(call.expression);
    let is_computed = callee.kind() == Kind::ElementAccessExpression;
    if callee.kind() != Kind::PropertyAccessExpression && !is_computed {
        return false;
    }
    if !o.methods.is_empty() {
        let name = if callee.kind() == Kind::PropertyAccessExpression {
            Some(callee.as_property_access_expression().name())
        } else {
            None
        };
        let Some(name) = name else {
            return false;
        };
        if name.kind() != Kind::Identifier || !o.methods.contains(&name.text()) {
            return false;
        }
    }
    if !o.optional_call.matches(is_optional(node)) {
        return false;
    }
    if !o.optional_member.matches(is_optional(callee)) {
        return false;
    }
    if !o.computed.matches(is_computed) {
        return false;
    }
    arguments_match(
        call.arguments.nodes(),
        o.arguments_length,
        o.minimum_arguments,
        o.maximum_arguments,
    )
}

fn arguments_match(
    args: &[P<Node>],
    arguments_length: Option<usize>,
    minimum: Option<usize>,
    maximum: Option<usize>,
) -> bool {
    if let Some(expected) = arguments_length
        && args.len() != expected
    {
        return false;
    }
    if let Some(min) = minimum
        && min != 0
        && args.len() < min
    {
        return false;
    }
    if let Some(max) = maximum
        && args.len() > max
    {
        return false;
    }
    if let Some(limit) = maximum.or(arguments_length) {
        for (index, &arg) in args.iter().enumerate() {
            if index < limit && arg.kind() == Kind::SpreadElement {
                return false;
            }
        }
    }
    true
}

/// `isIteratorExpression` from `eslint-plugin-unicorn` (syntactic + typed).
pub fn is_iterator_expression(checker: &mut Checker, expression: P<Node>) -> bool {
    let mut visited = FxHashSet::default();
    is_iterator_expression_inner(checker, expression, &mut visited)
}

/// `iterator.map(fn)` and the other lazy helpers.
#[expect(clippy::implicit_hasher, reason = "workspace disallows std::collections::HashSet")]
pub fn is_lazy_iterator_helper_call(
    checker: &mut Checker,
    node: P<Node>,
    visited: &mut FxHashSet<P<Node>>,
) -> bool {
    let matched = is_method_call(
        node,
        &MethodCall {
            methods: ITERATOR_HELPER_METHODS,
            minimum_arguments: Some(1),
            computed: Tri::No,
            ..Default::default()
        },
    );
    if !matched {
        return false;
    }
    let callee = unparen(node.as_call_expression().expression);
    let receiver = callee.as_property_access_expression().expression;
    is_iterator_expression_inner(checker, receiver, visited)
}

fn is_global_iterator_reference(checker: &mut Checker, node: P<Node>) -> bool {
    let node = unwrap_expression(node);
    if node.kind() == Kind::Identifier {
        return node.text() == "Iterator" && is_global_reference(checker, node);
    }
    if node.kind() != Kind::PropertyAccessExpression || is_optional(node) {
        return false;
    }
    let access = node.as_property_access_expression();
    let name = access.name();
    if name.kind() != Kind::Identifier || name.text() != "Iterator" {
        return false;
    }
    let object = unwrap_expression(access.expression);
    object.kind() == Kind::Identifier
        && object.text() == "globalThis"
        && is_global_reference(checker, object)
}

fn is_global_iterator_method_call(checker: &mut Checker, node: P<Node>) -> bool {
    if !is_method_call(
        node,
        &MethodCall { methods: ITERATOR_STATIC_METHODS, computed: Tri::No, ..Default::default() },
    ) {
        return false;
    }
    let callee = unparen(node.as_call_expression().expression);
    is_global_iterator_reference(checker, callee.as_property_access_expression().expression)
}

fn is_iterator_method_call(node: P<Node>) -> bool {
    is_method_call(
        node,
        &MethodCall {
            methods: ITERATOR_METHODS,
            arguments_length: Some(0),
            computed: Tri::No,
            ..Default::default()
        },
    ) || is_method_call(
        node,
        &MethodCall {
            methods: &["matchAll"],
            maximum_arguments: Some(1),
            computed: Tri::No,
            ..Default::default()
        },
    )
}

enum ImmutableBinding {
    None,
    Uninitialized,
    Node(P<Node>),
}

fn immutable_value(checker: &mut Checker, node: P<Node>) -> ImmutableBinding {
    if node.kind() != Kind::Identifier {
        return ImmutableBinding::None;
    }
    let Some(symbol) = checker.get_symbol_at_location_exported(node) else {
        return ImmutableBinding::None;
    };
    let decls = symbol.declarations();
    if decls.len() != 1 {
        return ImmutableBinding::None;
    }
    let decl = decls[0];
    if decl.kind() == Kind::FunctionDeclaration {
        return ImmutableBinding::Node(decl);
    }
    if decl.kind() == Kind::VariableDeclaration && ast::is_var_const(decl) {
        let var = decl.as_variable_declaration();
        if var.name().kind() == Kind::Identifier && var.type_().is_none() {
            return var
                .initializer()
                .map_or(ImmutableBinding::Uninitialized, ImmutableBinding::Node);
        }
    }
    ImmutableBinding::None
}

fn is_synchronous_generator_function(
    checker: &mut Checker,
    mut current: Option<P<Node>>,
    visited: &mut FxHashSet<P<Node>>,
) -> bool {
    while let Some(raw) = current {
        let node = unwrap_expression(raw);
        if !visited.insert(node) {
            return false;
        }
        match node.kind() {
            Kind::FunctionDeclaration => {
                return node.as_function_declaration().asterisk_token().is_some()
                    && !ast::has_syntactic_modifier(node, ModifierFlags::Async);
            }
            Kind::FunctionExpression => {
                return node.as_function_expression().asterisk_token().is_some()
                    && !ast::has_syntactic_modifier(node, ModifierFlags::Async);
            }
            _ => {}
        }
        match immutable_value(checker, node) {
            ImmutableBinding::Node(next) => current = Some(next),
            ImmutableBinding::None | ImmutableBinding::Uninitialized => return false,
        }
    }
    false
}

fn is_iterator_expression_inner(
    checker: &mut Checker,
    expression: P<Node>,
    visited: &mut FxHashSet<P<Node>>,
) -> bool {
    let node = unwrap_expression(expression);
    if !visited.insert(node) {
        return false;
    }
    let immutable = immutable_value(checker, node);
    is_global_iterator_method_call(checker, node)
        || is_iterator_method_call(node)
        || is_lazy_iterator_helper_call(checker, node, visited)
        || matches!(immutable, ImmutableBinding::Node(init) if is_iterator_expression_inner(checker, init, visited))
        || (node.kind() == Kind::CallExpression
            && !is_optional(node)
            && is_synchronous_generator_function(
                checker,
                Some(node.as_call_expression().expression),
                visited,
            ))
        || is_known_iterator_type_expression(checker, expression)
}

fn is_iterator_type_name(name: &str) -> bool {
    matches!(
        name,
        "ArrayIterator"
            | "Generator"
            | "IterableIterator"
            | "Iterator"
            | "IteratorObject"
            | "MapIterator"
            | "RegExpStringIterator"
            | "SetIterator"
            | "StringIterator"
    )
}

fn is_known_iterator_type_expression(checker: &mut Checker, expression: P<Node>) -> bool {
    let t = checker.get_type_at_location(expression);
    is_iterator_type(checker, t)
}

fn is_iterator_type(checker: &mut Checker, t: P<Type>) -> bool {
    if t.flags().intersects(TypeFlags::Union) {
        let mut members = 0usize;
        for &member in t.types() {
            if member.flags().intersects(TypeFlags::Null | TypeFlags::Undefined) {
                continue;
            }
            members += 1;
            if !is_iterator_type(checker, member) {
                return false;
            }
        }
        return members > 0;
    }
    if t.flags().intersects(TypeFlags::Intersection) {
        return t.types().iter().any(|&member| is_iterator_type(checker, member));
    }
    if t.flags().intersects(TypeFlags::TypeParameter) {
        return checker
            .get_base_constraint_of_type_exported(t)
            .is_some_and(|c| c != t && is_iterator_type(checker, c));
    }
    if let Some(symbol) = t.symbol()
        && is_iterator_type_name(symbol.name())
    {
        return true;
    }
    let bases = checker.get_base_types_exported(t);
    bases.iter().any(|&base| is_iterator_type(checker, base))
}

/// `ESTree`'s `Literal`: string, number, bigint, regex, boolean, and null.
pub fn is_literal(node: P<Node>) -> bool {
    matches!(
        node.kind(),
        Kind::StringLiteral
            | Kind::NumericLiteral
            | Kind::BigIntLiteral
            | Kind::RegularExpressionLiteral
            | Kind::TrueKeyword
            | Kind::FalseKeyword
            | Kind::NullKeyword
    )
}

/// `ESTree`'s `TemplateLiteral`, with or without substitutions.
pub fn is_template_literal(node: P<Node>) -> bool {
    matches!(node.kind(), Kind::NoSubstitutionTemplateLiteral | Kind::TemplateExpression)
}

/// Value of a string literal or a template literal without substitutions.
pub fn static_string_value(node: P<Node>) -> Option<&'static str> {
    match node.kind() {
        Kind::StringLiteral | Kind::NoSubstitutionTemplateLiteral => Some(node.text()),
        _ => None,
    }
}

/// Operator precedence (higher binds tighter).
pub fn get_precedence(node: P<Node>) -> i32 {
    match node.kind() {
        Kind::BinaryExpression => {
            let op = node.as_binary_expression().operator_token.kind();
            match op {
                Kind::CommaToken => 0,
                Kind::BarBarToken | Kind::QuestionQuestionToken => 4,
                Kind::AmpersandAmpersandToken => 5,
                Kind::BarToken => 6,
                Kind::CaretToken => 7,
                Kind::AmpersandToken => 8,
                Kind::EqualsEqualsToken
                | Kind::ExclamationEqualsToken
                | Kind::EqualsEqualsEqualsToken
                | Kind::ExclamationEqualsEqualsToken => 9,
                Kind::LessThanToken
                | Kind::LessThanEqualsToken
                | Kind::GreaterThanToken
                | Kind::GreaterThanEqualsToken
                | Kind::InKeyword
                | Kind::InstanceOfKeyword => 10,
                Kind::LessThanLessThanToken
                | Kind::GreaterThanGreaterThanToken
                | Kind::GreaterThanGreaterThanGreaterThanToken => 11,
                Kind::PlusToken | Kind::MinusToken => 12,
                Kind::AsteriskToken | Kind::SlashToken | Kind::PercentToken => 13,
                Kind::AsteriskAsteriskToken => 15,
                _ if ast::is_assignment_operator(op) => 1,
                _ => 20,
            }
        }
        Kind::ArrowFunction | Kind::YieldExpression => 1,
        Kind::ConditionalExpression => 3,
        Kind::AsExpression | Kind::SatisfiesExpression => 10,
        Kind::AwaitExpression
        | Kind::TypeAssertionExpression
        | Kind::NonNullExpression
        | Kind::TypeOfExpression
        | Kind::VoidExpression
        | Kind::DeleteExpression
        | Kind::PrefixUnaryExpression => PRECEDENCE_UNARY,
        Kind::PostfixUnaryExpression => 17,
        Kind::CallExpression => PRECEDENCE_CALL,
        Kind::NewExpression => 19,
        Kind::PropertyAccessExpression | Kind::ElementAccessExpression
            if is_optional_chain(node) =>
        {
            PRECEDENCE_CALL
        }
        _ => 20,
    }
}

/// Reports whether `node` is part of an optional chain.
pub fn is_optional_chain(node: P<Node>) -> bool {
    node.flags().contains(NodeFlags::OptionalChain)
}

/// `shouldAddParenthesesToUnaryExpressionArgument` for `!`.
pub fn should_add_parentheses_to_unary_argument(node: P<Node>) -> bool {
    let node = unparen(node);
    if get_precedence(node) < PRECEDENCE_UNARY {
        return true;
    }
    match node.kind() {
        Kind::PostfixUnaryExpression | Kind::NonNullExpression | Kind::TypeAssertionExpression => {
            true
        }
        Kind::PrefixUnaryExpression => {
            matches!(
                node.as_prefix_unary_expression().operator,
                Kind::PlusPlusToken | Kind::MinusMinusToken
            )
        }
        _ => false,
    }
}

/// Node's text, parenthesized when needed; redundant parens stripped unless holding comments.
pub fn expression_text(file: P<SourceFile>, node: P<Node>, needs_parentheses: bool) -> String {
    let inner = unparen(node);
    let inner_range = trimmed_range(file, inner);
    if inner != node {
        let outer_range = trimmed_range(file, node);
        if has_comment_between(
            file,
            outer_range.pos,
            outer_range.end,
            inner_range.pos,
            inner_range.end,
        ) {
            return trimmed_text(file, node).to_owned();
        }
    }
    let text = trimmed_text(file, inner);
    if needs_parentheses { format!("({text})") } else { text.to_owned() }
}

/// `foo` becomes `!foo`, `a || b` becomes `!(a || b)`.
pub fn negated_expression_text(file: P<SourceFile>, node: P<Node>) -> String {
    format!("!{}", expression_text(file, node, should_add_parentheses_to_unary_argument(node)))
}

/// `!a` gives `a`, anything else is negated.
pub fn negated_condition_text(file: P<SourceFile>, node: P<Node>) -> String {
    let inner = unparen(node);
    if inner.kind() == Kind::PrefixUnaryExpression {
        let unary = inner.as_prefix_unary_expression();
        if unary.operator == Kind::ExclamationToken {
            let operand = unary.operand;
            let operator_range = trimmed_range(file, inner);
            let operator_end = operator_range.pos + 1;
            let argument_start = trimmed_range(file, unparen(operand)).pos;
            if has_comment_in_range(file, Range { pos: operator_end, end: argument_start }) {
                return file.text()[operator_end as usize..operator_range.end as usize]
                    .trim()
                    .to_owned();
            }
            return trimmed_text(file, operand).to_owned();
        }
    }
    negated_expression_text(file, node)
}

/// A scanned token or comment with its source range.
#[derive(Clone, Copy, Debug)]
pub struct Token {
    pub kind: Kind,
    pub pos: u32,
    pub end: u32,
}

impl Token {
    pub const fn is_comment(self) -> bool {
        matches!(self.kind, Kind::SingleLineCommentTrivia | Kind::MultiLineCommentTrivia)
    }
}

/// Lists tokens and comments inside `[pos, end)`, skipping whitespace and newlines.
pub fn tokens(file: P<SourceFile>, pos: u32, end: u32) -> Vec<Token> {
    let mut scanner = Scanner::new();
    scanner.set_text(file.text());
    scanner.set_skip_trivia(false);
    scanner.reset_token_state(pos);
    let mut out = Vec::new();
    loop {
        let kind = scanner.scan();
        if kind == Kind::EndOfFile || scanner.token_start() >= end {
            return out;
        }
        if matches!(kind, Kind::WhitespaceTrivia | Kind::NewLineTrivia) {
            continue;
        }
        out.push(Token { kind, pos: scanner.token_start(), end: scanner.token_end() });
    }
}

const fn is_line_break(ch: char) -> bool {
    matches!(ch, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

/// Leading tabs and spaces of the line containing `pos`.
pub fn line_indent(file: P<SourceFile>, pos: u32) -> &'static str {
    let text = file.text();
    let pos = (pos as usize).min(text.len());
    let prefix = &text[..pos];
    let start = prefix.rfind(is_line_break).map_or(0, |idx| {
        let ch = prefix[idx..].chars().next().expect("valid char boundary");
        idx + ch.len_utf8()
    });
    let rest = &text[start..];
    let indent_len = rest.bytes().take_while(|&b| b == b' ' || b == b'\t').count();
    &rest[..indent_len]
}

/// The file's first line break, or `"\n"`.
pub fn linebreak(file: P<SourceFile>) -> &'static str {
    let bytes = file.text().as_bytes();
    for (i, &b) in bytes.iter().enumerate() {
        match b {
            b'\r' => {
                if bytes.get(i + 1) == Some(&b'\n') {
                    return "\r\n";
                }
                return "\r";
            }
            b'\n' => return "\n",
            _ => {}
        }
    }
    "\n"
}

/// Most common indentation step of the file, or a tab.
pub fn indent_unit(file: P<SourceFile>) -> String {
    detect_indent_unit(file.text())
}

fn detect_indent_unit(text: &str) -> String {
    let mut counts: BTreeMap<usize, usize> = BTreeMap::new();
    let mut spaces = 0usize;
    let mut tabs = 0usize;
    let mut previous = 0usize;
    for line in text.split(is_line_break) {
        if line.is_empty() || line.trim().is_empty() {
            continue;
        }
        let indent = line.bytes().take_while(|&b| b == b' ' || b == b'\t').count();
        let leading = &line[..indent];
        if leading.contains('\t') {
            tabs += 1;
        } else if indent > 0 {
            spaces += 1;
        }
        let diff = indent.abs_diff(previous);
        if diff != 0 {
            *counts.entry(diff).or_insert(0) += 1;
        }
        previous = indent;
    }
    if spaces <= tabs {
        return "\t".to_owned();
    }
    let mut amount = 0usize;
    let mut best = 0usize;
    for (diff, count) in counts {
        if count > best || (count == best && diff < amount) {
            amount = diff;
            best = count;
        }
    }
    " ".repeat(amount)
}

/// Moves each line (after the first) starting with `source_indent` to `target_indent`.
pub fn reindent_text(text: &str, source_indent: &str, target_indent: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut first = true;
    let mut index = 0usize;
    while index < text.len() {
        let slice = &text[index..];
        let rel_end = slice.find(is_line_break).unwrap_or(slice.len());
        let line = &slice[..rel_end];
        reindent_line(&mut out, line, source_indent, target_indent, first);
        let line_end = index + rel_end;
        if line_end >= text.len() {
            break;
        }
        let rest = &text[line_end..];
        let lb_len = if rest.starts_with("\r\n") {
            2
        } else {
            rest.chars().next().map_or(1, char::len_utf8)
        };
        out.push_str(&rest[..lb_len]);
        index = line_end + lb_len;
        first = false;
    }
    out
}

fn reindent_line(
    out: &mut String,
    line: &str,
    source_indent: &str,
    target_indent: &str,
    first: bool,
) {
    if first {
        out.push_str(line);
        return;
    }
    if line.trim().is_empty() {
        return;
    }
    if let Some(rest) = line.strip_prefix(source_indent) {
        out.push_str(target_indent);
        out.push_str(rest);
    } else {
        out.push_str(line);
    }
}

/// Reports whether a token of `node` spans more than one line.
pub fn has_multiline_token(file: P<SourceFile>, node: P<Node>) -> bool {
    let r = trimmed_range(file, node);
    let text = file.text();
    for token in tokens(file, r.pos, r.end) {
        if text[token.pos as usize..token.end as usize].contains(LINE_BREAK_CHARS) {
            return true;
        }
    }
    contains_node(node, &mut |child| {
        matches!(
            child.kind(),
            Kind::JsxText
                | Kind::JsxTextAllWhiteSpaces
                | Kind::NoSubstitutionTemplateLiteral
                | Kind::TemplateHead
                | Kind::TemplateMiddle
                | Kind::TemplateTail
                | Kind::StringLiteral
                | Kind::RegularExpressionLiteral
        ) && trimmed_text(file, child).contains(LINE_BREAK_CHARS)
    })
}

/// Reports whether any comment lies in `[outer_start, inner_start)` or `[inner_end, outer_end)`.
pub fn has_comment_between(
    file: P<SourceFile>,
    outer_start: u32,
    outer_end: u32,
    inner_start: u32,
    inner_end: u32,
) -> bool {
    has_comment_in_range(file, Range { pos: outer_start, end: inner_start })
        || has_comment_in_range(file, Range { pos: inner_end, end: outer_end })
}

/// Source file a node belongs to.
pub fn source_file_of(node: P<Node>) -> Option<P<SourceFile>> {
    ast::get_source_file_of_node(node)
}

/// Symbol an identifier refers to (for shorthand property `{line}`, the variable symbol).
pub fn symbol_of_identifier(checker: &mut Checker, node: P<Node>) -> Option<P<Symbol>> {
    if let Some(parent) = node.parent()
        && parent.kind() == Kind::ShorthandPropertyAssignment
        && parent.as_shorthand_property_assignment().name() == node
    {
        return checker.get_shorthand_assignment_value_symbol(Some(parent));
    }
    checker.get_symbol_at_location_exported(node)
}
