//! Port of `SonarJS` rule `no-hardcoded-passwords` (S2068) from
//! `internal/rules/no_hardcoded_passwords`.

use std::borrow::Cow;

use tsrs_ast::{self as ast, Kind, Node, SourceFile, TokenFlags};
use tsrs_core::P;
use tsrs_core::json::Value;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext, trim_node_range};
use crate::sonar_rules::shared as sonar;
use crate::sonar_rules::shared::jsx;
use crate::sonar_rules::shared::secrets;
use crate::utils::is_str_white_space;

const DEFAULT_NAMES: &[&str] = &["password", "pwd", "passwd", "passphrase"];
const ENTROPY_THRESHOLD: f64 = 3.0;
const MIN_PASSWORD_LENGTH: usize = 5;

/// JS `String.prototype.toLowerCase`.
pub fn js_to_lower_case(s: &str) -> String {
    s.to_lowercase()
}

// NON_CREDENTIAL_CHARS = /[\s/["'\]<>]/
fn has_non_credential_chars(value: &str) -> bool {
    value
        .chars()
        .any(|ch| is_str_white_space(ch) || matches!(ch, '/' | '[' | '"' | '\'' | ']' | '<' | '>'))
}

fn build_review_password_message() -> RuleMessage {
    RuleMessage {
        id: "reviewPassword".into(),
        description: "Review this potentially hard-coded password.".into(),
        help: String::new(),
    }
}

pub struct NoHardcodedPasswords {
    lower_case_variable_names: Vec<String>,
    literal_reg_exps: Vec<regress::Regex>,
}

impl NoHardcodedPasswords {
    pub fn new(options: &Value) -> Self {
        let obj = match options {
            Value::Array(items) => items.first().and_then(|v| match v {
                Value::Object(map) => Some(map),
                _ => None,
            }),
            Value::Object(map) => Some(map),
            _ => None,
        };
        let variable_names: Vec<String> = match obj.and_then(|map| map.get("passwordWords")) {
            Some(Value::Array(items)) => items
                .iter()
                .filter_map(|v| match v {
                    Value::String(s) => Some(s.clone()),
                    _ => None,
                })
                .collect(),
            _ => DEFAULT_NAMES.iter().copied().map(str::to_owned).collect(),
        };

        let lower_case_variable_names: Vec<String> =
            variable_names.iter().map(|name| js_to_lower_case(name)).collect();

        let literal_reg_exps: Vec<regress::Regex> = lower_case_variable_names
            .iter()
            .map(|name| {
                let source = format!("{name}=.+");
                regress::Regex::new(&source).unwrap_or_else(|err| {
                    panic!("no-hardcoded-passwords: invalid password word {name:?}: {err}")
                })
            })
            .collect();

        Self { lower_case_variable_names, literal_reg_exps }
    }
}

impl Rule for NoHardcodedPasswords {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(
            listener,
            Listener::Enter(
                Kind::VariableDeclaration
                    | Kind::BinaryExpression
                    | Kind::PropertyAssignment
                    | Kind::StringLiteral
                    | Kind::NoSubstitutionTemplateLiteral
                    | Kind::PropertyDeclaration
            )
        )
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        match listener {
            Listener::Enter(Kind::VariableDeclaration) => {
                let declaration = node.as_variable_declaration();
                let variable = binding_name_range(ctx.source_file, node);
                check_assignment(
                    ctx,
                    &self.lower_case_variable_names,
                    variable,
                    declaration.initializer(),
                );
            }
            Listener::Enter(Kind::BinaryExpression) => {
                if !sonar::is_assignment_expression(node) {
                    return;
                }
                let assignment = node.as_binary_expression();
                let left = sonar::unparen(assignment.left);
                let variable = node_text(ctx.source_file, left);
                check_assignment(
                    ctx,
                    &self.lower_case_variable_names,
                    variable,
                    Some(assignment.right()),
                );
            }
            Listener::Enter(Kind::PropertyAssignment) => {
                let property = node.as_property_assignment();
                let variable = key_text(ctx.source_file, property.name());
                check_assignment(
                    ctx,
                    &self.lower_case_variable_names,
                    variable,
                    Some(property.initializer()),
                );
            }
            Listener::Enter(Kind::StringLiteral) => {
                check_literal(ctx, &self.literal_reg_exps, node);
            }
            Listener::Enter(Kind::NoSubstitutionTemplateLiteral) => {
                check_template_literal(ctx, &self.literal_reg_exps, node);
            }
            Listener::Enter(Kind::PropertyDeclaration) => {
                // ESTree AccessorProperty is not a PropertyDefinition.
                if ast::has_accessor_modifier(node) {
                    return;
                }
                let property = node.as_property_declaration();
                let variable = key_text(ctx.source_file, property.name());
                check_assignment(
                    ctx,
                    &self.lower_case_variable_names,
                    variable,
                    property.initializer(),
                );
            }
            _ => {}
        }
    }
}

// `context.sourceCode.getText(node)` for an unparenthesised node.
fn node_text(file: P<SourceFile>, node: P<Node>) -> &'static str {
    let r = trim_node_range(file, node);
    file.text().get(r.pos as usize..r.end as usize).unwrap_or("")
}

// Text of an ESTree Property / PropertyDefinition key: the inner expression of a computed key,
// without brackets.
fn key_text(file: P<SourceFile>, name: P<Node>) -> &'static str {
    if name.kind() == Kind::ComputedPropertyName {
        return node_text(file, sonar::unparen(name.as_computed_property_name().expression));
    }
    node_text(file, name)
}

