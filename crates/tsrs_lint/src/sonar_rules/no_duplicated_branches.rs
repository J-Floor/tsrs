//! Port of `SonarJS` rule `no-duplicated-branches` (S1871) from
//! `internal/rules/no_duplicated_branches`.

use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext, trim_node_range};
use crate::sonar_rules::shared as sonar;
use crate::sonar_rules::shared::equivalence::{self, TokenCache};

const MESSAGE: &str =
    "Merge this {{type}} with the identical one on line {{line}}, or update it if it should differ.";

fn report_issue(ctx: &mut RuleContext<'_>, node: P<Node>, equivalent_node: P<Node>, typ: &str) {
    let equivalent_range = trim_node_range(ctx.source_file, equivalent_node);
    let (line, _) = sonar::get_line_and_column(ctx.source_file, equivalent_range.pos);
    let line_str = line.to_string();
    let secondary = [sonar::to_secondary_location(ctx.source_file, equivalent_node, "Original")];
    sonar::report_node(
        ctx,
        node,
        RuleMessage {
            id: "sameConditionalBlock".into(),
            description: sonar::expand_message(MESSAGE, &[("type", typ), ("line", &line_str)]),
            help: String::new(),
        },
        &secondary,
    );
}

fn has_required_size(cache: &mut TokenCache, nodes: &[P<Node>]) -> bool {
    let Some(&first_node) = nodes.first() else {
        return false;
    };
    let last_node = *nodes.last().unwrap_or(&first_node);
    let mut first_start: Option<usize> = None;
    let mut last_end: Option<usize> = None;
    for token in cache.tokens(first_node) {
        if token.value != "{" && token.value != "}" {
            if first_start.is_none() {
                first_start = Some(token.start);
            }
            last_end = Some(token.end);
        }
    }
    for token in cache.tokens(last_node) {
        if token.value != "{" && token.value != "}" {
            if first_start.is_none() {
                first_start = Some(token.start);
            }
            last_end = Some(token.end);
        }
    }
    let (Some(start), Some(end)) = (first_start, last_end) else {
        return false;
    };
    cache.line(end.saturating_sub(1)) > cache.line(start)
}

fn all_equivalent_without_default(
    count: usize,
    ends_with_default: bool,
    mut equivalent: impl FnMut(usize) -> bool,
) -> bool {
    if ends_with_default || count <= 1 {
        return false;
    }
    for index in 0..count - 1 {
        if !equivalent(index) {
            return false;
        }
    }
    true
}

fn expand_single_block_statement(nodes: &[P<Node>]) -> &[P<Node>] {
    if nodes.len() == 1 && nodes[0].kind() == Kind::Block {
        return nodes[0].as_block().statements.nodes();
    }
    nodes
}

fn visit_if_statement(ctx: &mut RuleContext<'_>, cache: &mut TokenCache, if_stmt: P<Node>) {
    if sonar::get_parent(if_stmt).is_some_and(sonar::is_if_statement) {
        return;
    }
    let (branches, ends_with_else) = equivalence::collect_if_branches(if_stmt);

    if all_equivalent_without_default(branches.len(), ends_with_else, |index| {
        cache.are_equivalent_default(Some(branches[index + 1]), Some(branches[index]))
    }) {
        for (i, &branch) in branches[1..].iter().enumerate() {
            report_issue(ctx, branch, branches[i], "branch");
        }
        return;
    }

    for (i, &branch) in branches.iter().enumerate().skip(1) {
        if has_required_size(cache, &[branch]) {
            for &prev in &branches[..i] {
                if cache.are_equivalent_default(Some(branch), Some(prev)) {
                    report_issue(ctx, branch, prev, "branch");
                    break;
                }
            }
        }
    }
}

fn visit_switch_statement(ctx: &mut RuleContext<'_>, cache: &mut TokenCache, switch_stmt: P<Node>) {
    let cases = switch_stmt.as_switch_statement().case_block.as_case_block().clauses.nodes();
    let (_, ends_with_default) = equivalence::collect_switch_branches(switch_stmt);
    let mut non_empty_cases: Vec<P<Node>> = Vec::new();
    let mut cases_without_break: Vec<&[P<Node>]> = Vec::new();
    for &c in cases {
        let without_break =
            equivalence::take_without_break(expand_single_block_statement(c.statements()));
        if !without_break.is_empty() {
            non_empty_cases.push(c);
            cases_without_break.push(without_break);
        }
    }

    if all_equivalent_without_default(cases_without_break.len(), ends_with_default, |index| {
        cache.are_equivalent_lists_default(
            cases_without_break[index + 1],
            cases_without_break[index],
        )
    }) {
        for (i, &case_stmt) in non_empty_cases[1..].iter().enumerate() {
            report_issue(ctx, case_stmt, non_empty_cases[i], "case");
        }
        return;
    }

    for (i, &case_i) in cases.iter().enumerate().skip(1) {
        let first_clause_without_break =
            equivalence::take_without_break(expand_single_block_statement(case_i.statements()));
        if has_required_size(cache, first_clause_without_break) {
            for &case_j in &cases[..i] {
                let second_clause_without_break = equivalence::take_without_break(
                    expand_single_block_statement(case_j.statements()),
                );
                if cache.are_equivalent_lists_default(
                    first_clause_without_break,
                    second_clause_without_break,
                ) {
                    report_issue(ctx, case_i, case_j, "case");
                    break;
                }
            }
        }
    }
}

#[derive(Default)]
pub struct NoDuplicatedBranches {
    cache: Option<TokenCache>,
}

impl Rule for NoDuplicatedBranches {
    fn initialize(&mut self, ctx: &mut RuleContext<'_>) {
        self.cache = Some(TokenCache::new(ctx.source_file));
    }

    fn listens_to(&self, listener: Listener) -> bool {
        matches!(listener, Listener::Enter(Kind::IfStatement | Kind::SwitchStatement))
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        let cache = self.cache.get_or_insert_with(|| TokenCache::new(ctx.source_file));
        match listener {
            Listener::Enter(Kind::IfStatement) => visit_if_statement(ctx, cache, node),
            Listener::Enter(Kind::SwitchStatement) => visit_switch_statement(ctx, cache, node),
            _ => {}
        }
    }
}
