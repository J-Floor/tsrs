//! AST predicates and resolvers ported from `internal/sonar/ast.go`.

use rustc_hash::FxHashSet;
use tsrs_ast::{self as ast, Kind, ModifierFlags, Node, SourceFile, TokenFlags};
use tsrs_core::{P, jsnum};

use crate::rule::{RuleContext, trim_node_range};

use super::ancestor::find_first_matching_ancestor;
use super::estree::{
    callee, estree_parent, has_chain_expression_parent, is_assignment_expression,
    is_computed_member, is_destructuring_pattern, is_member_expression, is_template_literal,
    member_object, member_property, unparen,
};
use super::location::get_line_and_column;
use super::scope::{
    DefinitionType, Reference, ScopeId, ScopeManager, VariableId, get_scope, get_scope_manager,
};

/// `functionLike.has(node.type)` boundary for local ancestor walks.
pub fn is_function_like_boundary(node: P<Node>) -> bool {
    match node.kind() {
        Kind::FunctionExpression | Kind::ArrowFunction => true,
        Kind::FunctionDeclaration => node.body().is_some(),
        Kind::MethodDeclaration | Kind::GetAccessor | Kind::SetAccessor | Kind::Constructor => {
            !ast::has_abstract_modifier(node)
        }
        _ => false,
    }
}

/// `isIdentifier(node, ...values)`.
pub fn is_identifier(node: Option<P<Node>>, values: &[&str]) -> bool {
    let Some(node) = node else {
        return false;
    };
    node.kind() == Kind::Identifier && (values.is_empty() || values.contains(&node.text()))
}

/// `isTypeOnlyImport(node)` for an `ImportDeclaration` or `ImportEqualsDeclaration`.
pub fn is_type_only_import(node: P<Node>) -> bool {
    match node.kind() {
        Kind::ImportDeclaration => {
            node.as_import_declaration().import_clause.is_some_and(|clause| clause.is_type_only())
        }
        Kind::ImportEqualsDeclaration => node.is_type_only(),
        _ => false,
    }
}

/// `isIfStatement(node)`.
pub fn is_if_statement(node: P<Node>) -> bool {
    node.kind() == Kind::IfStatement
}

/// `isMemberWithProperty(node, ...values)`.
pub fn is_member_with_property(node: P<Node>, values: &[&str]) -> bool {
    is_member_expression(node) && is_identifier(member_property(node), values)
}

/// `isBinaryPlus(node)`.
pub fn is_binary_plus(node: P<Node>) -> bool {
    node.kind() == Kind::BinaryExpression
        && node.as_binary_expression().operator_token.kind() == Kind::PlusToken
}

/// `isArrayExpression(node)`: an `ArrayLiteralExpression` that is not a destructuring target.
pub fn is_array_expression(node: P<Node>) -> bool {
    node.kind() == Kind::ArrayLiteralExpression && !is_destructuring_pattern(node)
}

fn is_typescript_expression_wrapper(node: P<Node>) -> bool {
    matches!(
        node.kind(),
        Kind::NonNullExpression
            | Kind::AsExpression
            | Kind::SatisfiesExpression
            | Kind::TypeAssertionExpression
    )
}

/// `unwrapTypeScriptExpression(node)` (also skips parentheses).
pub fn unwrap_typescript_expression(node: P<Node>) -> P<Node> {
    let mut unwrapped = unparen(node);
    while is_typescript_expression_wrapper(unwrapped) {
        let Some(expr) = unwrapped.expression() else {
            break;
        };
        unwrapped = unparen(expr);
    }
    unwrapped
}

/// `isMemberExpression(node, objectValue, ...propertyValue)` (`ESTree` `MemberExpression` not
/// wrapped in `ChainExpression`).
pub fn is_member_expression_of(
    node: P<Node>,
    object_value: &str,
    property_values: &[&str],
) -> bool {
    is_member_expression(node)
        && !has_chain_expression_parent(node)
        && is_identifier(member_object(node), &[object_value])
        && is_identifier(member_property(node), property_values)
}

