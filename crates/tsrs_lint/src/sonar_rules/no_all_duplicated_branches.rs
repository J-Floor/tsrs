//! Port of `SonarJS` rule `no-all-duplicated-branches` (S3923) from
//! `internal/rules/no_all_duplicated_branches`.

use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};
use crate::sonar_rules::shared as sonar;
use crate::sonar_rules::shared::equivalence::{self, TokenCache};

fn build_remove_or_edit_conditional_structure_message() -> RuleMessage {
    RuleMessage {
        id: "removeOrEditConditionalStructure".into(),
        description:
            "Remove this conditional structure or edit its code blocks so that they're not all the same."
                .into(),
        help: String::new(),
    }
}

fn build_returns_the_same_value_message() -> RuleMessage {
    RuleMessage {
        id: "returnsTheSameValue".into(),
        description:
            r#"This conditional operation returns the same value whether the condition is "true" or "false"."#
                .into(),
        help: String::new(),
    }
}

fn all_duplicated(cache: &mut TokenCache, branches: &[P<Node>]) -> bool {
    if branches.len() <= 1 {
        return false;
    }
    for pair in branches.windows(2) {
        if !cache.are_equivalent_default(Some(pair[1]), Some(pair[0])) {
            return false;
        }
    }
    true
}

fn all_duplicated_lists(cache: &mut TokenCache, branches: &[Vec<P<Node>>]) -> bool {
    if branches.len() <= 1 {
        return false;
    }
    for pair in branches.windows(2) {
        if !cache.are_equivalent_lists_default(&pair[1], &pair[0]) {
            return false;
        }
    }
    true
}

#[derive(Default)]
pub struct NoAllDuplicatedBranches {
    cache: Option<TokenCache>,
}

impl Rule for NoAllDuplicatedBranches {
    fn initialize(&mut self, ctx: &mut RuleContext<'_>) {
        self.cache = Some(TokenCache::new(ctx.source_file));
    }

    fn listens_to(&self, listener: Listener) -> bool {
        matches!(
            listener,
            Listener::Enter(
                Kind::IfStatement | Kind::SwitchStatement | Kind::ConditionalExpression
            )
        )
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        let cache = self.cache.get_or_insert_with(|| TokenCache::new(ctx.source_file));
        match listener {
            Listener::Enter(Kind::IfStatement) => {
                // don't visit `else if` statements
                if !node.parent().is_some_and(sonar::is_if_statement) {
                    let (branches, ends_with_else) = equivalence::collect_if_branches(node);
                    if ends_with_else && all_duplicated(cache, &branches) {
                        ctx.report_node(node, build_remove_or_edit_conditional_structure_message());
                    }
                }
            }
            Listener::Enter(Kind::SwitchStatement) => {
                let (branches, ends_with_default) = equivalence::collect_switch_branches(node);
                if ends_with_default && all_duplicated_lists(cache, &branches) {
                    ctx.report_node(node, build_remove_or_edit_conditional_structure_message());
                }
            }
            Listener::Enter(Kind::ConditionalExpression) => {
                let expr = node.as_conditional_expression();
                let branches = [sonar::unparen(expr.when_true), sonar::unparen(expr.when_false)];
                if all_duplicated(cache, &branches) {
                    ctx.report_node(node, build_returns_the_same_value_message());
                }
            }
            _ => {}
        }
    }
}
