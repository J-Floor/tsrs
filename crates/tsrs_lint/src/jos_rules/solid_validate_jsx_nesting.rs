//! Port of `J-Floor/tsgolint`'s `internal/rules/solid_validate_jsx_nesting/`.
//!
//! Disallow HTML nesting the browser refuses to keep, like `<p><div /></p>`,
//! which silently renders a different DOM than the JSX describes. Combines
//! `solid_validate_jsx_nesting.go` and `html_nesting.go`.

use std::borrow::Cow;

use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};

#[derive(Default)]
pub struct SolidValidateJsxNesting;

impl Rule for SolidValidateJsxNesting {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(listener, Listener::Enter(Kind::JsxElement | Kind::JsxSelfClosingElement))
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, context: &mut RuleContext<'_>) {
        if !matches!(listener, Listener::Enter(Kind::JsxElement | Kind::JsxSelfClosingElement)) {
            return;
        }
        let Some(child) = dom_tag_name(node) else {
            return;
        };
        if let Some(parent) = dom_parent(node) {
            check(context, node, child, parent);
        }
    }
}

/// Reports a child element the parser would not keep under its parent.
fn check(context: &mut RuleContext<'_>, node: P<Node>, child: &str, parent_node: P<Node>) {
    let Some(parent) = dom_tag_name(parent_node) else {
        return;
    };
    if is_valid_html_nesting(parent, child) {
        return;
    }
    let ns = parsing_namespace(parent_node);
    let parent_lower = parent.to_lowercase();
    let child_lower = child.to_lowercase();
    let children_html = ns != Namespace::Html && switches_to_html(parent_node, &parent_lower, ns);
    if !parser_rewrites(&parent_lower, &child_lower, ns, children_html) {
        return;
    }
    let (id, description) = if is_inserted(node, parent_node) {
        (
            "invalidNestingInserted",
            format!(
                "Invalid HTML nesting: `<{child}>` cannot be a child of `<{parent}>`. The client inserts it as written, but the HTML parser restructures it in server-rendered HTML, so hydration won't match this markup."
            ),
        )
    } else {
        (
            "invalidNesting",
            format!(
                "Invalid HTML nesting: `<{child}>` cannot be a child of `<{parent}>`. The HTML parser restructures this, so the rendered DOM won't match this markup."
            ),
        )
    };
    context.report_node(
        tag_name_of(node),
        RuleMessage { id: id.into(), description, help: String::new() },
    );
}

/// Tag name node of a JSX element, the report's location.
fn tag_name_of(element: P<Node>) -> P<Node> {
    if element.kind() == Kind::JsxSelfClosingElement {
        element.as_jsx_self_closing_element().tag_name
    } else {
        element.as_jsx_element().opening_element.as_jsx_opening_element().tag_name
    }
}

/// Attribute list of a JSX element.
fn attributes_of(element: P<Node>) -> &'static [P<Node>] {
    let attributes = if element.kind() == Kind::JsxSelfClosingElement {
        element.as_jsx_self_closing_element().attributes
    } else {
        element.as_jsx_element().opening_element.as_jsx_opening_element().attributes
    };
    attributes.as_jsx_attributes().properties().nodes()
}

/// DOM tag name of a JSX element, or `None` when the element is a component,
/// a member expression or a namespaced name.
fn dom_tag_name(element: P<Node>) -> Option<&'static str> {
    if !matches!(element.kind(), Kind::JsxElement | Kind::JsxSelfClosingElement) {
        return None;
    }
    let name = tag_name_of(element);
    if name.kind() != Kind::Identifier {
        return None;
    }
    let text = name.text();
    if !text.as_bytes().first().is_some_and(u8::is_ascii_lowercase) {
        return None;
    }
    Some(text)
}

/// Attribute name, with a namespace as `"ns:name"`.
fn prop_name(attr: P<Node>) -> Cow<'static, str> {
    let name = attr.as_jsx_attribute().name();
    if name.kind() == Kind::JsxNamespacedName {
        let namespaced = name.as_jsx_namespaced_name();
        Cow::Owned(format!("{}:{}", namespaced.namespace.text(), namespaced.name.text()))
    } else {
        Cow::Borrowed(name.text())
    }
}