/// `isStaticMethodCall(node, objectName, methodName)`.
pub fn is_static_method_call(node: P<Node>, object_name: &str, method_name: &str) -> bool {
    if node.kind() != Kind::CallExpression {
        return false;
    }
    let Some(c) = callee(node) else {
        return false;
    };
    is_member_expression(c)
        && !has_chain_expression_parent(c)
        && !is_computed_member(c)
        && is_identifier(member_object(c), &[object_name])
        && is_identifier(member_property(c), &[method_name])
}

/// `isMethodInvocation(callExpression, objectIdentifierName, methodName, minArgs)`.
pub fn is_method_invocation(
    call_expression: P<Node>,
    object_identifier_name: &str,
    method_name: &str,
    min_args: usize,
) -> bool {
    if call_expression.kind() != Kind::CallExpression {
        return false;
    }
    let Some(c) = callee(call_expression) else {
        return false;
    };
    if !is_member_expression(c) || has_chain_expression_parent(c) {
        return false;
    }
    let Some(property) = member_property(c) else {
        return false;
    };
    is_identifier(member_object(c), &[object_identifier_name])
        && is_identifier(Some(property), &[method_name])
        && property.kind() == Kind::Identifier
        && call_expression.arguments().len() >= min_args
}

/// `isMethodCall(callExpr)`: callee is a non-computed member access whose property is an Identifier.
pub fn is_method_call(call_expr: P<Node>) -> bool {
    if call_expr.kind() != Kind::CallExpression {
        return false;
    }
    let Some(c) = callee(call_expr) else {
        return false;
    };
    if has_chain_expression_parent(c) {
        return false;
    }
    c.kind() == Kind::PropertyAccessExpression
        && !is_computed_member(c)
        && member_property(c).is_some_and(|p| p.kind() == Kind::Identifier)
}

/// `isCallingMethod(callExpr, arity, ...methodNames)`.
pub fn is_calling_method(call_expr: P<Node>, arity: usize, method_names: &[&str]) -> bool {
    if !is_method_call(call_expr) || call_expr.arguments().len() != arity {
        return false;
    }
    let Some(prop) = callee(call_expr).and_then(member_property) else {
        return false;
    };
    method_names.contains(&prop.text())
}

/// `isFunctionNode(node)` / `FUNCTION_NODES.includes(node.type)`.
pub fn is_function_node(node: P<Node>) -> bool {
    match node.kind() {
        Kind::FunctionExpression | Kind::ArrowFunction => true,
        Kind::FunctionDeclaration
        | Kind::MethodDeclaration
        | Kind::GetAccessor
        | Kind::SetAccessor
        | Kind::Constructor => node.body().is_some(),
        _ => false,
    }
}

/// `ESTree` `Literal`: string, numeric, bigint, regex literals and `true`/`false`/`null`.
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

/// `getUniqueWriteReference(variable)`.
pub fn get_unique_write_reference(sm: &ScopeManager, var_id: VariableId) -> Option<P<Node>> {
    let variable = sm.var(var_id);
    let mut single_write: Option<Option<P<Node>>> = None;
    for &ref_id in &variable.references {
        let r = sm.reference(ref_id);
        if r.is_write() {
            if single_write.is_some() {
                return None;
            }
            single_write = Some(r.write_expr);
        }
    }
    single_write.flatten()
}

/// `getVariableFromScope(scope, name)`.
pub fn get_variable_from_scope(
    ctx: &mut RuleContext<'_>,
    scope_id: ScopeId,
    name: &str,
) -> Option<VariableId> {
    let sm_rc = get_scope_manager(ctx);
    let mut sm = sm_rc.borrow_mut();
    sm.get_variable_from_scope(Some(scope_id), name, ctx.checker)
}

