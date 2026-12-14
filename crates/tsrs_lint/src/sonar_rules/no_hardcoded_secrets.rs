// SonarQube JavaScript Plugin
// Copyright (C) SonarSource Sàrl
// mailto:info AT sonarsource DOT com
//
// You can redistribute and/or modify this program under the terms of
// the Sonar Source-Available License Version 1, as published by SonarSource Sàrl.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.
// See the Sonar Source-Available License for more details.
//
// You should have received a copy of the Sonar Source-Available License
// along with this program; if not, see https://sonarsource.com/license/ssal/

//! Port of `SonarJS` rule `no-hardcoded-secrets` (S6418) from
//! `internal/rules/no_hardcoded_secrets`.

use std::borrow::Cow;

use tsrs_ast::{self as ast, Kind, ModifierFlags, Node};
use tsrs_core::P;
use tsrs_core::json::Value;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};
use crate::sonar_rules::shared as sonar;
use crate::sonar_rules::shared::secrets;

pub const DEFAULT_SECRET_WORDS: &str = "api[_.-]?key,auth,credential,secret,token";
const DEFAULT_RANDOMNESS_SENSIBILITY: f64 = 5.0;

fn build_message(name: &str) -> RuleMessage {
    RuleMessage {
        id: "message".into(),
        description: format!(
            r#""{name}" detected here, make sure this is not a hard-coded secret."#
        ),
        help: String::new(),
    }
}

/// `[a-zA-Z0-9_.+/~$-]`.
fn is_post_validation_first_char(c: u8) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b'+' | b'/' | b'~' | b'$' | b'-')
}

/// Evaluates `POSTVALIDATION_PATTERN.test(value)`, where:
/// `/[a-zA-Z0-9_.+/~$-]([a-zA-Z0-9_.+/=~$-]|\\\\\\\\(?![ntr"])){14,1022}[a-zA-Z0-9_.+/=~$-]/`.
pub fn value_passes_post_validation(value: &str) -> bool {
    const MIN_ITEMS: usize = 14;
    const MAX_ITEMS: usize = 1022;
    let bytes = value.as_bytes();
    // Kinds of atoms in the current segment:
    // b'A' first-class char, b'B' body-only char ('='), b'T' token of four backslashes.
    let mut atoms: Vec<u8> = Vec::new();
    // pref_a[k] is the number of 'A' atoms among atoms[..k].
    let mut pref_a: Vec<usize> = vec![0];

    let reset = |atoms: &mut Vec<u8>, pref_a: &mut Vec<usize>| {
        atoms.clear();
        pref_a.truncate(1);
    };

    // Adds an atom and reports whether a match now ends on it.
    let push = |kind: u8, atoms: &mut Vec<u8>, pref_a: &mut Vec<usize>| -> bool {
        atoms.push(kind);
        let mut n = *pref_a.last().unwrap_or(&0);
        if kind == b'A' {
            n += 1;
        }
        pref_a.push(n);
        if kind == b'T' {
            return false;
        }
        // The match starts at atom i and ends at atom k with 15 <= k-i <= 1023.
        let k = atoms.len() - 1;
        let Some(hi) = k.checked_sub(MIN_ITEMS + 1) else {
            return false;
        };
        let lo = k.saturating_sub(MAX_ITEMS + 1);
        pref_a[hi + 1] - pref_a[lo] > 0
    };

    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        if c == b'\\' {
            let mut j = i;
            while j < bytes.len() && bytes[j] == b'\\' {
                j += 1;
            }
            let run = j - i;
            if run.is_multiple_of(4)
                && j < bytes.len()
                && !matches!(bytes[j], b'n' | b't' | b'r' | b'"')
            {
                for _ in 0..(run / 4) {
                    push(b'T', &mut atoms, &mut pref_a);
                }
            } else {
                reset(&mut atoms, &mut pref_a);
            }
            i = j;
        } else if is_post_validation_first_char(c) {
            if push(b'A', &mut atoms, &mut pref_a) {
                return true;
            }
            i += 1;
        } else if c == b'=' {
            if push(b'B', &mut atoms, &mut pref_a) {
                return true;
            }
            i += 1;
        } else {
            reset(&mut atoms, &mut pref_a);
            i += 1;
        }
    }
    false
}

