//! Port of `SonarJS` rule `unused-named-groups` (S5860) from
//! `internal/rules/unused_named_groups`.

use rustc_hash::{FxHashMap, FxHashSet};
use tsrs_ast::{self as ast, Kind, Node};
use tsrs_core::{P, jsnum};

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};
use crate::sonar_rules::shared as sonar;
use crate::sonar_rules::shared::regex::{
    self, BackrefKind, NodeId, RegExpVisitor, RegexAst, RegexNodeKind,
};

fn build_use_group_names_message() -> RuleMessage {
    RuleMessage {
        id: "useGroupNames".into(),
        description: "Directly use the group names instead of their numbers.".into(),
        help: String::new(),
    }
}

fn build_use_group_name_message(name: &str) -> RuleMessage {
    RuleMessage {
        id: "useGroupName".into(),
        description: format!("Directly use '{name}' instead of its group number."),
        help: String::new(),
    }
}

fn build_non_existing_group_message(name: &str) -> RuleMessage {
    RuleMessage {
        id: "nonExistingGroup".into(),
        description: format!("There is no group named '{name}' in the regular expression."),
        help: String::new(),
    }
}

fn build_unused_named_groups_message() -> RuleMessage {
    RuleMessage {
        id: "unusedNamedGroups".into(),
        description: "Use the named groups of this regex or remove the names.".into(),
        help: String::new(),
    }
}

struct GroupKnowledge {
    node: NodeId,
    name: String,
    used: bool,
    index: usize,
}

struct RegexKnowledge {
    node: P<Node>,
    regexp: RegexAst,
    groups: Vec<GroupKnowledge>,
    matched: bool,
}

#[derive(Default)]
pub struct UnusedNamedGroups {
    knowledge: Vec<RegexKnowledge>,
    bindings: FxHashMap<sonar::VariableId, usize>,
}

impl Rule for UnusedNamedGroups {
    fn initialize(&mut self, _ctx: &mut RuleContext<'_>) {
        self.knowledge.clear();
        self.bindings.clear();
    }

    fn listens_to(&self, listener: Listener) -> bool {
        matches!(
            listener,
            Listener::Exit(
                Kind::RegularExpressionLiteral
                    | Kind::NewExpression
                    | Kind::CallExpression
                    | Kind::ElementAccessExpression
                    | Kind::PropertyAccessExpression
            ) | Listener::Enter(Kind::EndOfFile)
        )
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        if !sonar::is_required_parser_services(ctx) {
            return;
        }
        match listener {
            Listener::Exit(Kind::RegularExpressionLiteral) => {
                if sonar::is_regex_literal(node) {
                    self.collect_knowledge(node, ctx);
                }
            }
            Listener::Exit(Kind::NewExpression) => {
                self.collect_knowledge(node, ctx);
            }
            Listener::Exit(Kind::CallExpression) => {
                self.collect_knowledge(node, ctx);
                self.collect_pattern_matcher(node, ctx);
                self.check_string_replace_group_references(node, ctx);
            }
            Listener::Exit(Kind::ElementAccessExpression) => {
                self.check_index_based_group_reference(node, ctx);
            }
            Listener::Exit(Kind::PropertyAccessExpression) => {
                if ast::is_jsx_tag_name(node) {
                    return;
                }
                self.check_non_existing_group_reference(node, ctx);
            }
            Listener::Enter(Kind::EndOfFile) => {
                self.check_unused_groups(ctx);
                self.check_indexed_groups(ctx);
                self.knowledge.clear();
                self.bindings.clear();
            }
            _ => {}
        }
    }
}

impl UnusedNamedGroups {
    fn collect_knowledge(&mut self, node: P<Node>, ctx: &mut RuleContext<'_>) {
        let mut regex_node = node;
        if node.kind() == Kind::CallExpression && regex::is_string_regex_method_call(node, ctx) {
            regex_node = sonar::unparen(node.arguments()[0]);
        }
        if let Some(parsed) = regex::get_parsed_regex(regex_node, ctx) {
            self.knowledge.push(make_regex_knowledge(regex_node, parsed));
        }
    }