/// `getVariableFromName(context, name, node)`.
pub fn get_variable_from_name(
    ctx: &mut RuleContext<'_>,
    name: &str,
    node: P<Node>,
) -> Option<VariableId> {
    let scope_id = get_scope(ctx, node);
    get_variable_from_scope(ctx, scope_id, name)
}

/// `getUniqueWriteUsage(context, name, node)`.
pub fn get_unique_write_usage(
    ctx: &mut RuleContext<'_>,
    name: &str,
    node: P<Node>,
) -> Option<P<Node>> {
    let var_id = get_variable_from_name(ctx, name, node)?;
    let sm_rc = get_scope_manager(ctx);
    let sm = sm_rc.borrow();
    get_unique_write_reference(&sm, var_id)
}

/// `getUniqueWriteUsageOrNode(context, node, recursive)`.
pub fn get_unique_write_usage_or_node(
    ctx: &mut RuleContext<'_>,
    node: P<Node>,
    recursive: bool,
) -> P<Node> {
    let node = unparen(node);
    if !recursive {
        if node.kind() == Kind::Identifier
            && let Some(usage) = get_unique_write_usage(ctx, node.text(), node)
        {
            return usage;
        }
        return node;
    }
    let mut visited = FxHashSet::default();
    let mut current = node;
    while current.kind() == Kind::Identifier {
        if !visited.insert(current) {
            break;
        }
        let Some(usage) = get_unique_write_usage(ctx, current.text(), current) else {
            return current;
        };
        current = usage;
    }
    current
}

/// `getValueOfExpression(context, expr, isType, recursive)`.
pub fn get_value_of_expression(
    ctx: &mut RuleContext<'_>,
    expr: P<Node>,
    is_type: &impl Fn(P<Node>) -> bool,
    recursive: bool,
) -> Option<P<Node>> {
    let mut seen = FxHashSet::default();
    get_value_of_expression_inner(ctx, expr, is_type, recursive, &mut seen)
}

fn get_value_of_expression_inner(
    ctx: &mut RuleContext<'_>,
    expr: P<Node>,
    is_type: &impl Fn(P<Node>) -> bool,
    recursive: bool,
    seen: &mut FxHashSet<P<Node>>,
) -> Option<P<Node>> {
    let expr = unparen(expr);
    if is_type(expr) {
        return Some(expr);
    }
    if expr.kind() == Kind::Identifier
        && let Some(usage) = get_unique_write_usage(ctx, expr.text(), expr)
    {
        if is_type(usage) {
            return Some(usage);
        }
        if recursive {
            if !seen.insert(expr) {
                return None;
            }
            return get_value_of_expression_inner(ctx, usage, is_type, true, seen);
        }
    }
    None
}

/// `getLhsVariable(context, node)`: for `x = 42` or `let x = 42`, returns variable `x`.
pub fn get_lhs_variable(ctx: &mut RuleContext<'_>, node: P<Node>) -> Option<VariableId> {
    let parent = estree_parent(node)?;
    if has_chain_expression_parent(node) {
        return None;
    }
    let form_identifier = if parent.kind() == Kind::VariableDeclaration
        && parent.name().is_some_and(|n| n.kind() == Kind::Identifier)
    {
        parent.name()
    } else if is_assignment_expression(parent) {
        let left = unparen(parent.as_binary_expression().left);
        (left.kind() == Kind::Identifier).then_some(left)
    } else {
        None
    };
    let id = form_identifier?;
    get_variable_from_name(ctx, id.text(), node)
}

/// `resolveIdentifiers(node, acceptShorthand)`.
pub fn resolve_identifiers(node: P<Node>, accept_shorthand: bool) -> Vec<P<Node>> {
    let mut identifiers = Vec::new();
    resolve_identifiers_acc(node, &mut identifiers, accept_shorthand);
    identifiers
}

