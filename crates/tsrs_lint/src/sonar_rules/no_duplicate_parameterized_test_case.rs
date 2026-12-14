//! Port of `SonarJS` rule `no-duplicate-parameterized-test-case` (S9078) from
//! `internal/rules/no_duplicate_parameterized_test_case`.

use tsrs_ast::{Kind, Node, SourceFile};
use tsrs_core::P;

use crate::protocol::{Fix, Range, RuleMessage};
use crate::rule::{Listener, Rule, RuleContext, trim_node_range};
use crate::sonar_rules::shared as sonar;
use crate::sonar_rules::shared::equivalence;
use crate::sonar_rules::shared::testing;

fn build_duplicate_message() -> RuleMessage {
    RuleMessage {
        id: "duplicate".into(),
        description: "Remove this duplicate test case.".into(),
        help: String::new(),
    }
}

#[derive(Default)]
pub struct NoDuplicateParameterizedTestCase {
    active_frameworks: testing::ParameterizedTestFrameworks,
    enabled: bool,
    tokens: Option<equivalence::TokenCache>,
}

impl Rule for NoDuplicateParameterizedTestCase {
    fn initialize(&mut self, ctx: &mut RuleContext<'_>) {
        self.active_frameworks = testing::get_parameterized_test_frameworks(ctx);
        self.enabled = self.active_frameworks.bun
            || self.active_frameworks.jest
            || self.active_frameworks.vitest;
        self.tokens = self.enabled.then(|| equivalence::TokenCache::new(ctx.source_file));
    }

    fn listens_to(&self, listener: Listener) -> bool {
        self.enabled && listener == Listener::Enter(Kind::CallExpression)
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        if listener != Listener::Enter(Kind::CallExpression) {
            return;
        }
        if node.expression().is_some_and(|e| e.kind() == Kind::ImportKeyword) {
            return;
        }
        let Some(dataset) = get_dataset(node) else {
            return;
        };
        if !testing::has_supported_parameterized_callback(ctx, node)
            || node.arguments().len() < 2
            || !testing::is_supported_parameterized_declaration(ctx, node, self.active_frameworks)
        {
            return;
        }
        let Some(tokens) = self.tokens.as_mut() else {
            return;
        };
        report_duplicate_rows(ctx, tokens, dataset);
    }
}

#[derive(Clone, Copy)]
struct DuplicateRow {
    index: usize,
    node: P<Node>,
}

struct RowGroup {
    original: P<Node>,
    duplicates: Vec<DuplicateRow>,
}

fn report_duplicate_rows(
    ctx: &mut RuleContext<'_>,
    tokens: &mut equivalence::TokenCache,
    dataset: P<Node>,
) {
    let mut row_groups: Vec<RowGroup> = Vec::new();

    for (index, &raw_element) in
        dataset.as_array_literal_expression().elements.nodes().iter().enumerate()
    {
        if matches!(raw_element.kind(), Kind::OmittedExpression | Kind::SpreadElement) {
            continue;
        }
        let element = sonar::unparen(raw_element);

        let mut matched_idx = None;
        for (group_idx, row) in row_groups.iter().enumerate() {
            if tokens.are_equivalent_default(Some(row.original), Some(element)) {
                matched_idx = Some(group_idx);
                break;
            }
        }
        if let Some(group_idx) = matched_idx {
            row_groups[group_idx].duplicates.push(DuplicateRow { index, node: element });
        } else {
            row_groups.push(RowGroup { original: element, duplicates: Vec::new() });
        }
    }

    let mut items: Option<Vec<ArrayItem>> = None;
    for group in &row_groups {
        if group.duplicates.is_empty() {
            continue;
        }
        let original = group.original;
        let duplicates = &group.duplicates;
        let first_duplicate = duplicates[0];
        let mut secondary_locations = Vec::with_capacity(duplicates.len());
        secondary_locations.push(sonar::to_secondary_location(
            ctx.source_file,
            original,
            "Original test case.",
        ));
        for duplicate in &duplicates[1..] {
            secondary_locations.push(sonar::to_secondary_location(
                ctx.source_file,
                duplicate.node,
                "Additional duplicate test case.",
            ));
        }
        let range = trim_node_range(ctx.source_file, first_duplicate.node);
        let file = ctx.source_file;
        let cached_items = if ctx.options.fix {
            Some(items.get_or_insert_with(|| build_array_items(file, dataset)).as_slice())
        } else {
            None
        };
        sonar::report_range_with_fixes(
            ctx,
            range,
            build_duplicate_message(),
            &secondary_locations,
            || {
                cached_items
                    .map_or_else(Vec::new, |arr| remove_duplicate_rows(file, arr, duplicates))
            },
        );
    }
}