/// Walks up to the JSX element that will be this element's DOM parent.
fn dom_parent(node: P<Node>) -> Option<P<Node>> {
    let mut current = node;
    let mut parent = current.parent();
    while let Some(p) = parent {
        match p.kind() {
            Kind::JsxElement => return Some(p),
            Kind::JsxAttribute => {
                // Only `children` names a child position; every other prop is data.
                let name = p.as_jsx_attribute().name();
                if name.kind() != Kind::Identifier || name.text() != "children" {
                    return None;
                }
                let owner = p.parent()?.parent()?;
                if owner.kind() == Kind::JsxSelfClosingElement {
                    return Some(owner);
                }
                if owner.kind() == Kind::JsxOpeningElement
                    && let Some(el) = owner.parent()
                    && el.kind() == Kind::JsxElement
                {
                    return Some(el);
                }
                return None;
            }
            Kind::JsxFragment
            | Kind::JsxExpression
            | Kind::ArrayLiteralExpression
            | Kind::ParenthesizedExpression => {
                current = p;
                parent = p.parent();
            }
            Kind::BinaryExpression => {
                // `cond && <hr />` renders the right side in place; `<hr /> && cond` doesn't render it.
                if !is_logical(p) || p.as_binary_expression().right() != current {
                    return None;
                }
                current = p;
                parent = p.parent();
            }
            Kind::ConditionalExpression => {
                if p.as_conditional_expression().condition == current {
                    return None;
                }
                current = p;
                parent = p.parent();
            }
            _ => {
                if !is_transparent(p) {
                    return None;
                }
                current = p;
                parent = p.parent();
            }
        }
    }
    None
}

/// Matches `ESTree`'s `LogicalExpression`: `&&`, `||` and `??`.
fn is_logical(node: P<Node>) -> bool {
    matches!(
        node.as_binary_expression().operator_token.kind(),
        Kind::AmpersandAmpersandToken | Kind::BarBarToken | Kind::QuestionQuestionToken
    )
}

/// A wrapper that compiles away, leaving the element where it was.
fn is_transparent(node: P<Node>) -> bool {
    matches!(node.kind(), Kind::AsExpression | Kind::NonNullExpression | Kind::SatisfiesExpression)
}

/// Reports whether the child reaches its parent through an expression
/// container or a `children` prop: the client performs those inserts as written.
fn is_inserted(node: P<Node>, parent: P<Node>) -> bool {
    let mut current = node.parent();
    while let Some(curr) = current {
        if curr == parent {
            break;
        }
        if matches!(curr.kind(), Kind::JsxExpression | Kind::JsxAttribute) {
            return true;
        }
        current = curr.parent();
    }
    false
}

/// Namespaces the parser can be in.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Namespace {
    Html,
    Svg,
    Math,
}

struct ChainElement {
    node: P<Node>,
    tag: String,
    own: Namespace,
}

/// Namespace the parser is in when it reaches this element's start tag: SVG or
/// `MathML` below an `<svg>` or `<math>` that starts it, HTML again below an
/// integration point or a tag that leaves foreign content.
fn parsing_namespace(node: P<Node>) -> Namespace {
    // The element itself comes along, since <mglyph> can set its own namespace.
    let mut chain = Vec::new();
    let mut current = Some(node);
    while let Some(curr) = current {
        if let Some(tag) = dom_tag_name(curr) {
            chain.push(ChainElement { node: curr, tag: tag.to_lowercase(), own: Namespace::Html });
        }
        current = curr.parent();
    }
    // Outermost first, since whether an element switches depends on the namespace it is in.
    let mut ns = Namespace::Html;
    let mut parent_idx: Option<usize> = None;
    for i in (0..chain.len()).rev() {
        let outer = parent_idx
            .and_then(|pi| (chain[i].node.parent() == Some(chain[pi].node)).then_some(pi));
        let mut own = ns;
        if let Some(oi) = outer
            && chain[oi].own == Namespace::Math
            && is_math_integration_point(&chain[oi].tag)
            && is_math_text_leaf(&chain[i].tag)
        {
            own = Namespace::Math;
        }
        if chain[i].node == node {
            return own;
        }
        let tag = chain[i].tag.as_str();
        if tag == "svg" || tag == "math" {
            if outer.is_none_or(|oi| starts_namespace(tag, own, &chain[oi].tag)) {
                ns = if tag == "svg" { Namespace::Svg } else { Namespace::Math };
            } else {
                ns = own;
            }
        } else if own != Namespace::Html && switches_to_html(chain[i].node, tag, own) {
            ns = Namespace::Html;
        } else {
            ns = own;
        }
        chain[i].own = own;
        parent_idx = Some(i);
    }
    ns
}