fn resolve_identifiers_acc(node: P<Node>, identifiers: &mut Vec<P<Node>>, accept_shorthand: bool) {
    match node.kind() {
        Kind::Identifier => identifiers.push(node),
        Kind::Parameter => {
            if let Some(name) = node.name() {
                resolve_identifiers_acc(name, identifiers, accept_shorthand);
            }
        }
        Kind::ObjectBindingPattern => {
            for &element in node.as_binding_pattern().elements.nodes() {
                let el = element.as_binding_element();
                if let Some(name) = element.name() {
                    if el.dot_dot_dot_token().is_some() {
                        resolve_identifiers_acc(name, identifiers, accept_shorthand);
                        continue;
                    }
                    let shorthand = el.property_name().is_none();
                    if accept_shorthand || !shorthand {
                        resolve_identifiers_acc(name, identifiers, accept_shorthand);
                    }
                }
            }
        }
        Kind::ArrayBindingPattern => {
            for &element in node.as_binding_pattern().elements.nodes() {
                if element.kind() == Kind::BindingElement
                    && let Some(name) = element.name()
                {
                    resolve_identifiers_acc(name, identifiers, accept_shorthand);
                }
            }
        }
        Kind::ObjectLiteralExpression => {
            if !is_destructuring_pattern(node) {
                return;
            }
            for &property in node.as_object_literal_expression().properties.nodes() {
                match property.kind() {
                    Kind::PropertyAssignment => {
                        resolve_identifiers_acc(
                            assignment_target_left(
                                property.as_property_assignment().initializer.get(),
                            ),
                            identifiers,
                            accept_shorthand,
                        );
                    }
                    Kind::ShorthandPropertyAssignment => {
                        if accept_shorthand && let Some(name) = property.name() {
                            resolve_identifiers_acc(name, identifiers, accept_shorthand);
                        }
                    }
                    Kind::SpreadAssignment => {
                        resolve_identifiers_acc(
                            unparen(property.as_spread_assignment().expression),
                            identifiers,
                            accept_shorthand,
                        );
                    }
                    _ => {}
                }
            }
        }
        Kind::ArrayLiteralExpression => {
            if !is_destructuring_pattern(node) {
                return;
            }
            for &element in node.as_array_literal_expression().elements.nodes() {
                match element.kind() {
                    Kind::OmittedExpression => {}
                    Kind::SpreadElement => {
                        resolve_identifiers_acc(
                            unparen(element.as_spread_element().expression),
                            identifiers,
                            accept_shorthand,
                        );
                    }
                    _ => {
                        resolve_identifiers_acc(
                            assignment_target_left(element),
                            identifiers,
                            accept_shorthand,
                        );
                    }
                }
            }
        }
        _ => {}
    }
}

fn assignment_target_left(node: P<Node>) -> P<Node> {
    let target = unparen(node);
    if target.kind() == Kind::BinaryExpression
        && target.as_binary_expression().operator_token.kind() == Kind::EqualsToken
    {
        return unparen(target.as_binary_expression().left);
    }
    target
}

/// `resolveFromFunctionReference(context, functionIdentifier)`.
pub fn resolve_from_function_reference(
    ctx: &mut RuleContext<'_>,
    function_identifier: P<Node>,
) -> Option<P<Node>> {
    let sm_rc = get_scope_manager(ctx);
    let sm = sm_rc.borrow();
    for scope in &sm.scopes {
        let reference = scope
            .references
            .iter()
            .map(|&rid| sm.reference(rid))
            .find(|r| r.identifier == function_identifier);
        if let Some(r) = reference
            && let Some(var_id) = r.resolved
        {
            let var = sm.var(var_id);
            if var.defs.len() == 1 && var.defs[0].def_type == DefinitionType::FunctionName {
                return Some(var.defs[0].node);
            }
        }
    }
    None
}

/// `resolveFunction(context, node)`.
pub fn resolve_function(ctx: &mut RuleContext<'_>, node: P<Node>) -> Option<P<Node>> {
    let node = unparen(node);
    if is_function_node(node) {
        Some(node)
    } else if node.kind() == Kind::Identifier {
        resolve_from_function_reference(ctx, node)
    } else {
        None
    }
}