fn remove_duplicate_rows(
    file: P<SourceFile>,
    items: &[ArrayItem],
    duplicates: &[DuplicateRow],
) -> Vec<Fix> {
    let mut fixes = Vec::new();
    let mut position = 0;
    while position < duplicates.len() {
        let first_duplicate = duplicates[position];
        let mut last_duplicate = first_duplicate;
        position += 1;
        while position < duplicates.len() && duplicates[position].index == last_duplicate.index + 1 {
            last_duplicate = duplicates[position];
            position += 1;
        }
        fixes.push(remove_duplicate_row(file, items, first_duplicate.node, last_duplicate.node));
    }
    fixes
}

fn remove_duplicate_row(
    file: P<SourceFile>,
    items: &[ArrayItem],
    first_element: P<Node>,
    last_element: P<Node>,
) -> Fix {
    let text = file.text();
    let first_element_range = trim_node_range(file, first_element);
    let last_element_range = trim_node_range(file, last_element);
    let first_index = index_of_element(items, first_element).unwrap_or(0);
    let last_index = index_of_element(items, last_element).unwrap_or(0);
    let previous_token = token_before(items, first_index);
    let removal_start = get_removal_start(file, items, first_index, first_element_range);

    if let Some(trailing_comment_end) =
        get_trailing_comment_end(file, items, last_index, last_element_range)
    {
        let mut end = trailing_comment_end;
        let nl = leading_newline_length(&text[trailing_comment_end..]);
        if nl > 0 {
            end = trailing_comment_end + nl;
        }
        return Fix {
            text: String::new(),
            range: Range { pos: removal_start as u32, end: end as u32 },
        };
    }

    if has_comment_before(first_index, previous_token) {
        let next_token = token_after(items, last_index);
        let mut end = last_element_range.end as usize;
        if let Some(next_idx) = next_token
            && items[next_idx].value == ","
        {
            end = items[next_idx].end;
        }
        let mut end_with_newline = end;
        let nl = leading_newline_length(&text[end..]);
        if nl > 0 {
            end_with_newline = end + nl;
        }
        return Fix {
            text: String::new(),
            range: Range { pos: removal_start as u32, end: end_with_newline as u32 },
        };
    }

    let mut start = first_element_range.pos as usize;
    if let Some(prev_idx) = previous_token
        && items[prev_idx].value == ","
    {
        start = items[prev_idx].start;
    }
    Fix { text: String::new(), range: Range { pos: start as u32, end: last_element_range.end } }
}

fn get_removal_start(
    file: P<SourceFile>,
    items: &[ArrayItem],
    first_index: usize,
    first_element_range: Range,
) -> usize {
    if let Some(comment_start) =
        get_standalone_leading_comment_start(file, items, first_index, first_element_range)
    {
        return comment_start;
    }

    let pos = first_element_range.pos as usize;
    let line_start = line_start_of(file, pos);
    if is_blank(&file.text()[line_start..pos]) {
        return line_start;
    }
    pos
}

fn has_comment_before(first_index: usize, previous_token: Option<usize>) -> bool {
    if first_index == 0 {
        previous_token.is_some()
    } else {
        previous_token != Some(first_index - 1)
    }
}

fn get_trailing_comment_end(
    file: P<SourceFile>,
    items: &[ArrayItem],
    last_index: usize,
    last_element_range: Range,
) -> Option<usize> {
    let mut idx = last_index + 1;
    if idx < items.len() && items[idx].value == "," {
        idx += 1;
    }
    if idx >= items.len() || !items[idx].is_comment {
        return None;
    }
    let comment = &items[idx];
    if line_of(file, comment.start) != line_of(file, last_element_range.end as usize) {
        return None;
    }
    Some(comment.end)
}

fn get_standalone_leading_comment_start(
    file: P<SourceFile>,
    items: &[ArrayItem],
    first_index: usize,
    first_element_range: Range,
) -> Option<usize> {
    if first_index == 0 || !items[first_index - 1].is_comment {
        return None;
    }
    let comment = &items[first_index - 1];
    let first_pos = first_element_range.pos as usize;
    if line_of(file, comment.end) >= line_of(file, first_pos) {
        return None;
    }

    let text = file.text();
    let comment_line_start = line_start_of(file, comment.start);
    let before_comment = &text[comment_line_start..comment.start];
    let after_comment = &text[comment.end..first_pos];
    if is_blank(before_comment) && is_blank(after_comment) {
        Some(comment_line_start)
    } else {
        None
    }
}

