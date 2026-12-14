//! Accessibility helpers ported from `internal/sonar/jsx/accessibility.go`.

use std::collections::BTreeMap;

use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use crate::rule::RuleContext;
use crate::utils::is_str_white_space;

use super::super::{
    ancestors_chain, cook_template_literal, get_property, get_value_of_expression, is_identifier,
    is_literal, is_object_expression, is_template_literal, property_value, unparen,
};
use super::aria_query::is_concrete_role;
use super::jsx::{
    attributes, children, element_of, is_jsx_element, is_jsx_element_named,
    is_jsx_expression_container, jsx_text_value, opening_element,
};
use super::jsx_ast_utils::{
    AttributeValue, AttributeValueKind, Value, ValueType, element_type, get_literal_prop_value,
    get_prop, get_prop_value, literal_value,
};

/// `HIDING_ATTRIBUTES`: attributes that can hide an element from everyone; see
/// [`get_own_hidden_state`].
pub const HIDING_ATTRIBUTES: &[&str] = &["aria-hidden", "hidden", "style"];

/// TS `HiddenState`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HiddenState {
    Hidden,
    Visible,
    Unknown,
}

impl HiddenState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Hidden => "hidden",
            Self::Visible => "visible",
            Self::Unknown => "unknown",
        }
    }
}

pub(crate) fn js_trim(s: &str) -> &str {
    s.trim_matches(is_str_white_space)
}

/// JS `s.split(/\s+/)`: a leading or trailing run of whitespace yields an empty first or last
/// element, and `""` yields `[""]`.
pub(crate) fn split_whitespace(s: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0usize;
    let mut in_run = false;
    let mut run_start = 0usize;
    for (i, ch) in s.char_indices() {
        let white = is_str_white_space(ch);
        if white && !in_run {
            in_run = true;
            run_start = i;
        } else if !white && in_run {
            in_run = false;
            parts.push(&s[start..run_start]);
            start = i;
        }
    }
    if in_run {
        parts.push(&s[start..run_start]);
        start = s.len();
    }
    parts.push(&s[start..]);
    parts
}

/// `getFirstConcreteRole(roleValue)`: the first recognized, non-abstract role in an ordered
/// fallback list; `None` is TS `undefined`.
pub fn get_first_concrete_role(role_value: &str) -> Option<String> {
    let lowered = role_value.to_lowercase();
    for name in split_whitespace(js_trim(&lowered)) {
        if is_concrete_role(name) {
            return Some(name.to_owned());
        }
    }
    None
}

/// `isPresentationTable(context, node)` for a `JSXOpeningElement`.
pub fn is_presentation_table(node: P<Node>) -> bool {
    let elem_type = get_element_type(node);
    if !elem_type.eq_ignore_ascii_case("table") {
        return false;
    }
    let Some(role) = get_prop(attributes(node), "role") else {
        return false;
    };
    let role_value = get_literal_prop_value(Some(role)).to_js_string();
    role_value.eq_ignore_ascii_case("presentation") || role_value.eq_ignore_ascii_case("none")
}

/// `getRole(node)` for a `JSXOpeningElement`: the lower-cased literal `role`; `None` is TS
/// `undefined`.
pub fn get_role(node: P<Node>) -> Option<String> {
    let role_prop = get_prop(attributes(node), "role")?;
    let role_value = get_literal_prop_value(Some(role_prop));
    if !role_value.is_string() {
        return None;
    }
    Some(role_value.str_val.to_lowercase())
}

/// `hasAccessibleNameAttribute(attributes, name)`: whether an accessible-name attribute has a
/// statically non-empty or dynamic value.
pub fn has_accessible_name_attribute(attrs: &[P<Node>], name: &str) -> bool {
    let Some(attribute) = get_prop(attrs, name) else {
        return false;
    };
    if is_non_empty_string_attribute(attribute.value)
        || is_potentially_non_empty_template_literal_attribute(attribute.value)
    {
        return true;
    }
    // Dynamic expressions are unknown statically, but nullish values should not suppress.
    if get_literal_prop_value(Some(attribute)).kind != ValueType::Null {
        return false;
    }
    let v = get_prop_value(Some(attribute));
    !matches!(v.kind, ValueType::Null | ValueType::Undefined)
}

