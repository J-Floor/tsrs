//! Mapping regex AST ranges back to JS literal/string UTF-16 ranges,
//! ported from `internal/sonar/regex/range.go`.

use tsrs_ast::{self as ast, Node};
use tsrs_core::P;

use crate::rule::trim_node_range;
use crate::sonar_rules::shared as sonar;

use super::ast_full::{NodeId, RegexAst};
use super::tokenizer::tokenize_string;

/// Returns `[start, end)` UTF-16 offsets of `regexp_node` relative to `node`.
pub fn get_regexp_range(node: P<Node>, regex_ast: &RegexAst, regexp_node: NodeId) -> [usize; 2] {
    if sonar::is_regex_literal(node) {
        return [regex_ast.start(regexp_node), regex_ast.end(regexp_node)];
    }
    if sonar::is_string_literal(node) {
        if node.text().is_empty() {
            return [0, 2];
        }
        let s = node_raw(node);
        let tokens = tokenize_string(unquote(&s));
        if tokens.is_empty() {
            return node_range(node);
        }
        let r_start = regex_ast.start(regexp_node);
        let r_end = regex_ast.end(regexp_node);
        if r_start == r_end {
            if r_start > 0 && r_start - 1 < tokens.len() {
                let p = tokens[r_start - 1].range[0] + 1;
                return [p, p];
            }
            if let Some(last_token) = tokens.last() {
                let p = last_token.range[1] + 1;
                return [p, p];
            }
            return node_range(node);
        }
        if r_start == 0 {
            return node_range(node);
        }
        let start_token = r_start - 1;
        if start_token >= tokens.len() {
            return node_range(node);
        }
        let start = tokens[start_token].range[0];
        if r_end < 2 {
            return node_range(node);
        }
        let end_token = (r_end - 2).min(tokens.len() - 1);
        let end = tokens[end_token].range[1];
        return [start + 1, end + 1];
    }
    if sonar::is_template_literal(node) {
        return node_range(node);
    }
    panic!("Expected regexp or string literal, got {:?}", node.kind());
}

fn node_raw(node: P<Node>) -> String {
    let Some(source_file) = ast::get_source_file_of_node(node) else {
        return String::new();
    };
    let r = trim_node_range(source_file, node);
    source_file.text()[r.pos as usize..r.end as usize].to_owned()
}

fn node_range(node: P<Node>) -> [usize; 2] {
    [0, sonar::utf16_length(&node_raw(node))]
}

fn unquote(s: &str) -> &str {
    assert!(s.starts_with('\'') || s.starts_with('"'), "invalid string to unquote: {s}");
    if s.len() < 2 { "" } else { &s[1..s.len() - 1] }
}