/// Reports whether the parser starts SVG or `MathML` at this `<svg>` or `<math>`.
fn starts_namespace(tag: &str, ns: Namespace, parent_tag: &str) -> bool {
    ns == Namespace::Html
        || (tag == "svg" && ns == Namespace::Math && parent_tag == "annotation-xml")
}

/// Reports whether the parser reads this element's children as HTML although
/// the element sits in SVG or `MathML`.
fn switches_to_html(element: P<Node>, tag: &str, ns: Namespace) -> bool {
    if is_foreign_content_exit(tag) {
        return true;
    }
    let attributes = attributes_of(element);
    if tag == "font" {
        return attributes.iter().any(|&attr| {
            attr.kind() == Kind::JsxAttribute
                && is_font_exit_attribute(&prop_name(attr).to_lowercase())
        });
    }
    if ns == Namespace::Svg {
        return is_svg_integration_point(tag);
    }
    if tag == "annotation-xml" {
        // The parser lowercases attribute names and keeps the first of a repeated one.
        for &attr in attributes {
            if attr.kind() != Kind::JsxAttribute || prop_name(attr).to_lowercase() != "encoding" {
                continue;
            }
            return attr.as_jsx_attribute().initializer.is_some_and(|value| {
                value.kind() == Kind::StringLiteral
                    && is_html_annotation_encoding(&value.text().to_lowercase())
            });
        }
        return false;
    }
    is_math_integration_point(tag)
}

fn is_svg_integration_point(tag: &str) -> bool {
    matches!(tag, "foreignobject" | "desc" | "title")
}

fn is_math_integration_point(tag: &str) -> bool {
    matches!(tag, "mi" | "mo" | "mn" | "ms" | "mtext")
}

fn is_math_text_leaf(tag: &str) -> bool {
    matches!(tag, "mglyph" | "malignmark")
}

fn is_font_exit_attribute(name: &str) -> bool {
    matches!(name, "color" | "face" | "size")
}

fn is_html_annotation_encoding(value: &str) -> bool {
    matches!(value, "text/html" | "application/xhtml+xml")
}

// --- Port of html_nesting.go (validate-html-nesting 1.2.4 + parser model) ---

fn is_heading(tag: &str) -> bool {
    matches!(tag, "h1" | "h2" | "h3" | "h4" | "h5" | "h6")
}

/// Checks `onlyValidChildren[parent]` when present; returns `None` if `parent` is not in the table.
fn only_valid_children(parent: &str, child: &str) -> Option<bool> {
    Some(match parent {
        "head" => matches!(
            child,
            "base"
                | "basefront"
                | "bgsound"
                | "link"
                | "meta"
                | "title"
                | "noscript"
                | "noframes"
                | "style"
                | "script"
                | "template"
        ),
        "option" => matches!(
            child,
            "div"
                | "a"
                | "abbr"
                | "area"
                | "audio"
                | "b"
                | "bdi"
                | "bdo"
                | "br"
                | "canvas"
                | "cite"
                | "code"
                | "data"
                | "del"
                | "dfn"
                | "em"
                | "i"
                | "img"
                | "input"
                | "ins"
                | "kbd"
                | "link"
                | "map"
                | "mark"
                | "math"
                | "meta"
                | "meter"
                | "noscript"
                | "output"
                | "picture"
                | "progress"
                | "q"
                | "ruby"
                | "s"
                | "samp"
                | "script"
                | "slot"
                | "small"
                | "span"
                | "strong"
                | "sub"
                | "sup"
                | "svg"
                | "template"
                | "time"
                | "u"
                | "var"
                | "video"
                | "wbr"
        ),
        "optgroup" => {
            matches!(child, "option" | "legend" | "script" | "template" | "noscript" | "div")
        }
        "select" => matches!(
            child,
            "optgroup" | "option" | "hr" | "button" | "script" | "template" | "noscript" | "div"
        ),
        "math" => child == "mrow",
        "table" => matches!(child, "caption" | "colgroup" | "tbody" | "tfoot" | "thead"),
        "tr" => matches!(child, "td" | "th"),
        "colgroup" => child == "col",
        "tbody" | "thead" | "tfoot" => child == "tr",
        "script" | "iframe" | "textarea" | "style" | "title" | "selectedcontent" => false,
        _ => return None,
    })
}