fn is_non_empty_string_attribute(value: AttributeValue) -> bool {
    match value.kind {
        AttributeValueKind::Literal => value.node.is_some_and(|node| {
            let v = literal_value(node);
            v.is_string() && !js_trim(&v.str_val).is_empty()
        }),
        AttributeValueKind::Expression => value.node.is_some_and(|node| {
            if !is_literal(node) {
                return false;
            }
            let v = literal_value(node);
            v.is_string() && !js_trim(&v.str_val).is_empty()
        }),
        AttributeValueKind::Null | AttributeValueKind::Element => false,
    }
}

fn is_potentially_non_empty_template_literal_attribute(value: AttributeValue) -> bool {
    if value.kind != AttributeValueKind::Expression {
        return false;
    }
    let Some(node) = value.node else {
        return false;
    };
    if !is_template_literal(node) {
        return false;
    }
    if node.kind() == Kind::TemplateExpression {
        return true; // expressions.length > 0
    }
    // quasi.value.cooked is null for an invalid escape: `null?.trim() !== ''`.
    cook_template_literal(node).is_none_or(|cooked| !js_trim(&cooked).is_empty())
}

/// Checks whether an element has a direct-child `<title>` element with non-empty content.
fn has_title_child(node: P<Node>) -> bool {
    let parent = element_of(node);
    if !is_jsx_element(parent) {
        return false;
    }
    children(parent).iter().copied().any(|child| {
        is_jsx_element_named(child, &["title"])
            && children(child).iter().copied().any(|c| {
                if c.kind() == Kind::JsxText {
                    return !js_trim(&jsx_text_value(c)).is_empty();
                }
                if is_jsx_expression_container(c) {
                    return c.as_jsx_expression().expression.map(unparen).is_some_and(|expr| {
                        (!is_literal(expr) || literal_value(expr).truthy())
                            && !is_identifier(Some(expr), &["undefined"])
                    });
                }
                false
            })
    })
}

/// `hasAccessibleName(node)` for a `JSXOpeningElement`: whether it has an accessible name via
/// `aria-labelledby`, `aria-label`, or a direct-child `<title>` element (in that precedence order).
pub fn has_accessible_name(node: P<Node>) -> bool {
    let attrs = attributes(node);
    has_accessible_name_attribute(attrs, "aria-labelledby")
        || has_accessible_name_attribute(attrs, "aria-label")
        || has_title_child(node)
}

/// The `jsx-a11y` entry of `ESLint`'s `settings` that `getElementType` reads.
#[derive(Clone, Debug, Default)]
pub struct A11ySettings {
    /// `polymorphicPropName` (`""` when absent).
    pub polymorphic_prop_name: String,
    /// `polymorphicAllowList` (`None` when absent; `Some(vec![])` allows nothing).
    pub polymorphic_allow_list: Option<Vec<String>>,
    /// `components` (`None` when absent).
    pub components: Option<BTreeMap<String, String>>,
}

/// `getElementType(context)(node)` with no `jsx-a11y` settings: gives the element type of a
/// `JSXOpeningElement` as written.
pub fn get_element_type(node: P<Node>) -> String {
    element_type(node)
}

/// `getElementType(context)(node)` with explicit `jsx-a11y` settings.
pub fn get_element_type_with_settings(node: P<Node>, settings: &A11ySettings) -> String {
    let prop = if settings.polymorphic_prop_name.is_empty() {
        None
    } else {
        get_prop(attributes(node), &settings.polymorphic_prop_name)
    };
    let polymorphic_prop = prop.map_or_else(Value::undefined, |p| get_literal_prop_value(Some(p)));

    let mut raw_type = element_type(node);
    if polymorphic_prop.truthy()
        && settings
            .polymorphic_allow_list
            .as_ref()
            .is_none_or(|list| list.contains(&raw_type))
    {
        raw_type = polymorphic_prop.to_js_string();
    }

    if let Some(components) = &settings.components
        && let Some(mapped) = components.get(&raw_type)
    {
        return mapped.clone();
    }
    raw_type
}

