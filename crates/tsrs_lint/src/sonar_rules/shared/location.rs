//! Location, secondary location, and report helpers ported from `internal/sonar/location.go`.

use tsrs_ast::{Kind, Node, SourceFile};
use tsrs_core::P;

use crate::protocol::{Diagnostic, Fix, LabeledRange, Range, RuleMessage, Suggestion};
use crate::rule::{RuleContext, trim_node_range};

use super::estree::unparen;

/// Secondary location attached to a Sonar diagnostic (`IssueLocation`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IssueLocation {
    pub range: Range,
    pub message: String,
}

/// Secondary location covering the trimmed range of `node`.
pub fn to_secondary_location(
    file: P<SourceFile>,
    node: P<Node>,
    message: impl Into<String>,
) -> IssueLocation {
    IssueLocation { range: trim_node_range(file, node), message: message.into() }
}

/// Secondary location spanning from the start of `start_loc` to the end of `end_loc`.
pub fn to_secondary_location_span(
    file: P<SourceFile>,
    start_loc: P<Node>,
    end_loc: Option<P<Node>>,
    message: impl Into<String>,
) -> IssueLocation {
    let start = trim_node_range(file, start_loc);
    let end = end_loc.map_or(start, |node| trim_node_range(file, node));
    IssueLocation { range: Range { pos: start.pos, end: end.end }, message: message.into() }
}

/// Secondary location for an explicit byte `Range`.
pub fn to_secondary_location_range(range: Range, message: impl Into<String>) -> IssueLocation {
    IssueLocation { range, message: message.into() }
}

fn to_labeled_ranges(secondary_locations: &[IssueLocation]) -> Vec<LabeledRange> {
    secondary_locations
        .iter()
        .map(|loc| LabeledRange { label: loc.message.clone(), range: loc.range })
        .collect()
}

/// Reports a diagnostic at `range` with optional secondary locations.
pub fn report_range(
    ctx: &mut RuleContext<'_>,
    range: Range,
    message: RuleMessage,
    secondary_locations: &[IssueLocation],
) {
    ctx.report_diagnostic(Diagnostic {
        range: Some(range),
        message,
        labeled_ranges: to_labeled_ranges(secondary_locations),
        ..Default::default()
    });
}

/// Reports a diagnostic on `node` with optional secondary locations.
pub fn report_node(
    ctx: &mut RuleContext<'_>,
    node: P<Node>,
    message: RuleMessage,
    secondary_locations: &[IssueLocation],
) {
    let range = trim_node_range(ctx.source_file, node);
    report_range(ctx, range, message, secondary_locations);
}

/// Reports a diagnostic at `range` with fixes and optional secondary locations.
pub fn report_range_with_fixes(
    ctx: &mut RuleContext<'_>,
    range: Range,
    message: RuleMessage,
    secondary_locations: &[IssueLocation],
    fixes: impl FnOnce() -> Vec<Fix>,
) {
    let fixes = if ctx.options.fix { fixes() } else { Vec::new() };
    ctx.report_diagnostic(Diagnostic {
        range: Some(range),
        message,
        labeled_ranges: to_labeled_ranges(secondary_locations),
        fixes,
        ..Default::default()
    });
}

/// Reports a diagnostic at `range` with suggestions and optional secondary locations.
pub fn report_range_with_suggestions(
    ctx: &mut RuleContext<'_>,
    range: Range,
    message: RuleMessage,
    secondary_locations: &[IssueLocation],
    suggestions: impl FnOnce() -> Vec<Suggestion>,
) {
    let suggestions = if ctx.options.fix_suggestions { suggestions() } else { Vec::new() };
    ctx.report_diagnostic(Diagnostic {
        range: Some(range),
        message,
        labeled_ranges: to_labeled_ranges(secondary_locations),
        suggestions,
        ..Default::default()
    });
}