/// One compiled secret-word matcher.
///
/// `clean_input` is set when the word has neither U+017F nor U+212A, so those code points can be
/// mapped to U+FFFD before matching to preserve non-unicode JS `/i` case-folding semantics inside
/// character classes.
pub struct SecretWordRegexp {
    re: regress::Regex,
    clean_input: bool,
}

fn clean_js_ignore_case_fold_only(value: &str) -> Cow<'_, str> {
    if value.is_ascii() || !value.contains(['\u{017f}', '\u{212a}']) {
        return Cow::Borrowed(value);
    }
    Cow::Owned(
        value
            .chars()
            .map(|ch| if ch == '\u{017f}' || ch == '\u{212a}' { '\u{fffd}' } else { ch })
            .collect(),
    )
}

/// Rewrites an unescaped `.` outside a character class to `[^\n\r\u2028\u2029]` and rejects
/// `(?` groups other than `(?:`, `(?=`, `(?!`, or `(?<` (such as inline flags `(?i)`).
fn translate_js_word(word: &str) -> Option<String> {
    let mut out = String::with_capacity(word.len());
    let mut in_class = false;
    let mut chars = word.char_indices();
    while let Some((idx, ch)) = chars.next() {
        if ch == '\\' {
            out.push(ch);
            if let Some((_, next)) = chars.next() {
                out.push(next);
            }
            continue;
        }
        if in_class {
            if ch == ']' {
                in_class = false;
            }
            out.push(ch);
            continue;
        }
        match ch {
            '[' => {
                in_class = true;
                out.push(ch);
            }
            '.' => {
                out.push_str(r"[^\n\r\u2028\u2029]");
            }
            '\u{017f}' => {
                out.push_str(r"(?-i:\u017f)");
            }
            '\u{212a}' => {
                out.push_str(r"(?-i:\u212a)");
            }
            '(' if word[idx..].starts_with("(?") => {
                let rest = &word[idx + 2..];
                if !rest.starts_with(':')
                    && !rest.starts_with('=')
                    && !rest.starts_with('!')
                    && !rest.starts_with('<')
                {
                    return None;
                }
                out.push(ch);
            }
            _ => out.push(ch),
        }
    }
    Some(out)
}

fn compile_secret_word_regexps(secret_words: &str) -> Result<Vec<SecretWordRegexp>, String> {
    let mut result = Vec::new();
    for word in secret_words.split(',') {
        let Some(translated) = translate_js_word(word) else {
            return Err(format!("SyntaxError: Invalid group in /({word})/i"));
        };
        let re = regress::Regex::with_flags(&format!("({translated})"), "i")
            .map_err(|err| err.to_string())?;
        result.push(SecretWordRegexp {
            re,
            clean_input: !word.contains(['\u{017f}', '\u{212a}']),
        });
    }
    Ok(result)
}

/// Compiles comma-separated `secretWords` regexes, falling back to [`DEFAULT_SECRET_WORDS`]
/// on any invalid pattern.
pub fn build_secret_word_regexps(secret_words: &str) -> Vec<SecretWordRegexp> {
    match compile_secret_word_regexps(secret_words) {
        Ok(result) => result,
        Err(err) => {
            eprintln!(
                r#"Invalid characters provided to rule S6418 'no-hardcoded-secrets' parameter "secretWords": "{secret_words}" falling back to default: "{DEFAULT_SECRET_WORDS}". Error: {err}"#
            );
            compile_secret_word_regexps(DEFAULT_SECRET_WORDS)
                .expect("default secretWords regexes must compile")
        }
    }
}

/// Reports whether any compiled secret-word pattern matches `value`.
pub fn is_secret_word(secret_word_regexps: &[SecretWordRegexp], value: &str) -> bool {
    let cleaned = clean_js_ignore_case_fold_only(value);
    for pattern in secret_word_regexps {
        let input = if pattern.clean_input { cleaned.as_ref() } else { value };
        if pattern.re.find(input).is_some() {
            return true;
        }
    }
    false
}

