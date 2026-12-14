//! Port of `jsdoc.go` for `unicorn-consistent-boolean-name`.
//!
//! Reads `@type`, `@param`, `@arg`, `@argument`, and `@returns` of the comment directly before a
//! declaration, parsing the braced type with the upstream grammar.

use std::sync::LazyLock;

use regex::Regex;
use tsrs_ast::{CommentRange, Kind, Node, SourceFile};
use tsrs_core::P;
use tsrs_scanner::{get_leading_comment_ranges, get_trailing_comment_ranges};

use crate::jos_rules::shared::unicorn_shared;
use crate::protocol::Range;

use super::Runner;
use super::jsdoc_type::parse_jsdoc_type;
use super::type_state::{expr_of, init_of};

/// Parsed `JSDoc` type. Unsupported syntax parses to `JsType::Unknown`.
#[derive(Clone, Debug)]
pub(super) enum JsType {
    Name(String),
    Nullish,
    Unknown,
    NonPrimitive,
    Union(Vec<Self>),
    Intersection(Vec<Self>),
    Nullable(Box<Self>),
    Optional(Box<Self>),
    Function(Box<Self>),
}

/// Classification of a `JSDoc` type against target type names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum JsMatch {
    Target,
    NonTarget,
    Nullish,
    Unknown,
}

/// A documented type with its parameter metadata.
#[derive(Clone, Debug)]
pub(super) struct JsAnnotation {
    pub(super) typ: Option<JsType>,
    pub(super) optional: bool,
    pub(super) name_range: Option<Range>,
}

#[derive(Clone, Debug)]
pub(super) struct JsdocTag {
    pub(super) name: String,
    pub(super) param_name: String,
    pub(super) typ: Option<JsType>,
    pub(super) optional: bool,
    pub(super) name_range: Option<Range>,
}

pub(super) fn is_js_reserved_name(name: &str) -> bool {
    matches!(name, "import" | "typeof" | "extends" | "new")
}

pub(super) fn is_js_unsupported(name: &str) -> bool {
    matches!(
        name,
        "import" | "typeof" | "extends" | "new" | "keyof" | "infer" | "asserts" | "is" | "readonly"
    )
}

pub(super) fn is_js_primitive_name(name: &str) -> bool {
    matches!(
        name,
        "boolean"
            | "string"
            | "number"
            | "bigint"
            | "symbol"
            | "void"
            | "null"
            | "undefined"
            | "true"
            | "false"
            | "Boolean"
            | "String"
            | "Number"
            | "Void"
            | "Null"
            | "Undefined"
            | "any"
            | "unknown"
            | "never"
    )
}

pub(super) fn js_primitive_type(name: &str) -> Option<JsType> {
    if !is_js_primitive_name(name) {
        return None;
    }
    let normalized = match name {
        "Boolean" => "boolean",
        "String" => "string",
        "Number" => "number",
        "Void" => "void",
        "Null" => "null",
        "Undefined" => "undefined",
        other => other,
    };
    match normalized {
        "any" | "unknown" | "never" => Some(JsType::Unknown),
        "null" | "undefined" => Some(JsType::Nullish),
        "true" | "false" => Some(JsType::Name("boolean".to_owned())),
        other => Some(JsType::Name(other.to_owned())),
    }
}

fn is_js_param_tag(name: &str) -> bool {
    matches!(name, "param" | "arg" | "argument")
}

fn is_js_return_tag(name: &str) -> bool {
    matches!(name, "return" | "returns")
}

pub(super) static JS_IDENTIFIER_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[\p{L}\p{Nl}$_][\p{L}\p{Nl}\p{Mn}\p{Mc}\p{Nd}\p{Pc}$\u{200C}\u{200D}]*$")
        .expect("valid jsIdentifierRe")
});

static JS_PARAM_NAME_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[\p{L}\p{Nl}$_][\p{L}\p{Nl}\p{Mn}\p{Mc}\p{Nd}\p{Pc}$\u{200C}\u{200D}]*")
        .expect("valid jsParamNameRe")
});

static JS_TAG_LINE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*(?:\*\s*)?(@[\p{L}\d][\p{L}\d\-]*!?)").expect("valid jsTagLineRe")
});

