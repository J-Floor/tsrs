//! HTML table grid layout helper ported from `internal/sonar/jsx/table.go`.

use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use super::accessibility::{get_element_type, js_trim, split_whitespace};
use super::is_html_element::is_html_element;
use super::jsx::{
    attributes, children, is_jsx_element, is_jsx_empty_expression, is_jsx_expression_container,
    opening_element,
};
use super::jsx_ast_utils::{get_literal_prop_value, get_prop, parse_int};

/// TS `TableCell`.
#[derive(Clone, Debug)]
pub struct TableCell {
    pub is_header: bool,
    /// `headers?: string[]`; `None` is `undefined`.
    pub headers: Option<Vec<String>>,
    /// `id?: string`; `None` is `undefined`, `Some("")` is an empty string.
    pub id: Option<String>,
    /// The `JSXElement` of the cell.
    pub node: P<Node>,
    pub internal_node_id: usize,
}

#[derive(Clone)]
struct TableCellInternal {
    cell: TableCell,
    row_span: f64,
}

const MAX_ROW_SPAN: f64 = 65_534.0;
const MAX_COL_SPAN: f64 = 1_000.0;

fn is_known_table_structure_element(name: &str) -> bool {
    matches!(name, "thead" | "tbody" | "tfoot")
}

fn compute_span(tree: P<Node>, span_key: &str) -> f64 {
    if let Some(span_attr) = get_prop(attributes(opening_element(tree)), span_key) {
        parse_int(&get_literal_prop_value(Some(span_attr)).to_js_string())
    } else {
        1.0
    }
}

fn row_span(tree: P<Node>) -> f64 {
    let value = compute_span(tree, "rowspan");
    // Special case: 0 is valid for rowspan (means span all remaining rows).
    if value == 0.0 {
        return 0.0;
    }
    value.clamp(1.0, MAX_ROW_SPAN)
}

fn col_span(tree: P<Node>) -> f64 {
    compute_span(tree, "colspan").clamp(1.0, MAX_COL_SPAN)
}

fn get_headers(tree: P<Node>) -> Option<Vec<String>> {
    let headers = get_prop(attributes(opening_element(tree)), "headers")?;
    let header_val = get_literal_prop_value(Some(headers));
    let header_str = header_val.to_js_string();
    if header_val.truthy() && !js_trim(&header_str).is_empty() {
        return Some(split_whitespace(&header_str).into_iter().map(str::to_owned).collect());
    }
    None
}

fn get_id(tree: P<Node>) -> Option<String> {
    let id = get_prop(attributes(opening_element(tree)), "id")?;
    Some(get_literal_prop_value(Some(id)).to_js_string())
}

/// Extracts rows of a `JSXElement` or `JSXFragment`; `None` is TS `null`.
fn extract_rows(tree: P<Node>) -> Option<Vec<Vec<Option<TableCellInternal>>>> {
    let mut rows: Vec<Vec<Option<TableCellInternal>>> = Vec::new();
    let mut internal_node_count = 0usize;
    let mut unknown_table_structure = false;

    for &child in children(tree) {
        if is_jsx_element(child) {
            let child_type = get_element_type(opening_element(child)).to_lowercase();
            if child_type == "tr" {
                if let Some(extracted_row) = extract_row(child, &mut internal_node_count) {
                    rows.push(extracted_row);
                } else {
                    unknown_table_structure = true;
                }
            } else if child_type == "table" {
                // skip nested tables
            } else if is_known_table_structure_element(&child_type) {
                match extract_rows(child) {
                    None => unknown_table_structure = true,
                    Some(extracted_rows) if !extracted_rows.is_empty() => {
                        rows.extend(extracted_rows);
                    }
                    Some(_) => {}
                }
            } else if !is_html_element(child) {
                unknown_table_structure = true;
            }
        } else if is_jsx_expression_container(child) && !is_jsx_empty_expression(child) {
            unknown_table_structure = true;
        } else if child.kind() == Kind::JsxFragment {
            match extract_rows(child) {
                None => unknown_table_structure = true,
                Some(extracted_rows) if !extracted_rows.is_empty() => {
                    rows.extend(extracted_rows);
                }
                Some(_) => {}
            }
        }
    }

    if unknown_table_structure { None } else { Some(rows) }
}

fn extract_row(
    tree: P<Node>,
    internal_node_count: &mut usize,
) -> Option<Vec<Option<TableCellInternal>>> {
    let mut row = Vec::new();
    for &child in children(tree) {
        if is_jsx_empty_expression(child) || child.kind() == Kind::JsxText {
            // Skip comment / whitespace text.
            continue;
        }
        let is_td_or_th = is_jsx_element(child) && {
            let name = opening_element(child).tag_name();
            name.kind() == Kind::Identifier && matches!(name.text(), "td" | "th")
        };
        if !is_td_or_th {
            return None;
        }
        let col_span_value = col_span(child);
        let row_span_value = row_span(child);
        if col_span_value.is_nan() || row_span_value.is_nan() {
            return None;
        }
        let headers = get_headers(child);
        let id = get_id(child);
        let is_header = opening_element(child).tag_name().text() == "th";
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "col_span_value is non-NaN and clamped to [1.0, MAX_COL_SPAN]"
        )]
        let col_span_count = col_span_value.ceil() as usize;
        for _ in 0..col_span_count {
            row.push(Some(TableCellInternal {
                row_span: row_span_value,
                cell: TableCell {
                    is_header,
                    headers: headers.clone(),
                    id: id.clone(),
                    node: child,
                    internal_node_id: *internal_node_count,
                },
            }));
        }
        *internal_node_count += 1;
    }
    Some(row)
}

/// `computeGrid(context, tree)` for a `JSXElement`: the cells of a table laid out in a grid, with
/// row and column spans expanded; `None` is TS `null` (unknown table structure).
pub fn compute_grid(tree: P<Node>) -> Option<Vec<Vec<TableCell>>> {
    let mut rows = extract_rows(tree)?;
    if rows.is_empty() {
        return Some(Vec::new());
    }
    let nb_columns = rows[0].len();
    let mut columns: Vec<Option<TableCellInternal>> = vec![None; nb_columns];
    let mut row = 0usize;
    let mut result: Vec<Vec<TableCell>> = Vec::new();
    while row < rows.len() {
        let mut result_row: Vec<TableCell> = Vec::new();
        let mut index_in_row = 0usize;
        // Checks if any of the cells in the current row that is added was used from incoming rows[row].
        let mut used_current_row = false;
        // Checks if row was built entirely out of columns with rowSpan == 0.
        let mut only_max_row_span = true;
        for col_slot in &mut columns {
            if col_slot.is_none() {
                if index_in_row == rows[row].len() {
                    // Reached the end of the current row from the table definition.
                    continue;
                }
                *col_slot = rows[row][index_in_row].take();
                index_in_row += 1;
                used_current_row = true;
            }
            let Some(current_cell) = col_slot.as_mut() else {
                continue;
            };
            result_row.push(current_cell.cell.clone());
            if current_cell.row_span > 0.0 {
                // At least one cell is not built entirely out of columns with rowSpan == 0.
                only_max_row_span = false;
                current_cell.row_span -= 1.0;
                if current_cell.row_span == 0.0 {
                    *col_slot = None;
                }
            }
        }
        if only_max_row_span {
            // If the row was built entirely out of columns with rowSpan == 0, finish construction.
            break;
        }
        result.push(result_row);
        if used_current_row {
            // Increment row index only if we used any of the cells from the incoming rows[row].
            row += 1;
        }
    }
    Some(result)
}