/// Reports whether an assignment `BinaryExpression` is, in `ESTree`, an `AssignmentPattern`:
/// the default `a = 1` of an element of a destructuring array assignment or of a property
/// value of a destructuring object assignment.
fn is_assignment_pattern_element(node: P<Node>) -> bool {
    let Some(parent) = node.parent() else {
        return false;
    };
    match parent.kind() {
        Kind::ArrayLiteralExpression => sonar::is_destructuring_pattern(parent),
        Kind::PropertyAssignment => {
            parent.as_property_assignment().initializer() == node
                && parent.parent().is_some_and(sonar::is_destructuring_pattern)
        }
        _ => false,
    }
}

/// `ESTree` `Property.key` / `PropertyDefinition.key`.
fn property_key(name: Option<P<Node>>) -> Option<P<Node>> {
    let name = name?;
    if name.kind() == Kind::ComputedPropertyName {
        return Some(sonar::unparen(name.as_computed_property_name().expression));
    }
    Some(name)
}

pub struct NoHardcodedSecrets {
    secret_word_regexps: Vec<SecretWordRegexp>,
    randomness_sensibility: f64,
}

impl NoHardcodedSecrets {
    pub fn new(options: &Value) -> Self {
        let mut secret_words = DEFAULT_SECRET_WORDS.to_owned();
        let mut randomness_sensibility = DEFAULT_RANDOMNESS_SENSIBILITY;
        let obj = match options {
            Value::Array(items) => items.first().and_then(|v| match v {
                Value::Object(map) => Some(map),
                _ => None,
            }),
            Value::Object(map) => Some(map),
            _ => None,
        };
        if let Some(map) = obj {
            if let Some(Value::String(words)) = map.get("secretWords") {
                secret_words.clone_from(words);
            }
            match map.get("randomnessSensibility") {
                Some(&Value::Number(n)) if n.is_finite() => randomness_sensibility = n,
                Some(&Value::Integer(n)) => randomness_sensibility = n as f64,
                _ => {}
            }
        }
        Self {
            secret_word_regexps: build_secret_word_regexps(&secret_words),
            randomness_sensibility,
        }
    }

    fn entropy_should_raise(&self, value: &str) -> bool {
        secrets::shannon_entropy(value) > self.randomness_sensibility
    }

    fn find_key_suspect(&self, node: Option<P<Node>>) -> &'static str {
        let Some(node) = node else {
            return "";
        };
        if sonar::has_chain_expression_parent(node) {
            return "";
        }
        if sonar::is_identifier(Some(node), &[])
            && is_secret_word(&self.secret_word_regexps, node.text())
        {
            return node.text();
        }
        if sonar::is_string_literal(node)
            && is_secret_word(&self.secret_word_regexps, node.text())
        {
            return node.text();
        }
        if sonar::is_member_expression(node) {
            return self.find_key_suspect(sonar::member_property(node));
        }
        ""
    }

    fn find_value_suspect(&self, node: Option<P<Node>>) -> Option<P<Node>> {
        let node = sonar::unparen(node?);
        if sonar::is_string_literal(node) {
            let text = node.text();
            if value_passes_post_validation(text)
                && !secrets::is_excluded_secret_value(text)
                && self.entropy_should_raise(text)
            {
                return Some(node);
            }
        }
        // Check ternary expressions (ConditionalExpression)
        if node.kind() == Kind::ConditionalExpression {
            let cond = node.as_conditional_expression();
            if let Some(suspect) = self.find_value_suspect(Some(cond.when_true)) {
                return Some(suspect);
            }
            return self.find_value_suspect(Some(cond.when_false));
        }
        None
    }

    fn handle_assignment_expression(&self, ctx: &mut RuleContext<'_>, node: P<Node>) {
        let expr = node.as_binary_expression();
        let key_suspect = self.find_key_suspect(Some(sonar::unparen(expr.left)));
        let right = sonar::unparen(expr.right());
        let value_expr = if sonar::is_logical_expression(right)
            && matches!(
                right.as_binary_expression().operator_token.kind(),
                Kind::QuestionQuestionToken | Kind::BarBarToken
            ) {
            right.as_binary_expression().right()
        } else {
            right
        };
        let value_suspect = self.find_value_suspect(Some(value_expr));
        if !key_suspect.is_empty() && value_suspect.is_some() {
            ctx.report_node(right, build_message(key_suspect));
        }
    }

    fn handle_assignment_pattern(
        &self,
        ctx: &mut RuleContext<'_>,
        left: Option<P<Node>>,
        right: P<Node>,
    ) {
        let key_suspect = self.find_key_suspect(left.map(sonar::unparen));
        let value_suspect = self.find_value_suspect(Some(right));
        if !key_suspect.is_empty() && value_suspect.is_some() {
            ctx.report_node(sonar::unparen(right), build_message(key_suspect));
        }
    }

    fn handle_property_and_property_definition(
        &self,
        ctx: &mut RuleContext<'_>,
        name: Option<P<Node>>,
        value: Option<P<Node>>,
    ) {
        let key_suspect = self.find_key_suspect(property_key(name));
        let value_suspect = self.find_value_suspect(value);
        if !key_suspect.is_empty()
            && value_suspect.is_some()
            && let Some(val) = value
        {
            ctx.report_node(sonar::unparen(val), build_message(key_suspect));
        }
    }

    fn handle_variable_declarator(&self, ctx: &mut RuleContext<'_>, node: P<Node>) {
        let decl = node.as_variable_declaration();
        let key_suspect = self.find_key_suspect(Some(decl.name()));
        let init = decl.initializer();
        let value_suspect = self.find_value_suspect(init);
        if !key_suspect.is_empty()
            && value_suspect.is_some()
            && let Some(init_node) = init
        {
            ctx.report_node(sonar::unparen(init_node), build_message(key_suspect));
        }
    }
}

