//! Port of `J-Floor/tsgolint`'s `internal/rules/solid_no_innerhtml/solid_no_innerhtml.go`.
//!
//! Disallow the `innerHTML` attribute, and the `dangerouslySetInnerHTML` prop, which
//! can lead to security vulnerabilities. Static HTML strings pass unless
//! `allowStatic` is false.

use std::borrow::Cow;
use std::sync::LazyLock;

use regex::Regex;
use tsrs_ast::{Kind, Node};
use tsrs_core::P;
use tsrs_core::json::Value;

use super::shared::solid_shared;
use crate::protocol::{Fix, Range, RuleMessage, Suggestion};
use crate::rule::{Listener, Rule, RuleContext, replace_node};

const DANGEROUS_MESSAGE: &str = "The innerHTML attribute is dangerous; passing unsanitized input can lead to security vulnerabilities.";
const CONFLICT_MESSAGE: &str = "The innerHTML attribute should not be used on an element with child elements; they will be overwritten.";
const NOT_HTML_MESSAGE: &str = "The string passed to innerHTML does not appear to be valid HTML.";
const USE_INNER_TEXT_MESSAGE: &str = "For text content, using innerText is clearer and safer.";
const DANGEROUSLY_SET_INNER_HTML_MESSAGE: &str =
    "The dangerouslySetInnerHTML prop is not supported; use innerHTML instead.";

/// Tag list the `is-html` package (2.0.0) matches against, from `html-tags` 3.3.1.
const HTML_TAGS: &[&str] = &[
    "a",
    "abbr",
    "address",
    "area",
    "article",
    "aside",
    "audio",
    "b",
    "base",
    "bdi",
    "bdo",
    "blockquote",
    "body",
    "br",
    "button",
    "canvas",
    "caption",
    "cite",
    "code",
    "col",
    "colgroup",
    "data",
    "datalist",
    "dd",
    "del",
    "details",
    "dfn",
    "dialog",
    "div",
    "dl",
    "dt",
    "em",
    "embed",
    "fieldset",
    "figcaption",
    "figure",
    "footer",
    "form",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "head",
    "header",
    "hgroup",
    "hr",
    "html",
    "i",
    "iframe",
    "img",
    "input",
    "ins",
    "kbd",
    "label",
    "legend",
    "li",
    "link",
    "main",
    "map",
    "mark",
    "math",
    "menu",
    "menuitem",
    "meta",
    "meter",
    "nav",
    "noscript",
    "object",
    "ol",
    "optgroup",
    "option",
    "output",
    "p",
    "param",
    "picture",
    "pre",
    "progress",
    "q",
    "rb",
    "rp",
    "rt",
    "rtc",
    "ruby",
    "s",
    "samp",
    "script",
    "search",
    "section",
    "select",
    "slot",
    "small",
    "source",
    "span",
    "strong",
    "style",
    "sub",
    "summary",
    "sup",
    "svg",
    "table",
    "tbody",
    "td",
    "template",
    "textarea",
    "tfoot",
    "th",
    "thead",
    "time",
    "title",
    "tr",
    "track",
    "u",
    "ul",
    "var",
    "video",
    "wbr",
];

static BASIC_HTML: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\s?<!doctype html>|(<html\b[^>]*>|<body\b[^>]*>|<x-[^>]+>)+")
        .expect("valid regex")
});

static FULL_HTML: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(&build_full_pattern()).expect("valid regex"));

fn build_full_pattern() -> String {
    let mut parts = Vec::with_capacity(HTML_TAGS.len());
    for &tag in HTML_TAGS {
        parts.push(format!(r"<{tag}\b[^>]*>"));
    }
    format!("(?i){}", parts.join("|"))
}

/// Matches `is-html`: the string contains a doctype, a known tag or an `x-` element.
fn is_html(value: &str) -> bool {
    BASIC_HTML.is_match(value) || FULL_HTML.is_match(value)
}

pub struct SolidNoInnerhtml {
    allow_static: bool,
}

impl SolidNoInnerhtml {
    pub fn new(options: &Value) -> Result<Self, String> {
        let obj = match options {
            Value::Null => None,
            Value::Object(map) => Some(map),
            Value::Array(items) => match items.first() {
                None | Some(Value::Null) => None,
                Some(Value::Object(map)) => Some(map),
                Some(_) => return Err("solid-no-innerhtml: options must be an object".into()),
            },
            _ => return Err("solid-no-innerhtml: options must be an object".into()),
        };
        let allow_static = match obj.and_then(|map| map.get("allowStatic")) {
            None | Some(Value::Null) => true,
            Some(Value::Bool(value)) => *value,
            Some(_) => return Err("solid-no-innerhtml: allowStatic must be a boolean".into()),
        };
        Ok(Self { allow_static })
    }
}

impl Rule for SolidNoInnerhtml {
    fn listens_to(&self, listener: Listener) -> bool {
        listener == Listener::Enter(Kind::JsxAttribute)
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, context: &mut RuleContext<'_>) {
        if listener != Listener::Enter(Kind::JsxAttribute) {
            return;
        }
        match prop_name(node).as_ref() {
            "dangerouslySetInnerHTML" => check_dangerously_set(context, node),
            "innerHTML" => check_inner_html(context, node, self.allow_static),
            _ => {}
        }
    }
}