    fn collect_pattern_matcher(&mut self, call_expr: P<Node>, ctx: &mut RuleContext<'_>) {
        let args = call_expr.arguments();
        if !sonar::is_method_call(call_expr) || args.is_empty() {
            return;
        }
        let Some(callee) = sonar::callee(call_expr) else {
            return;
        };
        let Some(target) = sonar::member_object(callee) else {
            return;
        };
        let Some(matcher) = sonar::get_lhs_variable(ctx, call_expr) else {
            return;
        };
        let Some(method) = sonar::member_property(callee) else {
            return;
        };
        if sonar::is_string(ctx, target) && matches!(method.text(), "match" | "matchAll") {
            let pattern = sonar::unparen(args[0]);
            self.bind(pattern, matcher, ctx);
        } else if method.text() == "exec" && sonar::is_string(ctx, sonar::unparen(args[0])) {
            self.bind(target, matcher, ctx);
        }
    }

    fn resolve(&self, matcher: P<Node>, ctx: &mut RuleContext<'_>) -> Option<usize> {
        let var_id = find_variable(matcher, ctx)?;
        self.bindings.get(&var_id).copied()
    }

    fn find_regex(&self, node: P<Node>, ctx: &mut RuleContext<'_>) -> Option<usize> {
        let mut visited = FxHashSet::default();
        self.find_regex_rec(node, &mut visited, ctx)
    }

    fn find_regex_rec(
        &self,
        node: P<Node>,
        visited: &mut FxHashSet<P<Node>>,
        ctx: &mut RuleContext<'_>,
    ) -> Option<usize> {
        if visited.insert(node)
            && let Some(var_id) = find_variable(node, ctx)
        {
            let var_name = sonar::get_scope_manager(ctx).borrow().var(var_id).name.clone();
            if let Some(value) = sonar::get_unique_write_usage(ctx, &var_name, node)
                && let Some(found) = self.find_regex_rec(value, visited, ctx)
            {
                return Some(found);
            }
        }
        self.knowledge.iter().position(|k| k.node == node)
    }

    fn bind(&mut self, pattern: P<Node>, matcher: sonar::VariableId, ctx: &mut RuleContext<'_>) {
        if let Some(idx) = self.find_regex(pattern, ctx) {
            self.knowledge[idx].matched = true;
            self.bindings.insert(matcher, idx);
        }
    }

    fn check_string_replace_group_references(
        &mut self,
        call_expr: P<Node>,
        ctx: &mut RuleContext<'_>,
    ) {
        if !regex::is_string_replace_call(call_expr, ctx) {
            return;
        }
        let args = call_expr.arguments();
        let pattern = sonar::unparen(args[0]);
        let substr = sonar::unparen(args[1]);
        let Some(k_idx) = self.find_regex(pattern, ctx) else {
            return;
        };
        let references = regex::extract_references(substr);
        let mut indexes: FxHashSet<u64> = FxHashSet::default();
        let mut names: FxHashSet<String> = FxHashSet::default();
        for r in references {
            let n = js_number(&r.value);
            if n.is_nan() {
                names.insert(r.value);
            } else {
                indexes.insert(n.to_bits());
            }
        }
        let mut indexed_group_indices = Vec::new();
        {
            let knowledge = &mut self.knowledge[k_idx];
            for (g_idx, group) in knowledge.groups.iter_mut().enumerate() {
                if names.contains(&group.name) {
                    group.used = true;
                }
                if indexes.contains(&(group.index as f64).to_bits()) {
                    group.used = true;
                    indexed_group_indices.push(g_idx);
                }
            }
        }
        if !indexed_group_indices.is_empty() {
            let locations =
                prepare_secondaries(&self.knowledge[k_idx], &indexed_group_indices, ctx, "Group");
            sonar::report_node(ctx, substr, build_use_group_names_message(), &locations);
        }
    }

    fn check_index_based_group_reference(
        &mut self,
        member_expr: P<Node>,
        ctx: &mut RuleContext<'_>,
    ) {
        let Some(matcher) = sonar::member_object(member_expr) else {
            return;
        };
        let Some(property) = sonar::member_property(member_expr) else {
            return;
        };
        let Some(k_idx) = self.resolve(matcher, ctx) else {
            return;
        };
        let Some(maybe_index) = sonar::get_value_of_expression(ctx, property, &sonar::is_literal, false)
        else {
            return;
        };
        if maybe_index.kind() != Kind::NumericLiteral {
            return;
        }
        let index = js_number(maybe_index.text());
        let found = {
            let knowledge = &mut self.knowledge[k_idx];
            knowledge
                .groups
                .iter_mut()
                .enumerate()
                .find(|(_, grp)| {
                    #[expect(clippy::float_cmp, reason = "exact numeric literal index match from JS ===")]
                    let eq = (grp.index as f64) == index;
                    eq
                })
                .map(|(g_idx, grp)| {
                    grp.used = true;
                    (g_idx, grp.name.clone())
                })
        };
        if let Some((g_idx, name)) = found {
            let locations = prepare_secondaries(&self.knowledge[k_idx], &[g_idx], ctx, "Group");
            sonar::report_node(ctx, property, build_use_group_name_message(&name), &locations);
        }
    }

