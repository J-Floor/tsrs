//! Accessible name and static `href` computation for
//! `links-identical-texts-different-targets` (S1101), ported from
//! `internal/rules/links_identical_texts_different_targets/accessible_name.go`.

use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use crate::sonar_rules::shared as sonar;
use crate::sonar_rules::shared::jsx;
use crate::utils::is_str_white_space;

const ARIA_LABELLEDBY: &str = "aria-labelledby";
const ARIA_LABEL: &str = "aria-label";

/// Namespaces an `aria-labelledby`-derived key so it can never collide with a text/`aria-label` name.
const LABELLEDBY_KEY_PREFIX: &str = " labelledby:";

/// `value` of an `ESTree` string `Literal`: the whole value of a JSX attribute has its HTML
/// entities decoded.
fn string_literal_value(node: P<Node>) -> String {
    if node.parent().is_some_and(|p| p.kind() == Kind::JsxAttribute) {
        jsx::unescape_string_literal_text(node.text())
    } else {
        node.text().to_owned()
    }
}

/// Only a string literal or an expression-free template literal is accepted; anything else is
/// treated as dynamic.
pub(super) fn get_static_href(value: jsx::AttributeValue) -> Option<String> {
    match value.kind {
        jsx::AttributeValueKind::Literal => {
            let node = value.node?;
            (node.kind() == Kind::StringLiteral).then(|| string_literal_value(node))
        }
        jsx::AttributeValueKind::Expression => {
            let expression = value.node?;
            if expression.kind() == Kind::StringLiteral {
                return Some(expression.text().to_owned());
            }
            if sonar::is_template_literal(expression) {
                return sonar::cook_template_literal(expression);
            }
            None
        }
        jsx::AttributeValueKind::Null | jsx::AttributeValueKind::Element => None,
    }
}

/// Accessible name precedence per accname: `aria-labelledby` > `aria-label` > text content > `title`.
/// Drifts from `sonar-html`'s S1101, which has no `title` fallback and uses raw text content
/// (ignoring nested `alt`, `aria-label` and `aria-hidden`).
pub(super) fn compute_accessible_name(
    element: P<Node>,
    attributes: &[P<Node>],
    element_type: fn(P<Node>) -> String,
) -> Option<String> {
    match resolve_name_step(attributes, ARIA_LABELLEDBY, normalize_id_ref_list) {
        NameStep::Undefined => {}
        // Best effort: compares the referenced id(s) directly rather than resolving them to a name.
        NameStep::Null => return None,
        NameStep::Value(value) => return Some(format!("{LABELLEDBY_KEY_PREFIX}{value}")),
    }

    match resolve_name_step(attributes, ARIA_LABEL, normalize_accessible_name) {
        NameStep::Undefined => {}
        NameStep::Null => return None,
        NameStep::Value(value) => return Some(value),
    }

    let text_content = compute_text_content(jsx::children(element), element_type)?;
    let normalized_text = normalize_accessible_name(&text_content);
    if !normalized_text.is_empty() {
        return Some(normalized_text);
    }

    match resolve_name_step(attributes, "title", normalize_accessible_name) {
        NameStep::Value(value) => Some(value),
        NameStep::Undefined | NameStep::Null => None,
    }
}

enum NameStep {
    Undefined,
    Null,
    Value(String),
}

/// One precedence step: `Undefined` falls through, `Null` means unresolvable, `Value` is the name.
fn resolve_name_step(
    attributes: &[P<Node>],
    prop: &str,
    normalize: fn(&str) -> String,
) -> NameStep {
    let Some(attribute) = jsx::get_prop(attributes, prop) else {
        return NameStep::Undefined;
    };
    let Some(static_value) = jsx::get_static_text(attribute.value) else {
        // An unresolvable value is very likely non-empty at runtime, so exclude rather than guess.
        return NameStep::Null;
    };
    let normalized = normalize(&static_value);
    if normalized.is_empty() { NameStep::Undefined } else { NameStep::Value(normalized) }
}