static JS_LINE_DECOR_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\r?\n[^\S\n]*\*?").expect("valid jsLineDecorRe"));

pub(super) static JS_TOKEN_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?s)\s+|=>|\.\.\.|",
        r"[\p{L}\p{Nl}$_][\p{L}\p{Nl}\p{Mn}\p{Mc}\p{Nd}\p{Pc}$\u{200C}\u{200D}]*|",
        r"(?:0[Xx][\dA-Fa-f](?:_?[\dA-Fa-f])*|0[Bb][01](?:_?[01])*|0[Oo][0-7](?:_?[0-7])*|",
        r"(?:0|[1-9](?:_?\d)*)(?:\.(?:\d(?:_?\d)*)?)?(?:[Ee][+\-]?\d(?:_?\d)*)?|",
        r"\.\d(?:_?\d)*(?:[Ee][+\-]?\d(?:_?\d)*)?)n?|",
        r#""(?:\\[^\n\r]|[^\n\r"\\])*"|"#,
        r"'(?:\\[^\n\r]|[^\n\r'\\])*'|.",
    ))
    .expect("valid jsTokenRe")
});

pub(super) static JS_NUMERIC_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:\d|\.\d)").expect("valid jsNumericRe"));

pub(super) static JS_NUMERIC_HEX_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^0[box]").expect("valid jsNumericHexRe"));

pub(super) static JS_HAS_DOT_OR_EXP_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)[.e]").expect("valid jsHasDotOrExpRe"));

pub(super) static JS_ESCAPE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\\(.)").expect("valid jsEscapeRe"));

pub(super) static JS_HEX_PAIR_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^[\da-f]{2}").expect("valid jsHexPairRe"));

pub(super) static JS_HEX_QUAD_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^[\da-f]{4}").expect("valid jsHexQuadRe"));

pub(super) static JS_CODE_POINT_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^\{([\da-f]{1,6})\}").expect("valid jsCodePointRe"));

pub(super) fn is_js_space(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | 0x0B | 0x0C | b'\r')
}

fn is_js_horizontal_space(c: u8) -> bool {
    is_js_space(c) && c != b'\n'
}

fn char_at(text: &str, index: usize) -> u8 {
    text.as_bytes().get(index).copied().unwrap_or(0)
}

fn skip_horizontal_space(text: &str, mut start: usize, end: usize) -> usize {
    let bytes = text.as_bytes();
    while start < end && is_js_horizontal_space(bytes[start]) {
        start += 1;
    }
    start
}

/// Skips whitespace across lines, including a leading `*` of each line.
fn skip_template_space(text: &str, mut start: usize, end: usize) -> usize {
    while start < end {
        start = skip_horizontal_space(text, start, end);
        if char_at(text, start) != b'\n' {
            return start;
        }
        start += 1;
        start = skip_horizontal_space(text, start, end);
        if char_at(text, start) == b'*' {
            start += 1;
        }
    }
    start
}

/// Returns the index after the bracket closing the one at `start`, skipping quoted text.
fn delimited_end(text: &str, start: usize, end: usize, opening: u8) -> Option<usize> {
    let closing = match opening {
        b'{' => b'}',
        b'[' => b']',
        b'(' => b')',
        _ => return None,
    };
    let bytes = text.as_bytes();
    let mut depth = 0usize;
    let mut quote: u8 = 0;
    let mut index = start;
    while index < end {
        let c = bytes[index];
        if quote != 0 {
            if c == b'\\' {
                index += 2;
                continue;
            }
            if c == quote {
                quote = 0;
            }
            index += 1;
            continue;
        }
        if matches!(c, b'"' | b'\'' | b'`') {
            quote = c;
            index += 1;
            continue;
        }
        if c == opening {
            depth += 1;
        } else if c == closing {
            depth -= 1;
            if depth == 0 {
                return Some(index + 1);
            }
        }
        index += 1;
    }
    None
}