/// Checks `onlyValidParents[child]` when present; returns `None` if `child` is not in the table.
fn only_valid_parents(child: &str, parent: &str) -> Option<bool> {
    Some(match child {
        "html" => false,
        "body" | "head" => parent == "html",
        "td" | "th" => parent == "tr",
        "colgroup" | "caption" | "tbody" | "tfoot" | "thead" => parent == "table",
        "col" => parent == "colgroup",
        "tr" => matches!(parent, "tbody" | "thead" | "tfoot"),
        "dd" | "dt" => matches!(parent, "dl" | "div"),
        "figcaption" => parent == "figure",
        "summary" => parent == "details",
        "area" => parent == "map",
        "selectedcontent" => parent == "button",
        _ => return None,
    })
}

fn is_known_invalid_child(parent: &str, child: &str) -> bool {
    match parent {
        "p" => matches!(
            child,
            "address"
                | "article"
                | "aside"
                | "blockquote"
                | "center"
                | "details"
                | "dialog"
                | "dir"
                | "div"
                | "dl"
                | "fieldset"
                | "figure"
                | "footer"
                | "form"
                | "h1"
                | "h2"
                | "h3"
                | "h4"
                | "h5"
                | "h6"
                | "header"
                | "hgroup"
                | "hr"
                | "li"
                | "main"
                | "nav"
                | "menu"
                | "ol"
                | "p"
                | "pre"
                | "section"
                | "table"
                | "ul"
        ),
        "svg" => matches!(
            child,
            "b" | "blockquote"
                | "br"
                | "code"
                | "dd"
                | "div"
                | "dl"
                | "dt"
                | "em"
                | "embed"
                | "h1"
                | "h2"
                | "h3"
                | "h4"
                | "h5"
                | "h6"
                | "hr"
                | "i"
                | "img"
                | "li"
                | "menu"
                | "meta"
                | "ol"
                | "p"
                | "pre"
                | "ruby"
                | "s"
                | "small"
                | "span"
                | "strong"
                | "sub"
                | "sup"
                | "table"
                | "u"
                | "ul"
                | "var"
        ),
        _ => false,
    }
}

fn is_known_invalid_parent(child: &str, parent: &str) -> bool {
    match child {
        "a" | "button" | "form" | "li" => parent == child,
        "dd" | "dt" => matches!(parent, "dd" | "dt"),
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => is_heading(parent),
        _ => false,
    }
}

/// `validate-html-nesting`'s `isValidHTMLNesting(parent, child)`.
fn is_valid_html_nesting(parent: &str, child: &str) -> bool {
    if let Some(allowed) = only_valid_children(parent, child) {
        return allowed;
    }
    if let Some(allowed) = only_valid_parents(child, parent) {
        return allowed;
    }
    if is_known_invalid_child(parent, child) {
        return false;
    }
    if is_known_invalid_parent(child, parent) {
        return false;
    }
    true
}

fn is_foreign_content_exit(tag: &str) -> bool {
    matches!(
        tag,
        "b" | "big"
            | "blockquote"
            | "body"
            | "br"
            | "center"
            | "code"
            | "dd"
            | "div"
            | "dl"
            | "dt"
            | "em"
            | "embed"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "head"
            | "hr"
            | "i"
            | "img"
            | "li"
            | "listing"
            | "menu"
            | "meta"
            | "nobr"
            | "ol"
            | "p"
            | "pre"
            | "ruby"
            | "s"
            | "small"
            | "span"
            | "strong"
            | "strike"
            | "sub"
            | "sup"
            | "table"
            | "tt"
            | "u"
            | "ul"
            | "var"
    )
}

fn is_raw_text_element(tag: &str) -> bool {
    matches!(
        tag,
        "textarea"
            | "title"
            | "style"
            | "script"
            | "xmp"
            | "iframe"
            | "noembed"
            | "noframes"
            | "noscript"
    )
}

fn is_childless(tag: &str) -> bool {
    matches!(
        tag,
        "area"
            | "base"
            | "basefont"
            | "bgsound"
            | "br"
            | "col"
            | "embed"
            | "hr"
            | "img"
            | "input"
            | "keygen"
            | "link"
            | "meta"
            | "param"
            | "source"
            | "track"
            | "wbr"
            | "frame"
            | "frameset"
            | "image"
            | "plaintext"
    )
}