/// `isStringLiteral(node)`.
pub fn is_string_literal(node: P<Node>) -> bool {
    node.kind() == Kind::StringLiteral
}

/// `isRegexLiteral(node)`.
pub fn is_regex_literal(node: P<Node>) -> bool {
    if node.kind() != Kind::RegularExpressionLiteral {
        return false;
    }
    let text = node.text();
    let Some(last_slash) = text.rfind('/') else {
        return false;
    };
    if last_slash == 0 {
        return false;
    }
    are_valid_regex_flags(&text[last_slash + 1..])
}

fn are_valid_regex_flags(flags: &str) -> bool {
    let mut seen = FxHashSet::default();
    for flag in flags.chars() {
        if !"dgimsuyv".contains(flag) {
            return false;
        }
        if !seen.insert(flag) {
            return false;
        }
    }
    !(seen.contains(&'u') && seen.contains(&'v'))
}

/// `isDotNotation(node)`: `foo.bar`.
pub fn is_dot_notation(node: P<Node>) -> bool {
    node.kind() == Kind::PropertyAccessExpression
        && node.name().is_some_and(|n| n.kind() == Kind::Identifier)
}

/// `isIndexNotation(node)`: `foo["bar"]`.
pub fn is_index_notation(node: P<Node>) -> bool {
    node.kind() == Kind::ElementAccessExpression
        && member_property(node).is_some_and(is_string_literal)
}

/// `isObjectDestructuring(node)`.
pub fn is_object_destructuring(node: P<Node>) -> bool {
    if node.kind() == Kind::VariableDeclaration {
        return node.name().is_some_and(|n| n.kind() == Kind::ObjectBindingPattern);
    }
    is_assignment_expression(node)
        && unparen(node.as_binary_expression().left).kind() == Kind::ObjectLiteralExpression
}

/// `isStaticTemplateLiteral(node)`.
pub fn is_static_template_literal(node: P<Node>) -> bool {
    node.kind() == Kind::NoSubstitutionTemplateLiteral
}

/// `isSimpleRawString(node)`: ``String.raw`c:\foo\bar.txt` ``.
pub fn is_simple_raw_string(node: P<Node>) -> bool {
    if node.kind() != Kind::TaggedTemplateExpression {
        return false;
    }
    let tagged = node.as_tagged_template_expression();
    let tag = unparen(tagged.tag);
    is_dot_notation(tag)
        && is_identifier(member_object(tag), &["String"])
        && is_identifier(member_property(tag), &["raw"])
        && is_static_template_literal(tagged.template)
}

/// `getSimpleRawStringValue(node)`. Only valid when `is_simple_raw_string(node)`.
pub fn get_simple_raw_string_value(node: P<Node>) -> String {
    let template = node.as_tagged_template_expression().template;
    let Some(source_file) = ast::get_source_file_of_node(template) else {
        return String::new();
    };
    let text = source_file.text();
    let r = trim_node_range(source_file, template);
    let start = r.pos as usize + 1;
    let mut end = r.end as usize;
    if end > start && text.as_bytes().get(end - 1) == Some(&b'`') {
        end -= 1;
    }
    if start > end || end > text.len() {
        return String::new();
    }
    text[start..end].to_owned()
}

/// `hasParent(node)`.
pub fn has_parent(node: P<Node>) -> bool {
    node.parent().is_some()
}

/// `getProgramStatements(program)`: top-level statements that are not module declarations.
pub fn get_program_statements(file: P<SourceFile>) -> Vec<P<Node>> {
    file.statements().nodes().iter().copied().filter(|&node| !is_module_declaration(node)).collect()
}

fn is_module_declaration(node: P<Node>) -> bool {
    match node.kind() {
        Kind::ImportDeclaration | Kind::ExportDeclaration => return true,
        Kind::ExportAssignment => return !node.as_export_assignment().is_export_equals,
        Kind::NamespaceExportDeclaration => return false,
        _ => {}
    }
    ast::has_syntactic_modifier(node, ModifierFlags::Export)
}