/// Reports a diagnostic on `node` with suggestions and optional secondary locations.
pub fn report_node_with_suggestions(
    ctx: &mut RuleContext<'_>,
    node: P<Node>,
    message: RuleMessage,
    secondary_locations: &[IssueLocation],
    suggestions: impl FnOnce() -> Vec<Suggestion>,
) {
    let range = trim_node_range(ctx.source_file, node);
    report_range_with_suggestions(ctx, range, message, secondary_locations, suggestions);
}

/// Replaces `{{key}}` placeholders in `message` in slice order (`expandMessage`).
pub fn expand_message(message: &str, data: &[(&str, &str)]) -> String {
    let mut expanded = message.to_owned();
    for &(key, value) in data {
        expanded = expanded.replace(&format!("{{{{{key}}}}}"), value);
    }
    expanded
}

/// Converts a UTF-8 byte offset into `ESLint`'s location convention:
/// 1-based line, 0-based column in UTF-16 code units.
pub fn get_line_and_column(file: P<SourceFile>, pos: u32) -> (usize, usize) {
    let (line, col) = tsrs_scanner::get_ecma_line_and_utf16_character_of_position(&*file, pos);
    (line + 1, col as usize)
}

/// Returns the location of the main token of a function-like node (`getMainFunctionTokenLocation`):
/// - function name for a function declaration, method, or accessor
/// - `function` keyword for a function expression (or property key when it's a property value)
/// - `constructor` keyword / string key for a constructor
/// - `=>` for an arrow function
pub fn get_main_function_token_location(
    file: P<SourceFile>,
    fn_node: P<Node>,
    parent: Option<P<Node>>,
) -> Option<Range> {
    match fn_node.kind() {
        Kind::FunctionDeclaration => {
            if let Some(name) = fn_node.name() {
                return Some(trim_node_range(file, name));
            }
            get_token_by_kind(file, fn_node, Kind::FunctionKeyword)
        }
        Kind::FunctionExpression => {
            if let Some(p) = parent
                && p.kind() == Kind::PropertyAssignment
                && let Some(name) = p.name()
            {
                return Some(property_key_range(file, name));
            }
            get_token_by_kind(file, fn_node, Kind::FunctionKeyword)
        }
        Kind::MethodDeclaration | Kind::GetAccessor | Kind::SetAccessor => {
            fn_node.name().map(|name| property_key_range(file, name))
        }
        Kind::Constructor => get_constructor_key_token(file, fn_node),
        Kind::ArrowFunction => fn_node
            .as_arrow_function()
            .equals_greater_than_token
            .map(|arrow| trim_node_range(file, arrow)),
        _ => None,
    }
}

fn property_key_range(file: P<SourceFile>, name: P<Node>) -> Range {
    if name.kind() == Kind::ComputedPropertyName {
        return trim_node_range(file, unparen(name.as_computed_property_name().expression));
    }
    trim_node_range(file, name)
}

fn token_scan_start(node: P<Node>) -> u32 {
    if let Some(modifiers) = node.modifiers()
        && let Some(&last_mod) = modifiers.nodes().last()
    {
        return last_mod.end().expect_source("modifier end");
    }
    node.pos().expect_source("node pos")
}

fn get_token_by_kind(file: P<SourceFile>, node: P<Node>, kind: Kind) -> Option<Range> {
    let node_end = node.end().expect_source("node end");
    let mut s = tsrs_scanner::get_scanner_for_source_file(file, token_scan_start(node));
    while s.token() != Kind::EndOfFile && s.token_start() < node_end {
        if s.token() == kind {
            return Some(Range { pos: s.token_start(), end: s.token_end() });
        }
        s.scan();
    }
    None
}

fn get_constructor_key_token(file: P<SourceFile>, node: P<Node>) -> Option<Range> {
    let node_end = node.end().expect_source("node end");
    let mut s = tsrs_scanner::get_scanner_for_source_file(file, token_scan_start(node));
    while s.token() != Kind::EndOfFile && s.token_start() < node_end {
        if matches!(s.token(), Kind::ConstructorKeyword | Kind::StringLiteral) {
            return Some(Range { pos: s.token_start(), end: s.token_end() });
        }
        s.scan();
    }
    None
}
