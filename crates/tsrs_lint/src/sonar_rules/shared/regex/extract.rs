//! `RegExp` pattern extraction and parsing from JS AST nodes,
//! ported from `internal/sonar/regex/extract.go`.

use tsrs_ast::{self as ast, Kind, Node};
use tsrs_core::P;

use crate::rule::{RuleContext, trim_node_range};
use crate::sonar_rules::shared as sonar;

use super::ast::is_regexp_constructor;
use super::ast_full::RegexAst;
use super::flags::get_flags;
use super::regexpp::{new_regexp_literal_source, parse_regexp_literal};

/// Extracted regular expression pattern, flags, and concatenation seams.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExtractedRegexPattern {
    pub pattern: String,
    pub flags: String,
    /// UTF-16 offsets into `pattern` where non-pure-literal concatenation seams occur.
    pub seams: Vec<usize>,
    pub is_pure_literal: bool,
}

/// Extracts and parses the regular expression represented by `node`, or `None` on failure.
pub fn get_parsed_regex(node: P<Node>, ctx: &mut RuleContext<'_>) -> Option<RegexAst> {
    let pattern_and_flags = get_pattern_from_node(node, ctx)?;
    let source = new_regexp_literal_source(&pattern_and_flags.pattern, &pattern_and_flags.flags)?;
    parse_regexp_literal(&source).ok()
}

/// Extracts the pattern string and flags from a `RegExp` literal, constructor, string/template,
/// uniquely-written variable, or `+` concatenation.
pub fn get_pattern_from_node(
    node: P<Node>,
    ctx: &mut RuleContext<'_>,
) -> Option<ExtractedRegexPattern> {
    let node = sonar::unparen(node);
    if is_regexp_constructor(node) {
        let pattern_only = get_pattern_from_node(node.arguments()[0], ctx)?;
        let flags = get_flags(node, ctx, true)?;
        return Some(ExtractedRegexPattern { flags, ..pattern_only });
    }
    if sonar::is_regex_literal(node) {
        let (pattern, flags) = regex_literal_parts(node);
        return Some(literal_pattern(pattern, flags));
    }
    if sonar::is_string_literal(node) {
        return Some(literal_pattern(node.text().to_owned(), String::new()));
    }
    if sonar::is_static_template_literal(node) {
        return Some(literal_pattern(static_template_raw(node), String::new()));
    }
    if sonar::is_simple_raw_string(node) {
        return Some(literal_pattern(sonar::get_simple_raw_string_value(node), String::new()));
    }
    if sonar::is_identifier(Some(node), &[]) {
        let assigned = sonar::get_unique_write_usage(ctx, node.text(), node)?;
        let parent = sonar::estree_parent(assigned)?;
        if parent.kind() == Kind::VariableDeclaration {
            let mut pattern = get_pattern_from_node(assigned, ctx)?;
            pattern.is_pure_literal = false;
            return Some(pattern);
        }
        return None;
    }
    if sonar::is_binary_plus(node) {
        let binary = node.as_binary_expression();
        let left = get_pattern_from_node(binary.left, ctx)?;
        let right = get_pattern_from_node(binary.right(), ctx)?;
        return Some(concat_patterns(&left, &right));
    }
    None
}

fn regex_literal_parts(node: P<Node>) -> (String, String) {
    let text = node.text();
    let last_slash = text.rfind('/').unwrap_or(1);
    (text[1..last_slash].to_owned(), text[last_slash + 1..].to_owned())
}

fn static_template_raw(node: P<Node>) -> String {
    let Some(source_file) = ast::get_source_file_of_node(node) else {
        return String::new();
    };
    let text = source_file.text();
    let r = trim_node_range(source_file, node);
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

fn literal_pattern(pattern: String, flags: String) -> ExtractedRegexPattern {
    ExtractedRegexPattern { pattern, flags, seams: Vec::new(), is_pure_literal: true }
}

fn concat_patterns(
    left: &ExtractedRegexPattern,
    right: &ExtractedRegexPattern,
) -> ExtractedRegexPattern {
    let split_offset = sonar::utf16_length(&left.pattern);
    let mut seams = Vec::with_capacity(left.seams.len() + 1 + right.seams.len());
    seams.extend_from_slice(&left.seams);
    if !(left.is_pure_literal && right.is_pure_literal) {
        seams.push(split_offset);
    }
    for &s in &right.seams {
        seams.push(s + split_offset);
    }
    ExtractedRegexPattern {
        pattern: format!("{}{}", left.pattern, right.pattern),
        flags: String::new(),
        seams,
        is_pure_literal: left.is_pure_literal && right.is_pure_literal,
    }
}