/// `isElementWrite(statement, ref, recursive)`.
pub fn is_element_write(statement: P<Node>, reference: &Reference, recursive: bool) -> bool {
    if statement.kind() != Kind::ExpressionStatement {
        return false;
    }
    let Some(expr) = statement.expression() else {
        return false;
    };
    let assignment = unparen(expr);
    if !is_assignment_expression(assignment) {
        return false;
    }
    let lhs = unparen(assignment.as_binary_expression().left);
    is_member_expression_reference(lhs, reference, recursive)
}

fn is_member_expression_reference(lhs: P<Node>, reference: &Reference, recursive: bool) -> bool {
    if !is_member_expression(lhs) {
        return false;
    }
    let Some(obj) = member_object(lhs) else {
        return false;
    };
    is_reference_to(reference, obj)
        || (recursive && is_member_expression_reference(obj, reference, recursive))
}

/// `isReferenceTo(ref, node)`.
pub fn is_reference_to(reference: &Reference, node: P<Node>) -> bool {
    node.kind() == Kind::Identifier && node == reference.identifier
}

/// `isRequireModule(node, ...moduleNames)`.
pub fn is_require_module(node: P<Node>, module_names: &[&str]) -> bool {
    if node.kind() != Kind::CallExpression {
        return false;
    }
    if is_identifier(callee(node), &["require"]) && node.arguments().len() == 1 {
        let argument = unparen(node.arguments()[0]);
        if is_literal(argument) {
            let s = literal_to_string(argument);
            return module_names.contains(&s.as_str());
        }
    }
    false
}

/// JS `String(literal.value)` for an `ESTree` Literal.
pub fn literal_to_string(node: P<Node>) -> String {
    match node.kind() {
        Kind::StringLiteral | Kind::RegularExpressionLiteral => node.text().to_owned(),
        Kind::NumericLiteral => jsnum::from_string(node.text()).string(),
        Kind::BigIntLiteral => bigint_literal_string(node.text()),
        Kind::TrueKeyword => "true".to_owned(),
        Kind::FalseKeyword => "false".to_owned(),
        Kind::NullKeyword => "null".to_owned(),
        _ => String::new(),
    }
}

fn bigint_literal_string(text: &str) -> String {
    let cleaned = text.trim_end_matches('n').replace('_', "");
    let (radix, digits) = if let Some(rest) =
        cleaned.strip_prefix("0x").or_else(|| cleaned.strip_prefix("0X"))
    {
        (16u32, rest)
    } else if let Some(rest) = cleaned.strip_prefix("0o").or_else(|| cleaned.strip_prefix("0O")) {
        (8u32, rest)
    } else if let Some(rest) = cleaned.strip_prefix("0b").or_else(|| cleaned.strip_prefix("0B")) {
        (2u32, rest)
    } else {
        (10u32, cleaned.as_str())
    };
    if radix == 10 {
        let trimmed = digits.trim_start_matches('0');
        return if trimmed.is_empty() { "0".to_owned() } else { trimmed.to_owned() };
    }
    if let Ok(v) = u128::from_str_radix(digits, radix) {
        return v.to_string();
    }
    // Arbitrary-precision base conversion to decimal.
    let mut dec: Vec<u8> = vec![0];
    for ch in digits.chars() {
        let Some(digit) = ch.to_digit(radix) else {
            return cleaned;
        };
        let mut carry = digit;
        for d in &mut dec {
            let val = u32::from(*d) * radix + carry;
            *d = (val % 10) as u8;
            carry = val / 10;
        }
        while carry > 0 {
            dec.push((carry % 10) as u8);
            carry /= 10;
        }
    }
    while dec.len() > 1 && dec.last() == Some(&0) {
        dec.pop();
    }
    dec.iter().rev().map(|&d| char::from(b'0' + d)).collect()
}