/// Parses the braced type at `start`, returning `(parsed_type, end_index)`.
fn parse_tag_type(text: &str, start: usize, end: usize) -> Option<(JsType, usize)> {
    if char_at(text, start) != b'{' {
        return None;
    }
    let type_end = delimited_end(text, start, end, b'{')?;
    let inner = JS_LINE_DECOR_RE.replace_all(&text[start + 1..type_end - 1], "\n");
    Some((parse_jsdoc_type(&inner), type_end))
}

/// Reads one tag's type and parameter name. Returns `None` when the tag is dropped.
fn parse_jsdoc_tag(
    text: &str,
    name: &str,
    content_start: usize,
    end: usize,
    offset: usize,
) -> Option<JsdocTag> {
    let is_parameter = is_js_param_tag(name);
    if !is_parameter && name != "type" && !is_js_return_tag(name) {
        return None;
    }
    let mut start = skip_template_space(text, content_start, end);
    let mut typ = None;
    if char_at(text, start) == b'{' {
        let Some((parsed, parsed_end)) = parse_tag_type(text, start, end) else {
            return Some(JsdocTag {
                name: name.to_owned(),
                param_name: String::new(),
                typ: None,
                optional: false,
                name_range: None,
            });
        };
        typ = Some(parsed);
        start = skip_template_space(text, parsed_end, end);
    } else if !is_parameter {
        return Some(JsdocTag {
            name: name.to_owned(),
            param_name: String::new(),
            typ: None,
            optional: false,
            name_range: None,
        });
    }
    if !is_parameter {
        return Some(JsdocTag {
            name: name.to_owned(),
            param_name: String::new(),
            typ,
            optional: false,
            name_range: None,
        });
    }

    let optional = char_at(text, start) == b'[';
    let name_end = if optional { delimited_end(text, start, end, b'[')? } else { end };
    if name_end < end && !is_js_space(char_at(text, name_end)) {
        return None;
    }
    if optional {
        start += 1;
    }
    if start > name_end {
        return None;
    }
    let matched = JS_PARAM_NAME_RE.find(&text[start..name_end])?;
    let param_name = matched.as_str();
    if param_name.is_empty() {
        return None;
    }
    let after_name = start + param_name.len();
    let next = skip_template_space(text, after_name, name_end);
    if optional {
        let c = char_at(text, next);
        if c != b']' && c != b'=' {
            return None;
        }
    } else if after_name < end && !is_js_space(char_at(text, after_name)) {
        return None;
    }

    let name_range = Range { pos: (offset + start) as u32, end: (offset + after_name) as u32 };
    if typ.is_none() {
        let from = if optional { name_end } else { after_name };
        if let Some((parsed, _)) = parse_tag_type(text, skip_template_space(text, from, end), end) {
            typ = Some(parsed);
        }
    }
    Some(JsdocTag {
        name: name.to_owned(),
        param_name: param_name.to_owned(),
        typ,
        optional,
        name_range: Some(name_range),
    })
}

struct JsdocTagLine {
    name: String,
    line_start: usize,
    content_at: usize,
}

/// Finds the tag lines of a comment value, as `getJSDocumentTags` does.
fn line_tags(text: &str) -> Vec<JsdocTagLine> {
    let mut tags = Vec::new();
    let mut line_start = 0usize;
    while line_start < text.len() {
        let line_end = text[line_start..]
            .find('\n')
            .map_or(text.len(), |rel| line_start + rel);
        let line = &text[line_start..line_end];
        if let Some(captures) = JS_TAG_LINE_RE.captures(line)
            && let Some(full) = captures.get(0)
            && let Some(tag_group) = captures.get(1)
        {
            let after = line_start + full.end();
            if after == line_end || is_js_space(char_at(text, after)) || char_at(text, after) == b'{'
            {
                let raw_tag = &line[tag_group.start() + 1..tag_group.end()];
                let name = raw_tag.to_lowercase().trim_end_matches('!').to_owned();
                tags.push(JsdocTagLine { name, line_start, content_at: after });
            }
        }
        line_start = line_end + 1;
    }
    tags
}