    fn check_non_existing_group_reference(
        &mut self,
        member_expr: P<Node>,
        ctx: &mut RuleContext<'_>,
    ) {
        let Some(matcher) = sonar::member_object(member_expr) else {
            return;
        };
        let Some(k_idx) = self.resolve(matcher, ctx) else {
            return;
        };
        let group_nodes = extract_group_nodes(member_expr);
        for group_node in group_nodes {
            let group_name = group_node.text();
            let found = {
                let knowledge = &mut self.knowledge[k_idx];
                if let Some(grp) = knowledge.groups.iter_mut().find(|g| g.name == group_name) {
                    grp.used = true;
                    true
                } else {
                    false
                }
            };
            if !found {
                let all_indices: Vec<usize> = (0..self.knowledge[k_idx].groups.len()).collect();
                let locations =
                    prepare_secondaries(&self.knowledge[k_idx], &all_indices, ctx, "Named group");
                sonar::report_node(
                    ctx,
                    group_node,
                    build_non_existing_group_message(group_name),
                    &locations,
                );
            }
        }
    }

    fn check_unused_groups(&self, ctx: &mut RuleContext<'_>) {
        for knowledge in &self.knowledge {
            if !knowledge.matched {
                continue;
            }
            let unused_indices: Vec<usize> = knowledge
                .groups
                .iter()
                .enumerate()
                .filter(|(_, g)| !g.used)
                .map(|(i, _)| i)
                .collect();
            if !unused_indices.is_empty() {
                let locations = prepare_secondaries(knowledge, &unused_indices, ctx, "Named group");
                sonar::report_node(
                    ctx,
                    knowledge.node,
                    build_unused_named_groups_message(),
                    &locations,
                );
            }
        }
    }

    fn check_indexed_groups(&self, ctx: &mut RuleContext<'_>) {
        for knowledge in &self.knowledge {
            for (g_idx, group) in knowledge.groups.iter().enumerate() {
                let locations = prepare_secondaries(knowledge, &[g_idx], ctx, "Group");
                let refs = match knowledge.regexp.kind(group.node) {
                    RegexNodeKind::CapturingGroup { references, .. } => references.as_slice(),
                    _ => &[],
                };
                for &reference in refs {
                    let is_named = matches!(
                        knowledge.regexp.kind(reference),
                        RegexNodeKind::Backreference { ref_kind: BackrefKind::Name(_), .. }
                    );
                    if !is_named
                        && let Some(loc) = regex::get_regexp_location(
                            knowledge.node,
                            &knowledge.regexp,
                            reference,
                            ctx,
                            [0, 0],
                        )
                    {
                        sonar::report_range(
                            ctx,
                            loc,
                            build_use_group_name_message(&group.name),
                            &locations,
                        );
                    }
                }
            }
        }
    }
}

fn js_number(value: &str) -> f64 {
    jsnum::from_string(value).0
}

fn find_variable(node: P<Node>, ctx: &mut RuleContext<'_>) -> Option<sonar::VariableId> {
    if node.kind() == Kind::Identifier {
        return sonar::get_variable_from_name(ctx, node.text(), node);
    }
    None
}

fn ancestor_parent(node: P<Node>) -> (Option<P<Node>>, bool) {
    if sonar::has_chain_expression_parent(node) {
        return (None, true);
    }
    (sonar::estree_parent(node), false)
}

fn extract_group_nodes(member_expr: P<Node>) -> Vec<P<Node>> {
    if !sonar::is_dot_notation(member_expr) {
        return Vec::new();
    }
    let Some(property) = sonar::member_property(member_expr) else {
        return Vec::new();
    };
    let (mut parent, mut is_chain) = ancestor_parent(member_expr);
    while !is_chain && let Some(p) = parent && p.kind() == Kind::NonNullExpression {
        (parent, is_chain) = ancestor_parent(p);
    }
    if is_chain {
        return Vec::new();
    }
    let Some(parent) = parent else {
        return Vec::new();
    };
    match property.text() {
        "groups" => extract_named_or_destructured_group_nodes(parent),
        "indices" => {
            if sonar::is_dot_notation(parent)
                && sonar::member_property(parent).is_some_and(|p| p.text() == "groups")
            {
                let (gp, gp_chain) = ancestor_parent(parent);
                if !gp_chain
                    && let Some(gp) = gp
                {
                    return extract_named_or_destructured_group_nodes(gp);
                }
            }
            Vec::new()
        }
        _ => Vec::new(),
    }
}