/// `isNumberLiteral(node)`.
pub fn is_number_literal(node: P<Node>) -> bool {
    node.kind() == Kind::NumericLiteral
}

/// `isUndefined(node)`.
pub fn is_undefined(node: P<Node>) -> bool {
    is_identifier(Some(node), &["undefined"])
}

/// `isOnEnclosingTemplateDelimiterLine(node)`.
pub fn is_on_enclosing_template_delimiter_line(node: P<Node>) -> bool {
    let Some(file) = ast::get_source_file_of_node(node) else {
        return false;
    };
    let Some(enclosing_template) = find_first_matching_ancestor(node, is_template_literal) else {
        return false;
    };
    let node_range = trim_node_range(file, node);
    let template_range = trim_node_range(file, enclosing_template);
    let (node_start_line, _) = get_line_and_column(file, node_range.pos);
    let (node_end_line, _) = get_line_and_column(file, node_range.end);
    let (template_start_line, _) = get_line_and_column(file, template_range.pos);
    let (template_end_line, _) = get_line_and_column(file, template_range.end);
    node_start_line == template_start_line || node_end_line == template_end_line
}

/// `cookTemplateLiteral(node)`.
pub fn cook_template_literal(node: P<Node>) -> Option<String> {
    if !is_static_template_literal(node) {
        return None;
    }
    if node
        .as_no_substitution_template_literal()
        .template_flags()
        .intersects(TokenFlags::ContainsInvalidEscape)
    {
        return None;
    }
    Some(node.text().to_owned())
}

/// `getStaticExpressionValue(expression)`.
pub fn get_static_expression_value(expression: P<Node>) -> Option<String> {
    let expression = unparen(expression);
    if is_literal(expression) {
        return Some(match expression.kind() {
            Kind::StringLiteral => expression.text().to_owned(),
            Kind::NumericLiteral | Kind::BigIntLiteral => literal_to_string(expression),
            _ => String::new(),
        });
    }
    if is_template_literal(expression) {
        return cook_template_literal(expression);
    }
    None
}

/// `getReturnedExpression(factory)`.
pub fn get_returned_expression(factory: P<Node>) -> Option<P<Node>> {
    if !is_function_like_with_body(factory) {
        return None;
    }
    let body = factory.body()?;
    if body.kind() != Kind::Block {
        return Some(unparen(body));
    }
    let statements = body.as_block().statements.nodes();
    if statements.len() == 1 && statements[0].kind() == Kind::ReturnStatement {
        return statements[0].expression().map(unparen);
    }
    None
}

fn is_function_like_with_body(node: P<Node>) -> bool {
    matches!(
        node.kind(),
        Kind::FunctionDeclaration
            | Kind::FunctionExpression
            | Kind::ArrowFunction
            | Kind::MethodDeclaration
            | Kind::GetAccessor
            | Kind::SetAccessor
            | Kind::Constructor
    )
}

/// `ESTree` `Property.value` for a TS object literal member.
pub fn property_value(property: P<Node>) -> Option<P<Node>> {
    match property.kind() {
        Kind::PropertyAssignment => {
            Some(unparen(property.as_property_assignment().initializer.get()))
        }
        Kind::ShorthandPropertyAssignment => property.name(),
        Kind::MethodDeclaration | Kind::GetAccessor | Kind::SetAccessor => Some(property),
        _ => None,
    }
}

pub fn is_object_expression(node: P<Node>) -> bool {
    node.kind() == Kind::ObjectLiteralExpression && !is_destructuring_pattern(node)
}

/// Value type for `get_property_with_value`.
#[derive(Clone, Copy, Debug)]
pub enum LiteralPropertyValue<'a> {
    String(&'a str),
    Bool(bool),
    Number(f64),
    Null,
}