/// Reads the handled tags of a `JSDoc` comment value that starts at `offset`.
fn parse_jsdoc_comment(value: &str, offset: usize) -> Vec<JsdocTag> {
    let tags = line_tags(value);
    for tag in &tags {
        if matches!(tag.name.as_str(), "typedef" | "callback" | "overload") {
            return Vec::new();
        }
    }
    let mut parsed = Vec::new();
    for (index, tag) in tags.iter().enumerate() {
        let end = tags.get(index + 1).map_or(value.len(), |next| next.line_start);
        if let Some(result) = parse_jsdoc_tag(value, &tag.name, tag.content_at, end, offset) {
            parsed.push(result);
        }
    }
    parsed
}

/// Returns the comments between the previous token and `node`, as `getCommentsBefore` does.
fn comments_before(file: P<SourceFile>, node: P<Node>) -> Vec<CommentRange> {
    let Some(pos) = node.pos().source_offset() else {
        return Vec::new();
    };
    let text = file.text();
    let mut comments = Vec::new();
    comments.extend(get_trailing_comment_ranges(text, pos));
    comments.extend(get_leading_comment_ranges(text, pos));
    comments
}

/// Excludes `eslint-disable` and `eslint-enable` comments, which do not document code.
fn is_directive_comment(body: &str) -> bool {
    let trimmed = body.trim();
    trimmed.starts_with("eslint-disable") || trimmed.starts_with("eslint-enable")
}

/// Returns the annotation of the only tag that matches, as `getAnnotation` does.
pub(super) fn tag_annotation(
    tags: &[JsdocTag],
    mut predicate: impl FnMut(&JsdocTag) -> bool,
) -> Option<JsAnnotation> {
    let mut matched: Option<&JsdocTag> = None;
    for tag in tags {
        if predicate(tag) {
            if matched.is_some() {
                return None;
            }
            matched = Some(tag);
        }
    }
    let found = matched?;
    Some(JsAnnotation {
        typ: found.typ.clone(),
        optional: found.optional,
        name_range: found.name_range,
    })
}

/// Matches TypeScript-only expression wrappers.
fn is_ts_expression_wrapper(node: P<Node>) -> bool {
    matches!(
        node.kind(),
        Kind::AsExpression
            | Kind::SatisfiesExpression
            | Kind::NonNullExpression
            | Kind::TypeAssertionExpression
            | Kind::ExpressionWithTypeArguments
    )
}

/// Nodes whose comments document a function, as `getFunctionOwners` does.
fn function_owners(fn_node: P<Node>) -> Vec<P<Node>> {
    let mut owners = vec![fn_node];
    let mut node = fn_node;
    while let Some(parent) = node.parent()
        && is_ts_expression_wrapper(parent)
        && expr_of(parent) == Some(node)
    {
        node = parent;
        owners.push(node);
    }
    let Some(parent) = node.parent() else {
        return owners;
    };
    match parent.kind() {
        Kind::VariableDeclaration if init_of(parent) == Some(node) => {
            owners.extend(variable_owners(parent));
        }
        Kind::BinaryExpression => {
            let binary = parent.as_binary_expression();
            if binary.operator_token.kind() == Kind::EqualsToken
                && binary.right() == node
                && let Some(grandparent) = parent.parent()
                && grandparent.kind() == Kind::ExpressionStatement
            {
                owners.push(parent);
                owners.push(grandparent);
            }
        }
        Kind::PropertyAssignment | Kind::PropertyDeclaration
            if parent.initializer() == Some(node) =>
        {
            owners.push(parent);
        }
        Kind::ExportAssignment if parent.expression() == Some(node) => {
            owners.push(parent);
        }
        _ => {}
    }
    owners
}

/// A variable declaration and, when it is the only declaration, its statement.
pub(super) fn variable_owners(declaration: P<Node>) -> Vec<P<Node>> {
    let Some(list) = declaration.parent() else {
        return vec![declaration];
    };
    if list.kind() != Kind::VariableDeclarationList {
        return vec![declaration];
    }
    if list.as_variable_declaration_list().declarations.nodes().len() == 1
        && let Some(stmt) = list.parent()
        && stmt.kind() == Kind::VariableStatement
    {
        return vec![declaration, stmt];
    }
    vec![declaration]
}

