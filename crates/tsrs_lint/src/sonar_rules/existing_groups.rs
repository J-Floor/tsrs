//! Port of `SonarJS` rule `existing-groups` (S6328) from `internal/rules/existing_groups`.

use rustc_hash::FxHashSet;
use tsrs_ast::{Kind, Node};
use tsrs_core::{P, jsnum};

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};
use crate::sonar_rules::shared as sonar;
use crate::sonar_rules::shared::regex::{
    self, GroupReference, NodeId, RegExpVisitor, RegexAst, RegexNodeKind,
};

fn build_non_existing_group_message(groups: &str) -> RuleMessage {
    RuleMessage {
        id: "nonExistingGroup".into(),
        description: sonar::expand_message(
            "Referencing non-existing group{{groups}}.",
            &[("groups", groups)],
        ),
        help: String::new(),
    }
}

pub struct ExistingGroups;

impl Rule for ExistingGroups {
    fn listens_to(&self, listener: Listener) -> bool {
        listener == Listener::Enter(Kind::CallExpression)
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        if listener != Listener::Enter(Kind::CallExpression)
            || !sonar::is_required_parser_services(ctx)
        {
            return;
        }
        if !regex::is_string_replace_call(node, ctx) {
            return;
        }
        let args = node.arguments();
        let pattern = sonar::unparen(args[0]);
        let substr = sonar::unparen(args[1]);
        let Some(parsed) = regex::get_parsed_regex(pattern, ctx) else {
            return;
        };
        let groups = extract_groups(&parsed);
        let references = regex::extract_references(substr);
        let invalid: Vec<GroupReference> = references
            .into_iter()
            .filter(|r| !is_referencing_existing_group(r, &groups))
            .collect();
        if !invalid.is_empty() {
            let raws: Vec<&str> = invalid.iter().map(|r| r.raw.as_str()).collect();
            let plural = if invalid.len() > 1 { "s" } else { "" };
            let groups_text = format!("{plural}: {}", raws.join(", "));
            sonar::report_node(ctx, substr, build_non_existing_group_message(&groups_text), &[]);
        }
    }
}

#[derive(Default)]
struct CapturingGroups {
    names: FxHashSet<String>,
    count: usize,
}

impl RegExpVisitor for CapturingGroups {
    fn on_capturing_group_enter(&mut self, ast: &RegexAst, id: NodeId) {
        if let RegexNodeKind::CapturingGroup { name, .. } = ast.kind(id) {
            if let Some(n) = name {
                self.names.insert(n.clone());
            }
            self.count += 1;
        }
    }
}

fn extract_groups(parsed: &RegexAst) -> CapturingGroups {
    let mut groups = CapturingGroups::default();
    regex::visit_regexp_ast(parsed, parsed.root, &mut groups);
    groups
}

fn is_referencing_existing_group(reference: &GroupReference, groups: &CapturingGroups) -> bool {
    let index = jsnum::from_string(&reference.value).0;
    if index.is_nan() {
        return groups.names.contains(&reference.value);
    }
    index >= 1.0 && index <= groups.count as f64
}