/// `getPropertyWithValue(context, objectExpression, propertyName, propertyValue)`.
pub fn get_property_with_value(
    ctx: &mut RuleContext<'_>,
    object_expression: P<Node>,
    property_name: &str,
    expected: LiteralPropertyValue<'_>,
) -> Option<P<Node>> {
    let (Some(maybe_property), _) = get_property(ctx, object_expression, property_name) else {
        return None;
    };
    let val_expr = property_value(maybe_property)?;
    let maybe_prop_value = get_value_of_expression(ctx, val_expr, &is_literal, false)?;
    literal_value_equals(maybe_prop_value, expected).then_some(maybe_property)
}

fn literal_value_equals(literal: P<Node>, expected: LiteralPropertyValue<'_>) -> bool {
    match (literal.kind(), expected) {
        (Kind::StringLiteral, LiteralPropertyValue::String(s)) => literal.text() == s,
        (Kind::TrueKeyword, LiteralPropertyValue::Bool(b)) => b,
        (Kind::FalseKeyword, LiteralPropertyValue::Bool(b)) => !b,
        (Kind::NullKeyword, LiteralPropertyValue::Null) => true,
        (Kind::NumericLiteral, LiteralPropertyValue::Number(f)) => {
            #[expect(
                clippy::float_cmp,
                reason = "exact JS === comparison on numeric literal value"
            )]
            let eq = jsnum::from_string(literal.text()).0 == f;
            eq
        }
        _ => false,
    }
}

/// `getProperty(expr, key, ctx)`:
/// - `(Some(prop), true)` if found
/// - `(None, true)` for TS `null` (no such property)
/// - `(None, false)` for TS `undefined` (not found and unresolved spread exists)
pub fn get_property(
    ctx: &mut RuleContext<'_>,
    expr: P<Node>,
    key: &str,
) -> (Option<P<Node>>, bool) {
    let mut seen = FxHashSet::default();
    get_property_inner(ctx, expr, key, &mut seen)
}

fn get_property_inner(
    ctx: &mut RuleContext<'_>,
    expr: P<Node>,
    key: &str,
    seen: &mut FxHashSet<P<Node>>,
) -> (Option<P<Node>>, bool) {
    let expr = unparen(expr);
    if !is_object_expression(expr) {
        return (None, true);
    }
    let mut unresolved_spread = false;
    let properties = expr.as_object_literal_expression().properties.nodes();
    for &property in properties.iter().rev() {
        if is_property(property, key) {
            return (Some(property), true);
        }
        if property.kind() == Kind::SpreadAssignment {
            let (prop, found) = get_property_from_spread_element(ctx, property, key, seen);
            if !found {
                unresolved_spread = true;
            } else if prop.is_some() {
                return (prop, true);
            }
        }
    }
    if unresolved_spread { (None, false) } else { (None, true) }
}

fn is_property(node: P<Node>, key: &str) -> bool {
    if !matches!(
        node.kind(),
        Kind::PropertyAssignment
            | Kind::ShorthandPropertyAssignment
            | Kind::MethodDeclaration
            | Kind::GetAccessor
            | Kind::SetAccessor
    ) {
        return false;
    }
    let Some(mut name) = node.name() else {
        return false;
    };
    if name.kind() == Kind::ComputedPropertyName {
        let Some(expr) = name.expression() else {
            return false;
        };
        name = unparen(expr);
    }
    is_identifier(Some(name), &[key]) || (is_string_literal(name) && name.text() == key)
}

fn get_property_from_spread_element(
    ctx: &mut RuleContext<'_>,
    spread_element: P<Node>,
    key: &str,
    seen: &mut FxHashSet<P<Node>>,
) -> (Option<P<Node>>, bool) {
    let argument = unparen(spread_element.as_spread_assignment().expression);
    let Some(props) = get_value_of_expression(ctx, argument, &is_object_expression, false) else {
        return (None, false);
    };
    let recursive_definition =
        find_first_matching_ancestor(argument, |node| node == props).is_some();
    if recursive_definition || !seen.insert(props) {
        return (None, false);
    }
    let result = get_property_inner(ctx, props, key, seen);
    seen.remove(&props);
    result
}
