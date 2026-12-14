//! Source-file byte-range computation for regex AST nodes,
//! ported from `internal/sonar/regex/location.go`.

use tsrs_ast::Node;
use tsrs_core::P;

use crate::protocol::Range;
use crate::rule::{RuleContext, trim_node_range};
use crate::sonar_rules::shared as sonar;

use super::ast_full::{NodeId, RegexAst};
use super::range::get_regexp_range;

/// Returns the byte [`Range`] of `regexp_node` within `ctx.source_file`, or `None`
/// if the shifted UTF-16 range is empty.
pub fn get_regexp_location(
    node: P<Node>,
    regex_ast: &RegexAst,
    regexp_node: NodeId,
    ctx: &RuleContext<'_>,
    offset: [isize; 2],
) -> Option<Range> {
    let node_range = trim_node_range(ctx.source_file, node);
    if sonar::is_regex_literal(node) || sonar::is_string_literal(node) {
        let start = node_range.pos as usize;
        let re_range = get_regexp_range(node, regex_ast, regexp_node);
        let location_start = re_range[0].cast_signed() + offset[0];
        let location_end = re_range[1].cast_signed() + offset[1];
        if location_start == location_end {
            return None;
        }
        let text = &ctx.source_file.text()[start..];
        let s_u16 = location_start.max(0) as usize;
        let e_u16 = location_end.max(0) as usize;
        Some(Range {
            pos: (start + sonar::utf16_index_to_byte_offset(text, s_u16)) as u32,
            end: (start + sonar::utf16_index_to_byte_offset(text, e_u16)) as u32,
        })
    } else {
        Some(node_range)
    }
}