fn destructured_key(element: P<Node>) -> Option<P<Node>> {
    let mut key = match element.kind() {
        Kind::BindingElement => {
            let be = element.as_binding_element();
            if be.dot_dot_dot_token().is_some() {
                return None;
            }
            be.property_name().or_else(|| element.name())
        }
        Kind::PropertyAssignment | Kind::ShorthandPropertyAssignment => element.name(),
        _ => return None,
    }?;
    if key.kind() == Kind::ComputedPropertyName {
        key = sonar::unparen(key.expression()?);
    }
    Some(key)
}

fn extract_named_or_destructured_group_nodes(node: P<Node>) -> Vec<P<Node>> {
    if sonar::is_dot_notation(node) || sonar::is_index_notation(node) {
        return sonar::member_property(node).into_iter().collect();
    }
    if sonar::is_object_destructuring(node) {
        let elements: &[P<Node>] = if node.kind() == Kind::VariableDeclaration {
            node.name().map_or(&[], |n| n.elements())
        } else {
            sonar::unparen(node.as_binary_expression().left).properties()
        };
        let mut out = Vec::new();
        for &prop in elements {
            if let Some(key) = destructured_key(prop)
                && key.kind() == Kind::Identifier
            {
                out.push(key);
            }
        }
        return out;
    }
    Vec::new()
}

fn prepare_secondaries(
    knowledge: &RegexKnowledge,
    group_indices: &[usize],
    ctx: &RuleContext<'_>,
    label: &str,
) -> Vec<sonar::IssueLocation> {
    let mut locations = Vec::new();
    for &idx in group_indices {
        let grp = &knowledge.groups[idx];
        if let Some(loc) =
            regex::get_regexp_location(knowledge.node, &knowledge.regexp, grp.node, ctx, [0, 0])
        {
            locations.push(sonar::to_secondary_location_range(
                loc,
                format!("{label} '{}'", grp.name),
            ));
        }
    }
    locations
}

struct KnowledgeCollector {
    capturing_groups: Vec<NodeId>,
    backreferences: Vec<NodeId>,
}

impl RegExpVisitor for KnowledgeCollector {
    fn on_backreference_enter(&mut self, ast: &RegexAst, id: NodeId) {
        let RegexNodeKind::Backreference { ambiguous, resolved, .. } = ast.kind(id) else {
            return;
        };
        let should_save = if *ambiguous {
            resolved.iter().flatten().any(|&cg| {
                matches!(
                    ast.kind(cg),
                    RegexNodeKind::CapturingGroup { name: Some(n), .. } if !n.is_empty()
                )
            })
        } else {
            resolved.first().copied().flatten().is_some_and(|cg| {
                matches!(ast.kind(cg), RegexNodeKind::CapturingGroup { name: Some(_), .. })
            })
        };
        if should_save {
            self.backreferences.push(id);
        }
    }

    fn on_capturing_group_enter(&mut self, _ast: &RegexAst, id: NodeId) {
        self.capturing_groups.push(id);
    }
}

fn make_regex_knowledge(node: P<Node>, regexp: RegexAst) -> RegexKnowledge {
    let mut collector =
        KnowledgeCollector { capturing_groups: Vec::new(), backreferences: Vec::new() };
    regex::visit_regexp_ast(&regexp, regexp.root, &mut collector);

    let mut groups = Vec::new();
    for (index, &cg_id) in collector.capturing_groups.iter().enumerate() {
        if let RegexNodeKind::CapturingGroup { name: Some(name), .. } = regexp.kind(cg_id)
            && !name.is_empty()
        {
            let used = collector.backreferences.iter().any(|&br_id| {
                let RegexNodeKind::Backreference { ambiguous, resolved, .. } = regexp.kind(br_id)
                else {
                    return false;
                };
                if *ambiguous {
                    resolved.contains(&Some(cg_id))
                } else {
                    resolved.first().copied().flatten() == Some(cg_id)
                }
            });
            groups.push(GroupKnowledge {
                node: cg_id,
                name: name.clone(),
                used,
                index: index + 1,
            });
        }
    }
    RegexKnowledge { node, regexp, groups, matched: false }
}