impl Rule for NoHardcodedSecrets {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(
            listener,
            Listener::Enter(
                Kind::BinaryExpression
                    | Kind::Parameter
                    | Kind::BindingElement
                    | Kind::ShorthandPropertyAssignment
                    | Kind::PropertyAssignment
                    | Kind::PropertyDeclaration
                    | Kind::VariableDeclaration
            )
        )
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        match listener {
            Listener::Enter(Kind::BinaryExpression) => {
                if !sonar::is_assignment_expression(node) {
                    return;
                }
                let expr = node.as_binary_expression();
                if is_assignment_pattern_element(node) {
                    self.handle_assignment_pattern(ctx, Some(expr.left), expr.right());
                } else {
                    self.handle_assignment_expression(ctx, node);
                }
            }
            Listener::Enter(Kind::Parameter) => {
                let param = node.as_parameter_declaration();
                if let Some(init) = param.initializer() {
                    self.handle_assignment_pattern(ctx, Some(param.name()), init);
                }
            }
            Listener::Enter(Kind::BindingElement) => {
                let binding = node.as_binding_element();
                if let Some(init) = binding.initializer() {
                    self.handle_assignment_pattern(ctx, binding.name(), init);
                }
            }
            Listener::Enter(Kind::ShorthandPropertyAssignment) => {
                // `({ secret = 'x' } = o)`: ESTree Property whose value is an AssignmentPattern.
                if let Some(init) =
                    node.as_shorthand_property_assignment().object_assignment_initializer()
                {
                    self.handle_assignment_pattern(ctx, node.name(), init);
                }
            }
            Listener::Enter(Kind::PropertyAssignment) => {
                self.handle_property_and_property_definition(
                    ctx,
                    node.name(),
                    Some(node.as_property_assignment().initializer()),
                );
            }
            Listener::Enter(Kind::PropertyDeclaration) => {
                // ESTree: abstract is TSAbstractPropertyDefinition, `accessor` is AccessorProperty.
                if ast::has_syntactic_modifier(node, ModifierFlags::Abstract)
                    || ast::has_syntactic_modifier(node, ModifierFlags::Accessor)
                {
                    return;
                }
                let prop = node.as_property_declaration();
                self.handle_property_and_property_definition(
                    ctx,
                    Some(prop.name()),
                    prop.initializer(),
                );
            }
            Listener::Enter(Kind::VariableDeclaration) => {
                self.handle_variable_declarator(ctx, node);
            }
            _ => {}
        }
    }
}