fn is_ignored_in_body(tag: &str) -> bool {
    matches!(
        tag,
        "caption"
            | "col"
            | "colgroup"
            | "frame"
            | "frameset"
            | "image"
            | "head"
            | "tbody"
            | "td"
            | "tfoot"
            | "th"
            | "thead"
            | "tr"
            | "html"
            | "body"
    )
}

fn is_p_closer(tag: &str) -> bool {
    matches!(
        tag,
        "address"
            | "article"
            | "aside"
            | "blockquote"
            | "center"
            | "details"
            | "dialog"
            | "dir"
            | "div"
            | "dl"
            | "fieldset"
            | "figcaption"
            | "figure"
            | "footer"
            | "form"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "header"
            | "hgroup"
            | "hr"
            | "li"
            | "listing"
            | "main"
            | "menu"
            | "nav"
            | "ol"
            | "p"
            | "plaintext"
            | "pre"
            | "search"
            | "section"
            | "summary"
            | "table"
            | "ul"
            | "xmp"
            | "dd"
            | "dt"
    )
}

fn is_table_child(tag: &str) -> bool {
    matches!(
        tag,
        "caption"
            | "colgroup"
            | "tbody"
            | "thead"
            | "tfoot"
            | "script"
            | "style"
            | "template"
            | "form"
    )
}

fn is_section_child(tag: &str) -> bool {
    matches!(tag, "tr" | "script" | "style" | "template" | "form")
}

fn is_row_child(tag: &str) -> bool {
    matches!(tag, "td" | "th" | "template" | "script" | "style" | "form")
}

fn is_colgroup_kid(tag: &str) -> bool {
    matches!(tag, "col" | "template")
}

fn is_head_child(tag: &str) -> bool {
    matches!(
        tag,
        "base"
            | "basefont"
            | "bgsound"
            | "link"
            | "meta"
            | "title"
            | "noscript"
            | "noframes"
            | "script"
            | "style"
            | "template"
    )
}

fn is_select_child(tag: &str) -> bool {
    matches!(tag, "option" | "optgroup" | "hr" | "script" | "template")
}

fn is_cell_closer(tag: &str) -> bool {
    matches!(tag, "caption" | "col" | "colgroup" | "tbody" | "td" | "tfoot" | "th" | "thead" | "tr")
}

/// Reports whether the HTML parser moves or drops a child that sits directly in an HTML parent.
fn html_rewrites(parent: &str, child: &str, raw_text: bool) -> bool {
    if is_childless(parent) {
        return true;
    }
    if raw_text && is_raw_text_element(parent) {
        return true;
    }
    match parent {
        "svg" | "math" => is_foreign_content_exit(child),
        "table" => !is_table_child(child),
        "tbody" | "thead" | "tfoot" => !is_section_child(child),
        "tr" => !is_row_child(child),
        "colgroup" => !is_colgroup_kid(child),
        "caption" | "td" | "th" => is_cell_closer(child) || is_ignored_in_body(child),
        // The parser drops the html start tag's children: the document has no such slot.
        "html" => true,
        // Table elements stay inside a template; the body-level tags are dropped.
        "template" => matches!(child, "body" | "head" | "html"),
        "head" => !is_head_child(child),
        "select" => !is_select_child(child),
        "option" => matches!(child, "option" | "optgroup") || is_ignored_in_body(child),
        "dd" | "dt" => matches!(child, "dd" | "dt") || is_ignored_in_body(child),
        "p" => is_p_closer(child) || is_ignored_in_body(child),
        "a" | "button" | "form" | "li" | "nobr" => child == parent || is_ignored_in_body(child),
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => is_heading(child) || is_ignored_in_body(child),
        _ => is_ignored_in_body(child),
    }
}

/// Parser model: whether the HTML parser keeps `child` as a direct child of `parent`.
fn parser_rewrites(parent: &str, child: &str, parent_ns: Namespace, children_html: bool) -> bool {
    if parent_ns == Namespace::Html {
        html_rewrites(parent, child, true)
    } else if children_html {
        html_rewrites(parent, child, false)
    } else {
        // Foreign content can only clear a report the HTML reading makes: the
        // child must break out of the foreign element and the HTML reading must
        // move it too.
        is_foreign_content_exit(child) && html_rewrites(parent, child, true)
    }
}
