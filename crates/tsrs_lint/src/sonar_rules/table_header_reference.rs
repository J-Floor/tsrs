//! Port of `SonarJS` rule `table-header-reference` (S5260) from
//! `internal/rules/table_header_reference`.

use std::collections::BTreeSet;
use std::collections::hash_map::Entry;

use rustc_hash::{FxHashMap, FxHashSet};
use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};
use crate::sonar_rules::shared::jsx;

struct BlockInfo<'a> {
    min_row: usize,
    max_row: usize,
    min_col: usize,
    max_col: usize,
    cell: &'a jsx::TableCell,
}

/// Extracts an alternative representation of the blocks making up the table. Takes into account
/// that a single block can span more than just a 1x1 cell thanks to the `rowspan` and `colspan`
/// attributes. Each block is assigned an internal number during computation. Afterward, for each
/// block, we compute its position in the resulting table. The result is in insertion order.
fn compile_block_info(grid: &[Vec<jsx::TableCell>]) -> Vec<BlockInfo<'_>> {
    let mut internal_node_to_index: FxHashMap<usize, usize> = FxHashMap::default();
    let mut order: Vec<BlockInfo<'_>> = Vec::new();
    for (row, element) in grid.iter().enumerate() {
        for (col, cell) in element.iter().enumerate() {
            if cell.headers.is_none() {
                continue;
            }
            match internal_node_to_index.entry(cell.internal_node_id) {
                Entry::Occupied(entry) => {
                    let info = &mut order[*entry.get()];
                    info.max_row = row;
                    info.max_col = col;
                }
                Entry::Vacant(entry) => {
                    entry.insert(order.len());
                    order.push(BlockInfo {
                        min_row: row,
                        max_row: row,
                        min_col: col,
                        max_col: col,
                        cell,
                    });
                }
            }
        }
    }
    order
}

fn verify_header_references(ctx: &mut RuleContext<'_>, tree: P<Node>) {
    let Some(grid) = jsx::compute_grid(tree) else {
        // Unknown table structures as well as empty tables should be considered valid
        return;
    };
    if grid.is_empty() {
        return;
    }

    let mut row_headers: Vec<BTreeSet<&str>> = Vec::with_capacity(grid.len());
    for row in &grid {
        let mut ids: BTreeSet<&str> = BTreeSet::new();
        for cell in row {
            if cell.is_header
                && let Some(id) = cell.id.as_deref()
                && !id.is_empty()
            {
                ids.insert(id);
            }
        }
        row_headers.push(ids);
    }

    let mut col_headers: Vec<BTreeSet<&str>> = Vec::with_capacity(grid[0].len());
    for idx in 0..grid[0].len() {
        let mut ids: BTreeSet<&str> = BTreeSet::new();
        for row in &grid {
            let Some(cell) = row.get(idx) else {
                continue;
            };
            if cell.is_header
                && let Some(id) = cell.id.as_deref()
                && !id.is_empty()
            {
                ids.insert(id);
            }
        }
        col_headers.push(ids);
    }

    let mut all_headers: FxHashSet<&str> = FxHashSet::default();
    for s in &row_headers {
        all_headers.extend(s.iter().copied());
    }
    for s in &col_headers {
        all_headers.extend(s.iter().copied());
    }

    for info in compile_block_info(&grid) {
        let cell = info.cell;
        let Some(headers) = cell.headers.as_deref() else {
            continue;
        };
        if headers.is_empty() {
            continue;
        }

        let mut actual_headers: FxHashSet<&str> = FxHashSet::default();
        if !col_headers.is_empty() {
            let max_col = info.max_col.min(col_headers.len() - 1);
            if info.min_col <= max_col {
                for col_set in &col_headers[info.min_col..=max_col] {
                    actual_headers.extend(col_set.iter().copied());
                }
            }
        }
        if !row_headers.is_empty() {
            let max_row = info.max_row.min(row_headers.len() - 1);
            if info.min_row <= max_row {
                for row_set in &row_headers[info.min_row..=max_row] {
                    actual_headers.extend(row_set.iter().copied());
                }
            }
        }

        for header in headers {
            if !actual_headers.contains(header.as_str()) {
                if all_headers.contains(header.as_str()) {
                    ctx.report_node(
                        cell.node,
                        RuleMessage {
                            id: "referencesOtherHeader".into(),
                            description: format!(
                                r#"id "{header}" in "headers" references the header of another column/row."#
                            ),
                            help: String::new(),
                        },
                    );
                } else {
                    ctx.report_node(
                        cell.node,
                        RuleMessage {
                            id: "noReference".into(),
                            description: format!(
                                r#"id "{header}" in "headers" does not reference any <th> header."#
                            ),
                            help: String::new(),
                        },
                    );
                }
            }
        }
    }
}

pub struct TableHeaderReference;

impl Rule for TableHeaderReference {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(listener, Listener::Enter(Kind::JsxElement | Kind::JsxSelfClosingElement))
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        if !matches!(listener, Listener::Enter(Kind::JsxElement | Kind::JsxSelfClosingElement)) {
            return;
        }
        let element_type = jsx::get_element_type(jsx::opening_element(node));
        if element_type == "table" {
            verify_header_references(ctx, node);
        }
    }
}