fn get_dataset(node: P<Node>) -> Option<P<Node>> {
    let callee = sonar::callee(node)?;
    if callee.kind() != Kind::CallExpression
        || callee.expression().is_some_and(|e| e.kind() == Kind::ImportKeyword)
        || sonar::has_chain_expression_parent(callee)
    {
        return None;
    }

    let member = sonar::callee(callee)?;
    let args = callee.arguments();
    if member.kind() != Kind::PropertyAccessExpression
        || sonar::has_chain_expression_parent(member)
        || !sonar::is_identifier(member.name(), &["each"])
        || args.is_empty()
    {
        return None;
    }

    let dataset = args[0];
    if dataset.kind() == Kind::SpreadElement {
        return None;
    }

    let unwrapped = sonar::unwrap_typescript_expression(dataset);
    (unwrapped.kind() == Kind::ArrayLiteralExpression).then_some(unwrapped)
}

struct ArrayItem {
    start: usize,
    end: usize,
    value: String,
    is_comment: bool,
    element: Option<P<Node>>,
}

fn build_array_items(file: P<SourceFile>, array: P<Node>) -> Vec<ArrayItem> {
    let text = file.text();
    let array_range = trim_node_range(file, array);
    let array_pos = array_range.pos as usize;
    let array_end = array_range.end as usize;
    let mut items = vec![ArrayItem {
        start: array_pos,
        end: array_pos + 1,
        value: "[".to_owned(),
        is_comment: false,
        element: None,
    }];
    let mut position = array_pos + 1;
    for &raw_element in array.as_array_literal_expression().elements.nodes() {
        if raw_element.kind() == Kind::OmittedExpression {
            continue;
        }
        let element = sonar::unparen(raw_element);
        let element_range = trim_node_range(file, element);
        let elem_pos = element_range.pos as usize;
        let elem_end = element_range.end as usize;
        scan_gap(text, &mut items, position, elem_pos);
        items.push(ArrayItem {
            start: elem_pos,
            end: elem_end,
            value: String::new(),
            is_comment: false,
            element: Some(element),
        });
        position = elem_end;
    }
    scan_gap(text, &mut items, position, array_end.saturating_sub(1));
    items.push(ArrayItem {
        start: array_end.saturating_sub(1),
        end: array_end,
        value: "]".to_owned(),
        is_comment: false,
        element: None,
    });
    items
}

fn scan_gap(text: &str, items: &mut Vec<ArrayItem>, from: usize, to: usize) {
    let mut position = from;
    while position < to {
        let slice = &text[position..to];
        if slice.starts_with("//") {
            let mut end = position + 2;
            while end < to {
                let Some(ch) = text[end..to].chars().next() else {
                    break;
                };
                if is_line_terminator(ch) {
                    break;
                }
                end += ch.len_utf8();
            }
            items.push(ArrayItem {
                start: position,
                end,
                value: String::new(),
                is_comment: true,
                element: None,
            });
            position = end;
        } else if slice.starts_with("/*") {
            let end = text[position + 2..to]
                .find("*/")
                .map_or(to, |closing| position + 2 + closing + 2);
            items.push(ArrayItem {
                start: position,
                end,
                value: String::new(),
                is_comment: true,
                element: None,
            });
            position = end;
        } else {
            let Some(ch) = slice.chars().next() else {
                break;
            };
            let size = ch.len_utf8();
            if !is_js_whitespace(ch) {
                items.push(ArrayItem {
                    start: position,
                    end: position + size,
                    value: text[position..position + size].to_owned(),
                    is_comment: false,
                    element: None,
                });
            }
            position += size;
        }
    }
}

fn index_of_element(items: &[ArrayItem], element: P<Node>) -> Option<usize> {
    items.iter().position(|item| item.element == Some(element))
}

fn token_before(items: &[ArrayItem], index: usize) -> Option<usize> {
    (0..index).rev().find(|&i| !items[i].is_comment)
}

fn token_after(items: &[ArrayItem], index: usize) -> Option<usize> {
    (index + 1..items.len()).find(|&i| !items[i].is_comment)
}

fn line_of(file: P<SourceFile>, position: usize) -> usize {
    tsrs_scanner::get_ecma_line_of_position(&*file, position as u32)
}

fn line_start_of(file: P<SourceFile>, position: usize) -> usize {
    let line = line_of(file, position);
    tsrs_scanner::get_ecma_line_starts(&*file)[line] as usize
}

fn leading_newline_length(text: &str) -> usize {
    let mut length = 0;
    let mut position = 0;
    for ch in text.chars() {
        if !is_js_whitespace(ch) {
            break;
        }
        position += ch.len_utf8();
        if ch == '\n' {
            length = position;
        }
    }
    length
}

fn is_blank(text: &str) -> bool {
    text.chars().all(is_js_whitespace)
}

fn is_line_terminator(ch: char) -> bool {
    matches!(ch, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

fn is_js_whitespace(ch: char) -> bool {
    matches!(
        ch,
        '\t' | '\n'
            | '\x0b'
            | '\x0c'
            | '\r'
            | ' '
            | '\u{00a0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200a}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202f}'
            | '\u{205f}'
            | '\u{3000}'
            | '\u{feff}'
    )
}