pub(super) fn is_function_node(node: P<Node>) -> bool {
    unicorn_shared::is_function(node)
}

/// Keeps a native `as` or `<T>` assertion authoritative over `JSDoc`.
pub(super) fn has_native_type_assertion(mut node: Option<P<Node>>) -> bool {
    while let Some(current) = node {
        if current.kind() != Kind::ParenthesizedExpression && !is_ts_expression_wrapper(current) {
            break;
        }
        if matches!(current.kind(), Kind::AsExpression | Kind::TypeAssertionExpression) {
            return true;
        }
        node = expr_of(current);
    }
    false
}

impl Runner<'_, '_> {
    /// Reads the tags of the last comment before the first node that has one.
    pub(super) fn documentation_tags(&self, nodes: &[P<Node>]) -> Vec<JsdocTag> {
        let file = self.file();
        let text = file.text();
        for &node in nodes {
            let mut last: Option<CommentRange> = None;
            for comment in comments_before(file, node) {
                let body = &text[comment.pos() as usize..comment.end() as usize];
                let stripped = body
                    .strip_prefix("//")
                    .or_else(|| body.strip_prefix("/*"))
                    .unwrap_or(body);
                if is_directive_comment(stripped) {
                    continue;
                }
                last = Some(comment);
            }
            let Some(comment) = last else {
                continue;
            };
            let body = &text[comment.pos() as usize..comment.end() as usize];
            if comment.kind != Kind::MultiLineCommentTrivia
                || !body.starts_with("/**")
                || body.len() < 5
            {
                return Vec::new();
            }
            return parse_jsdoc_comment(&body[2..body.len() - 2], comment.pos() as usize + 2);
        }
        Vec::new()
    }

    /// Upstream `getParameterAnnotation`: an inline `@type`, or the named `@param` tag.
    pub(super) fn parameter_annotation(&self, parameter: P<Node>) -> Option<JsAnnotation> {
        let name = parameter.name()?;
        if name.kind() != Kind::Identifier {
            return None;
        }
        let fn_node = parameter.parent()?;
        if !is_function_node(fn_node) {
            return None;
        }
        let inline =
            tag_annotation(&self.documentation_tags(&[parameter]), |tag| tag.name == "type");
        let owners = function_owners(fn_node);
        let named = tag_annotation(&self.documentation_tags(&owners), |tag| {
            is_js_param_tag(&tag.name) && tag.param_name == name.text()
        });

        let annotation = if let Some(ref inline_ann) = inline
            && inline_ann.typ.is_some()
        {
            Some(JsAnnotation {
                typ: inline_ann.typ.clone(),
                optional: inline_ann.optional,
                name_range: named.as_ref().and_then(|n| n.name_range),
            })
        } else {
            named.clone()
        };
        let annotation = annotation?;

        let typ = match annotation.typ {
            Some(JsType::Optional(inner)) => Some(*inner),
            other => other,
        };
        let mut optional = parameter.question_token().is_some();
        for part in [inline.as_ref(), named.as_ref()].into_iter().flatten() {
            if part.optional || matches!(part.typ, Some(JsType::Optional(_))) {
                optional = true;
            }
        }
        Some(JsAnnotation { typ, optional, name_range: annotation.name_range })
    }

    /// The range of the `@param` name that documents a parameter.
    pub(super) fn parameter_name_range(&self, parameter: P<Node>) -> Option<Range> {
        self.parameter_annotation(parameter)?.name_range
    }

    /// Upstream `getJSDocumentReturnType` for a function.
    pub(super) fn return_annotation(&self, fn_node: P<Node>) -> Option<JsAnnotation> {
        if fn_node.type_node().is_some() {
            return None;
        }
        let owners = function_owners(fn_node);
        for &owner in &owners {
            if matches!(owner.kind(), Kind::VariableDeclaration | Kind::PropertyDeclaration)
                && owner.type_node().is_some()
            {
                return None;
            }
        }
        let annotation =
            tag_annotation(&self.documentation_tags(&owners), |tag| is_js_return_tag(&tag.name))?;
        annotation.typ.as_ref()?;
        Some(annotation)
    }
}