fn report(context: &mut RuleContext<'_>, node: P<Node>, id: &str, message: &str) {
    context.report_node(
        node,
        RuleMessage { id: id.into(), description: message.into(), help: String::new() },
    );
}

fn check_dangerously_set(context: &mut RuleContext<'_>, attr: P<Node>) {
    let jsx_attr = attr.as_jsx_attribute();
    let Some(initializer) = jsx_attr.initializer else {
        report(context, attr, "dangerouslySetInnerHTML", DANGEROUSLY_SET_INNER_HTML_MESSAGE);
        return;
    };
    if initializer.kind() != Kind::JsxExpression {
        report(context, attr, "dangerouslySetInnerHTML", DANGEROUSLY_SET_INNER_HTML_MESSAGE);
        return;
    }
    let Some(raw_object) = initializer.as_jsx_expression().expression else {
        report(context, attr, "dangerouslySetInnerHTML", DANGEROUSLY_SET_INNER_HTML_MESSAGE);
        return;
    };
    let object = solid_shared::unparen(raw_object);
    if object.kind() != Kind::ObjectLiteralExpression {
        report(context, attr, "dangerouslySetInnerHTML", DANGEROUSLY_SET_INNER_HTML_MESSAGE);
        return;
    }
    let properties = object.as_object_literal_expression().properties.nodes();
    if properties.len() != 1 {
        report(context, attr, "dangerouslySetInnerHTML", DANGEROUSLY_SET_INNER_HTML_MESSAGE);
        return;
    }
    let Some(value) = html_value(properties[0]) else {
        report(context, attr, "dangerouslySetInnerHTML", DANGEROUSLY_SET_INNER_HTML_MESSAGE);
        return;
    };
    let file = context.source_file;
    context.report_node_with_fixes(
        attr,
        RuleMessage {
            id: "dangerouslySetInnerHTML".into(),
            description: DANGEROUSLY_SET_INNER_HTML_MESSAGE.into(),
            help: String::new(),
        },
        || {
            let attr_range = solid_shared::range(file, attr);
            // ESTree's value range leaves out parentheses.
            let value_range = solid_shared::range(file, solid_shared::unparen(value));
            vec![
                Fix {
                    range: Range { pos: attr_range.pos, end: value_range.pos },
                    text: "innerHTML={".into(),
                },
                Fix {
                    range: Range { pos: value_range.end, end: attr_range.end },
                    text: "}".into(),
                },
            ]
        },
    );
}

fn check_inner_html(context: &mut RuleContext<'_>, attr: P<Node>, allow_static: bool) {
    let jsx_attr = attr.as_jsx_attribute();
    if !allow_static {
        report(context, attr, "dangerous", DANGEROUS_MESSAGE);
        return;
    }
    let mut value_node = jsx_attr.initializer;
    if let Some(value) = value_node
        && value.kind() == Kind::JsxExpression
    {
        value_node = value.as_jsx_expression().expression;
    }
    let Some(html) = value_node.and_then(solid_shared::static_string) else {
        report(context, attr, "dangerous", DANGEROUS_MESSAGE);
        return;
    };
    let file = context.source_file;
    if !is_html(&html) {
        context.report_node_with_suggestions(
            attr,
            RuleMessage {
                id: "notHtml".into(),
                description: NOT_HTML_MESSAGE.into(),
                help: String::new(),
            },
            || {
                vec![Suggestion {
                    message: RuleMessage {
                        id: "useInnerText".into(),
                        description: USE_INNER_TEXT_MESSAGE.into(),
                        help: String::new(),
                    },
                    fixes: vec![replace_node(file, jsx_attr.name(), "innerText".into())],
                }]
            },
        );
        return;
    }
    // ESTree's JSXElement: the parent of an opening element. A self-closing
    // element has no children, so it never conflicts.
    let Some(opening) = attr.parent().and_then(|p| p.parent()) else {
        return;
    };
    if opening.kind() != Kind::JsxOpeningElement {
        return;
    }
    if let Some(element) = opening.parent()
        && element.kind() == Kind::JsxElement
        && !element.as_jsx_element().children.nodes().is_empty()
    {
        report(context, element, "conflict", CONFLICT_MESSAGE);
    }
}

/// The attribute name, with a namespace as `"ns:name"`.
fn prop_name(attr: P<Node>) -> Cow<'static, str> {
    let name = attr.as_jsx_attribute().name();
    if name.kind() == Kind::JsxNamespacedName {
        let namespaced = name.as_jsx_namespaced_name();
        Cow::Owned(format!("{}:{}", namespaced.namespace.text(), namespaced.name.text()))
    } else {
        Cow::Borrowed(name.text())
    }
}

/// The expression of a `__html` property, or `None` when the property is not one:
/// the shape the `dangerouslySetInnerHTML` fix can rewrite.
fn html_value(property: P<Node>) -> Option<P<Node>> {
    match property.kind() {
        Kind::PropertyAssignment => {
            let assignment = property.as_property_assignment();
            is_html_key(assignment.name()).then(|| assignment.initializer())
        }
        Kind::ShorthandPropertyAssignment => property.name().filter(|&name| is_html_key(name)),
        _ => None,
    }
}

fn is_html_key(name: P<Node>) -> bool {
    name.kind() == Kind::Identifier && name.text() == "__html"
}