// Text of a VariableDeclarator id: typescript-estree extends the id to the end of its type
// annotation.
fn binding_name_range(file: P<SourceFile>, declarator: P<Node>) -> &'static str {
    let declaration = declarator.as_variable_declaration();
    let name = declaration.name();
    let r = trim_node_range(file, name);
    let mut end = r.end as usize;
    if let Some(type_node) = sonar::estree_type_annotation(declaration.type_()) {
        end = type_node.end().expect_source("lint nodes are parsed source nodes") as usize;
    }
    file.text().get(r.pos as usize..end).unwrap_or("")
}

fn check_assignment(
    ctx: &mut RuleContext<'_>,
    patterns: &[String],
    variable: &str,
    initializer: Option<P<Node>>,
) {
    let Some(initializer) = initializer else {
        return;
    };
    let initializer = sonar::unparen(initializer);
    if !find_value_suspect(initializer) {
        return;
    }
    let lower_variable = js_to_lower_case(variable);
    if patterns.iter().any(|pattern| lower_variable.contains(pattern.as_str())) {
        ctx.report_node(initializer, build_review_password_message());
    }
}

// `node.quasis[0].value.cooked` (`None` for invalid escape).
fn static_template_cooked(node: P<Node>) -> Option<&'static str> {
    if node
        .as_no_substitution_template_literal()
        .template_flags()
        .intersects(TokenFlags::ContainsInvalidEscape)
    {
        return None;
    }
    Some(node.text())
}

fn is_suspect_value(value: &str) -> bool {
    sonar::utf16_length(value) >= MIN_PASSWORD_LENGTH
        && !has_non_credential_chars(value)
        && !secrets::is_excluded_secret_value(value)
        && has_high_entropy(value)
}

fn find_value_suspect(node: P<Node>) -> bool {
    let node = sonar::unparen(node);
    if sonar::is_static_template_literal(node) {
        return static_template_cooked(node).is_some_and(is_suspect_value);
    }
    if sonar::is_string_literal(node) {
        return is_suspect_value(node.text());
    }
    if node.kind() == Kind::ConditionalExpression {
        let conditional = node.as_conditional_expression();
        return find_value_suspect(conditional.when_true)
            || find_value_suspect(conditional.when_false);
    }
    if sonar::is_logical_expression(node) {
        let logical = node.as_binary_expression();
        if matches!(
            logical.operator_token.kind(),
            Kind::QuestionQuestionToken | Kind::BarBarToken
        ) {
            return find_value_suspect(logical.right());
        }
    }
    false
}

fn check_literal(ctx: &mut RuleContext<'_>, patterns: &[regress::Regex], literal: P<Node>) {
    if !sonar::is_string_literal(literal) {
        return;
    }
    let value = if literal.parent().is_some_and(|p| p.kind() == Kind::JsxAttribute) {
        Cow::Owned(jsx::unescape_string_literal_text(literal.text()))
    } else {
        Cow::Borrowed(literal.text())
    };
    check_string_value(ctx, patterns, &value, literal);
}

fn check_template_literal(
    ctx: &mut RuleContext<'_>,
    patterns: &[regress::Regex],
    template_literal: P<Node>,
) {
    if !sonar::is_static_template_literal(template_literal) {
        return;
    }
    let Some(value) = static_template_cooked(template_literal) else {
        return;
    };
    check_string_value(ctx, patterns, value, template_literal);
}

fn check_string_value(
    ctx: &mut RuleContext<'_>,
    patterns: &[regress::Regex],
    value: &str,
    node: P<Node>,
) {
    if patterns.is_empty() {
        return;
    }
    let lower_value = js_to_lower_case(value);
    let mut value_units: Option<Vec<u16>> = None;
    for pattern in patterns {
        let Some(m) = pattern.find(&lower_value) else {
            continue;
        };
        let units = value_units.get_or_insert_with(|| value.encode_utf16().collect());
        let match_index = sonar::byte_offset_to_utf16_index(&lower_value, m.start());
        let Some(eq_index) = index_of_unit(units, u16::from(b'='), match_index) else {
            continue;
        };
        let password_units = extract_password_value(units, eq_index);
        let password_value = String::from_utf16_lossy(password_units);
        if password_units.len() >= MIN_PASSWORD_LENGTH
            && !secrets::is_excluded_secret_value(&password_value)
            && has_high_entropy(&password_value)
        {
            ctx.report_node(node, build_review_password_message());
            return;
        }
    }
}

// `str.indexOf(unit, from)` on UTF-16 code units.
fn index_of_unit(units: &[u16], unit: u16, from: usize) -> Option<usize> {
    units.get(from..)?.iter().position(|&u| u == unit).map(|offset| from + offset)
}

fn extract_password_value(value: &[u16], eq_index: usize) -> &[u16] {
    let password_part = &value[eq_index + 1..];
    match find_next_separator(password_part) {
        Some(next_sep) => &password_part[..next_sep],
        None => password_part,
    }
}

fn find_next_separator(units: &[u16]) -> Option<usize> {
    const SEPARATORS: [u16; 3] = [b'&' as u16, b' ' as u16, b';' as u16];
    SEPARATORS.into_iter().filter_map(|sep| index_of_unit(units, sep, 0)).min()
}

fn has_high_entropy(value: &str) -> bool {
    secrets::shannon_entropy(value) > ENTROPY_THRESHOLD
}