/// `getHiddenState(node, context)` for a `JSXOpeningElement`: whether the element or an ancestor
/// is hidden via `aria-hidden`, `hidden`, or `display: none`.
pub fn get_hidden_state(node: P<Node>, ctx: &mut RuleContext<'_>) -> HiddenState {
    let mut state = HiddenState::Visible;
    // The ESTree ancestors of an opening element start with its own JSXElement.
    let mut chain = Vec::new();
    if node.kind() == Kind::JsxSelfClosingElement {
        chain.push(node);
    }
    chain.extend(ancestors_chain(node, &[]));
    for ancestor in chain {
        if !is_jsx_element(ancestor) {
            continue;
        }
        let own_state = get_own_hidden_state(attributes(opening_element(ancestor)), ctx);
        if own_state == HiddenState::Hidden {
            return HiddenState::Hidden;
        }
        if own_state == HiddenState::Unknown {
            state = HiddenState::Unknown;
        }
    }
    state
}

/// `getOwnHiddenState(attributes, context)`: like [`get_hidden_state`], for own attributes only.
///
/// An unresolvable `aria-hidden` or `hidden` gives [`HiddenState::Unknown`]; an unresolvable
/// `style` never hides.
pub fn get_own_hidden_state(attrs: &[P<Node>], ctx: &mut RuleContext<'_>) -> HiddenState {
    let states = [
        resolve_hidden_attribute(attrs, "aria-hidden", ctx, is_aria_hidden_value),
        // React renders boolean attributes for any truthy value, e.g. `hidden="false"` still hides.
        resolve_hidden_attribute(attrs, "hidden", ctx, Value::truthy),
        to_hidden_state(is_display_none(attrs, ctx)),
    ];
    if states.contains(&HiddenState::Hidden) {
        return HiddenState::Hidden;
    }
    if states.contains(&HiddenState::Unknown) {
        return HiddenState::Unknown;
    }
    HiddenState::Visible
}

fn is_aria_hidden_value(value: &Value) -> bool {
    js_trim(&value.to_js_string()).eq_ignore_ascii_case("true")
}

/// `HiddenState::Visible` when the attribute is absent, `HiddenState::Unknown` when its value
/// can't be resolved.
fn resolve_hidden_attribute(
    attrs: &[P<Node>],
    name: &str,
    ctx: &mut RuleContext<'_>,
    is_hidden: fn(&Value) -> bool,
) -> HiddenState {
    let Some(attribute) = get_prop(attrs, name) else {
        return HiddenState::Visible;
    };
    match attribute.value.kind {
        AttributeValueKind::Null => to_hidden_state(is_hidden(&Value::bool(true))),
        AttributeValueKind::Literal => attribute
            .value
            .node
            .map_or(HiddenState::Unknown, |node| to_hidden_state(is_hidden(&literal_value(node)))),
        AttributeValueKind::Expression => {
            if let Some(expr) = attribute.value.node
                && let Some(literal) = get_value_of_expression(ctx, expr, &is_literal, false)
            {
                return to_hidden_state(is_hidden(&literal_value(literal)));
            }
            HiddenState::Unknown
        }
        AttributeValueKind::Element => HiddenState::Unknown,
    }
}

fn to_hidden_state(hidden: bool) -> HiddenState {
    if hidden { HiddenState::Hidden } else { HiddenState::Visible }
}

fn is_display_none(attrs: &[P<Node>], ctx: &mut RuleContext<'_>) -> bool {
    let Some(style) = get_prop(attrs, "style") else {
        return false;
    };
    // String styles are invalid in React, so only object styles are resolved.
    if style.value.kind != AttributeValueKind::Expression {
        return false;
    }
    let Some(style_node) = style.value.node else {
        return false;
    };
    let Some(resolved_style) =
        get_value_of_expression(ctx, style_node, &is_object_expression, false)
    else {
        return false;
    };
    let (Some(display_property), _) = get_property(ctx, resolved_style, "display") else {
        return false;
    };
    let Some(prop_val) = property_value(display_property) else {
        return false;
    };
    let Some(display_value) = get_value_of_expression(ctx, prop_val, &is_literal, false) else {
        return false;
    };
    display_value.kind() == Kind::StringLiteral
        && js_trim(display_value.text()).eq_ignore_ascii_case("none")
}
