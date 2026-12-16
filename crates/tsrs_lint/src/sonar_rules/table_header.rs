//! Port of `SonarJS` rule `table-header` (S5256) from `internal/rules/table_header`.

use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};
use crate::sonar_rules::shared::jsx;

/// Detects reusable table wrapper components that receive children via props spread.
/// Returns `true` if the table has no JSX children AND has a `JSXSpreadAttribute`.
fn is_reusable_wrapper_component(tree: P<Node>) -> bool {
    let has_no_children = jsx::children(tree).is_empty();
    let has_spread_attribute = jsx::attributes(jsx::opening_element(tree))
        .iter()
        .any(|&attr| attr.kind() == Kind::JsxSpreadAttribute);
    has_no_children && has_spread_attribute
}

fn check_valid_table(tree: P<Node>) -> bool {
    let Some(grid) = jsx::compute_grid(tree) else {
        // Unknown table structure, don't raise issue
        return true;
    };
    if grid.is_empty() {
        return false;
    }
    if grid.iter().any(|row| row.iter().all(|cell| cell.is_header)) {
        return true;
    }
    for col in 0..grid[0].len() {
        if grid.iter().all(|row| row.get(col).is_none_or(|cell| cell.is_header)) {
            return true;
        }
    }
    false
}

pub struct TableHeader;

impl Rule for TableHeader {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(listener, Listener::Enter(Kind::JsxElement | Kind::JsxSelfClosingElement))
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        if !matches!(listener, Listener::Enter(Kind::JsxElement | Kind::JsxSelfClosingElement)) {
            return;
        }
        let opening_element = jsx::opening_element(node);
        let element_type = jsx::get_element_type(opening_element);
        if element_type == "table" {
            if jsx::is_presentation_table(opening_element) {
                return;
            }
            if jsx::get_hidden_state(opening_element, ctx) != jsx::HiddenState::Visible {
                return;
            }
            // Skip reusable wrapper components: tables with no children and spread props
            // where table structure is provided via props.children at usage sites
            if is_reusable_wrapper_component(node) {
                return;
            }
            if !check_valid_table(node) {
                ctx.report_node(
                    node,
                    RuleMessage {
                        id: "message".into(),
                        description: r#"Add a valid header row or column to this "<table>"."#
                            .into(),
                        help: String::new(),
                    },
                );
            }
        }
    }
}
