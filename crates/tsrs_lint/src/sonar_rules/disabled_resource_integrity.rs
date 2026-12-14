//! Port of `SonarJS` rule `disabled-resource-integrity` (S5725) from
//! `internal/rules/disabled_resource_integrity`.

use std::sync::OnceLock;

use regex::Regex;
use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};
use crate::sonar_rules::shared as sonar;

fn semver_path_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"/v?[0-9]+\.[0-9]+(?:\.[0-9]+)?(?:-[a-zA-Z0-9][a-zA-Z0-9.-]*)?(?:[/?#]|$)")
            .expect("valid semver path regex")
    })
}

fn alias_path_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"/[^/@]*@[0-9.]+(?:-[a-zA-Z0-9][a-zA-Z0-9.-]*)?(?:[/?#]|$)")
            .expect("valid alias path regex")
    })
}

fn build_missing_both_message() -> RuleMessage {
    RuleMessage {
        id: "missingBoth".into(),
        description:
            r#"Add integrity and crossorigin="anonymous" attributes to this element to enforce integrity checks."#
                .into(),
        help: String::new(),
    }
}

fn build_missing_integrity_message() -> RuleMessage {
    RuleMessage {
        id: "missingIntegrity".into(),
        description: "Add an integrity attribute to this element to enforce integrity checks."
            .into(),
        help: String::new(),
    }
}

fn build_missing_cross_origin_message() -> RuleMessage {
    RuleMessage {
        id: "missingCrossOrigin".into(),
        description:
            r#"Add a crossorigin="anonymous" attribute to this element to enforce integrity checks."#
                .into(),
        help: String::new(),
    }
}

#[derive(Default)]
pub struct DisabledResourceIntegrity;

impl Rule for DisabledResourceIntegrity {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(listener, Listener::Enter(Kind::VariableDeclaration))
    }

    fn visit(&mut self, _listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        if !sonar::is_required_parser_services(ctx) {
            return;
        }
        let Some(call_expression) = sonar::init(node) else {
            return;
        };
        if call_expression.kind() != Kind::CallExpression
            || call_expression.expression().is_some_and(|e| e.kind() == Kind::ImportKeyword)
            || sonar::has_chain_expression_parent(call_expression)
        {
            return;
        }
        let Some(left) = node.name() else {
            return;
        };
        if left.kind() != Kind::Identifier {
            return;
        }
        let Some(callee) = sonar::callee(call_expression) else {
            return;
        };
        if !sonar::is_member_expression(callee) || sonar::has_chain_expression_parent(callee) {
            return;
        }
        let type_name = sonar::get_type_as_string(ctx, left);
        if !sonar::is_identifier(sonar::member_object(callee), &["document"])
            || !sonar::is_identifier(sonar::member_property(callee), &["createElement"])
            || type_name != "HTMLScriptElement"
        {
            return;
        }
        let scope_id = sonar::get_scope(ctx, node);
        let sm_rc = sonar::get_scope_manager(ctx);
        let ref_identifiers: Option<Vec<P<Node>>> = {
            let mut sm = sm_rc.borrow_mut();
            sm.find_variable(scope_id, left.text(), ctx.checker).map(|var_id| {
                sm.var(var_id)
                    .references
                    .iter()
                    .map(|&rid| sm.reference(rid).identifier)
                    .collect()
            })
        };
        let Some(ref_identifiers) = ref_identifiers else {
            return;
        };
        if let Some(message) = should_report(&ref_identifiers) {
            ctx.report_node(node, message);
        }
    }
}

fn member_property_is_identifier(member_expression: P<Node>, name: &str) -> bool {
    sonar::is_identifier(sonar::member_property(member_expression), &[name])
}

fn assignment_right(member_expression: P<Node>) -> Option<P<Node>> {
    let parent = sonar::estree_parent(member_expression)?;
    Some(sonar::unparen(parent.as_binary_expression().right()))
}

fn is_integrity_assignment(member_expression: P<Node>) -> bool {
    sonar::is_member_expression(member_expression)
        && member_property_is_identifier(member_expression, "integrity")
}

fn is_cross_origin_assignment(member_expression: P<Node>) -> bool {
    if !sonar::is_member_expression(member_expression)
        || !member_property_is_identifier(member_expression, "crossOrigin")
    {
        return false;
    }
    !sonar::has_chain_expression_parent(member_expression)
        && sonar::estree_parent(member_expression).is_some_and(sonar::is_assignment_expression)
}

fn is_cross_origin_anonymous_assignment(member_expression: P<Node>) -> bool {
    if !is_cross_origin_assignment(member_expression) {
        return false;
    }
    assignment_right(member_expression).is_some_and(|right| {
        sonar::is_literal(right)
            && right.kind() == Kind::StringLiteral
            && right.text() == "anonymous"
    })
}

fn is_cross_origin_unresolved_assignment(member_expression: P<Node>) -> bool {
    if !is_cross_origin_assignment(member_expression) {
        return false;
    }
    assignment_right(member_expression).is_some_and(|right| !sonar::is_literal(right))
}

fn is_src_assignment(member_expression: P<Node>) -> bool {
    if !sonar::is_member_expression(member_expression)
        || !member_property_is_identifier(member_expression, "src")
        || sonar::has_chain_expression_parent(member_expression)
    {
        return false;
    }
    sonar::estree_parent(member_expression).is_some_and(sonar::is_assignment_expression)
}

fn is_versioned_remote_url(member_expression: P<Node>) -> bool {
    if !is_src_assignment(member_expression) {
        return false;
    }
    let Some(right) = assignment_right(member_expression) else {
        return false;
    };
    if !sonar::is_literal(right) || right.kind() != Kind::StringLiteral {
        return false;
    }
    let url = right.text();
    (url.starts_with("http") || url.starts_with("//"))
        && (semver_path_regex().is_match(url) || alias_path_regex().is_match(url))
}

fn should_report(ref_identifiers: &[P<Node>]) -> Option<RuleMessage> {
    let mut nb_src_assignment = 0usize;
    let mut has_versioned_remote_url = false;
    let mut has_integrity_assignment = false;
    let mut has_cross_origin_anonymous = false;
    let mut has_cross_origin_unresolved = false;

    for &ident in ref_identifiers {
        let Some(parent_node) = sonar::estree_parent(ident) else {
            continue;
        };
        if is_src_assignment(parent_node) {
            nb_src_assignment += 1;
        }
        has_versioned_remote_url = has_versioned_remote_url || is_versioned_remote_url(parent_node);
        has_integrity_assignment = has_integrity_assignment || is_integrity_assignment(parent_node);
        if is_cross_origin_anonymous_assignment(parent_node) {
            has_cross_origin_anonymous = true;
            has_cross_origin_unresolved = false;
        } else if is_cross_origin_unresolved_assignment(parent_node) {
            has_cross_origin_anonymous = false;
            has_cross_origin_unresolved = true;
        } else if is_cross_origin_assignment(parent_node) {
            has_cross_origin_anonymous = false;
            has_cross_origin_unresolved = false;
        }
    }

    if nb_src_assignment != 1 || !has_versioned_remote_url {
        return None;
    }
    let cross_origin_ok = has_cross_origin_anonymous || has_cross_origin_unresolved;
    if !has_integrity_assignment && !cross_origin_ok {
        return Some(build_missing_both_message());
    }
    if !has_integrity_assignment {
        return Some(build_missing_integrity_message());
    }
    if !cross_origin_ok {
        return Some(build_missing_cross_origin_message());
    }
    None
}