fn compute_text_content(
    children: &[P<Node>],
    element_type: fn(P<Node>) -> String,
) -> Option<String> {
    let mut text = String::new();
    for &child in children {
        let contribution = compute_child_contribution(child, element_type)?;
        text.push_str(&contribution);
    }
    Some(text)
}

fn compute_child_contribution(
    child: P<Node>,
    element_type: fn(P<Node>) -> String,
) -> Option<String> {
    if child.kind() == Kind::JsxText {
        return Some(jsx::jsx_text_value(child));
    }
    if jsx::is_jsx_expression_container(child) {
        return compute_expression_container_contribution(child.as_jsx_expression().expression);
    }
    if jsx::is_jsx_element(child) {
        return compute_element_child_contribution(child, element_type);
    }
    if child.kind() == Kind::JsxFragment {
        return compute_text_content(jsx::children(child), element_type);
    }
    // JSXSpreadChild and anything else: not statically resolvable.
    None
}

fn compute_expression_container_contribution(expression: Option<P<Node>>) -> Option<String> {
    // `expression` is None for a JSXEmptyExpression.
    let Some(expr) = expression else {
        return Some(String::new());
    };
    let expr = sonar::unparen(expr);
    if sonar::is_identifier(Some(expr), &["undefined"]) {
        return Some(String::new());
    }
    sonar::get_static_expression_value(expr)
}

/// A nested element's own name: `aria-labelledby` (unresolvable) > `aria-label` > `<img alt>` >
/// its text.
fn compute_element_child_contribution(
    child: P<Node>,
    element_type: fn(P<Node>) -> String,
) -> Option<String> {
    let opening = jsx::opening_element(child);
    let attributes = jsx::attributes(opening);

    match aria_hidden_state(attributes) {
        AriaHiddenState::Unknown => return None,
        AriaHiddenState::Hidden => return Some(String::new()),
        AriaHiddenState::Visible => {}
    }

    // Named by an element we never resolve, so this contribution is unresolvable - unless the id
    // list itself resolves to empty, which names nothing and falls through like the anchor's own.
    if !matches!(
        resolve_name_step(attributes, ARIA_LABELLEDBY, normalize_id_ref_list),
        NameStep::Undefined
    ) {
        return None;
    }

    // A nested element's own aria-label overrides its content, e.g. a nested `<svg aria-label>`.
    match resolve_name_step(attributes, ARIA_LABEL, ToOwned::to_owned) {
        NameStep::Null => return None,
        NameStep::Value(value) => return Some(value),
        NameStep::Undefined => {}
    }

    if element_type(opening).eq_ignore_ascii_case("img") {
        let Some(alt_attribute) = jsx::get_prop(attributes, "alt") else {
            return Some(String::new());
        };
        return jsx::get_static_text(alt_attribute.value);
    }

    compute_text_content(jsx::children(child), element_type)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum AriaHiddenState {
    Hidden,
    Visible,
    Unknown,
}

fn aria_hidden_state(attributes: &[P<Node>]) -> AriaHiddenState {
    let Some(attribute) = jsx::get_prop(attributes, "aria-hidden") else {
        return AriaHiddenState::Visible;
    };
    let literal = jsx::get_literal_prop_value(Some(attribute));
    if literal.kind == jsx::ValueType::Bool {
        if literal.bool_val { AriaHiddenState::Hidden } else { AriaHiddenState::Visible }
    } else {
        AriaHiddenState::Unknown
    }
}

/// `value.replace(/\s+/g, ' ').trim()`.
fn collapse_spaces(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut pending_space = false;
    for ch in value.chars() {
        if is_str_white_space(ch) {
            pending_space = !out.is_empty();
            continue;
        }
        if pending_space {
            out.push(' ');
            pending_space = false;
        }
        out.push(ch);
    }
    out
}

fn normalize_accessible_name(value: &str) -> String {
    collapse_spaces(value).to_lowercase()
}

/// Unlike [`normalize_accessible_name`], this does not case-fold: `IDREFs` (`WAI-ARIA`/`HTML`)
/// are case-sensitive.
fn normalize_id_ref_list(value: &str) -> String {
    collapse_spaces(value)
}
