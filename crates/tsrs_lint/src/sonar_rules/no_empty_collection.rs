//! Port of `SonarJS` rule `no-empty-collection` (S4158) from `internal/rules/no_empty_collection`.

use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};
use crate::sonar_rules::shared as sonar;
use crate::sonar_rules::shared::{
    DefinitionType, Reference, ScopeId, ScopeManager, ScopeType, VariableId,
};

const STRICTLY_READING_METHODS: &[&str] = &[
    // non-additive mutator methods (array)
    "copyWithin",
    "pop",
    "reverse",
    "shift",
    "sort",
    // non-additive mutator methods (map, set)
    "clear",
    "delete",
    // accessor methods (array)
    "concat",
    "flat",
    "flatMap",
    "includes",
    "indexOf",
    "join",
    "lastIndexOf",
    "slice",
    "toSource",
    "toString",
    "toLocaleString",
    // accessor methods (map, set)
    "get",
    "has",
    // iteration methods
    "entries",
    "every",
    "filter",
    "find",
    "findIndex",
    "forEach",
    "keys",
    "map",
    "reduce",
    "reduceRight",
    "some",
    "values",
];

fn build_review_usage_of_identifier_message(identifier_name: &str) -> RuleMessage {
    RuleMessage {
        id: "reviewUsageOfIdentifier".into(),
        description: format!(
            r#"Review this usage of "{identifier_name}" as it can only be empty here."#
        ),
        help: String::new(),
    }
}

#[derive(Default)]
pub struct NoEmptyCollection;

impl Rule for NoEmptyCollection {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(listener, Listener::Enter(Kind::EndOfFile))
    }

    fn visit(&mut self, _listener: Listener, _node: P<Node>, ctx: &mut RuleContext<'_>) {
        let root_scope = sonar::get_scope(ctx, ctx.source_file.as_node());
        let sm_rc = sonar::get_scope_manager(ctx);
        let sm = sm_rc.borrow();
        let mut to_report = Vec::new();
        collect_empty_collections_usage(&sm, root_scope, &mut to_report);
        drop(sm);
        for ident in to_report {
            ctx.report_node(ident, build_review_usage_of_identifier_message(ident.text()));
        }
    }
}

fn collect_empty_collections_usage(
    sm: &ScopeManager,
    scope_id: ScopeId,
    to_report: &mut Vec<P<Node>>,
) {
    let scope = sm.scope(scope_id);
    if scope.scope_type != ScopeType::Global {
        for &var_id in &scope.variables {
            collect_empty_collection_usage(sm, var_id, to_report);
        }
    }
    for &child_scope in &scope.child_scopes {
        collect_empty_collections_usage(sm, child_scope, to_report);
    }
}

fn collect_empty_collection_usage(
    sm: &ScopeManager,
    var_id: VariableId,
    to_report: &mut Vec<P<Node>>,
) {
    let variable = sm.var(var_id);
    if variable.references.len() <= 1 {
        return;
    }
    if variable
        .defs
        .iter()
        .any(|d| matches!(d.def_type, DefinitionType::Parameter | DefinitionType::ImportBinding))
    {
        return;
    }

    let mut reading_usages = Vec::new();
    let mut has_assignment_of_empty_collection = false;

    for &ref_id in &variable.references {
        let r = sm.reference(ref_id);
        if r.is_write_only() {
            if is_reference_assigning_empty_collection(r) {
                has_assignment_of_empty_collection = true;
            } else {
                return;
            }
        } else if is_reading_collection_usage(r) {
            reading_usages.push(r.identifier);
        } else {
            return;
        }
    }

    if has_assignment_of_empty_collection {
        to_report.extend(reading_usages);
    }
}

fn is_reference_assigning_empty_collection(r: &Reference) -> bool {
    let Some(decl_or_expr_stmt) = sonar::find_first_matching_ancestor(r.identifier, |n| {
        matches!(n.kind(), Kind::VariableDeclaration | Kind::ExpressionStatement)
    }) else {
        return false;
    };
    if decl_or_expr_stmt.kind() == Kind::VariableDeclaration
        && let Some(init_node) = sonar::init(decl_or_expr_stmt)
    {
        return is_empty_collection_type(init_node);
    }
    if decl_or_expr_stmt.kind() == Kind::ExpressionStatement {
        let expression = sonar::unparen(decl_or_expr_stmt.as_expression_statement().expression);
        if !sonar::is_assignment_expression(expression) {
            return false;
        }
        let assignment = expression.as_binary_expression();
        return sonar::is_reference_to(r, sonar::unparen(assignment.left))
            && is_empty_collection_type(sonar::unparen(assignment.right()));
    }
    false
}

fn is_empty_collection_type(node: P<Node>) -> bool {
    if sonar::is_array_expression(node) {
        return node.as_array_literal_expression().elements.nodes().is_empty();
    }
    if matches!(node.kind(), Kind::CallExpression | Kind::NewExpression) {
        if node.kind() == Kind::CallExpression
            && node.expression().is_some_and(|e| e.kind() == Kind::ImportKeyword)
        {
            return false;
        }
        if sonar::has_chain_expression_parent(node) {
            return false;
        }
        return sonar::is_identifier(sonar::callee(node), sonar::COLLECTION_CONSTRUCTOR)
            && node.arguments().is_empty();
    }
    false
}

fn is_reading_collection_usage(r: &Reference) -> bool {
    is_strictly_reading_method_call(r) || is_for_iteration_pattern(r) || is_element_read(r)
}

fn is_strictly_reading_method_call(usage: &Reference) -> bool {
    let Some(parent) = sonar::estree_parent(usage.identifier) else {
        return false;
    };
    if sonar::is_member_expression(parent)
        && let Some(member_parent) = sonar::estree_parent(parent)
        && member_parent.kind() == Kind::CallExpression
        && member_parent.expression().is_none_or(|e| e.kind() != Kind::ImportKeyword)
        && !sonar::has_chain_expression_parent(parent)
    {
        return sonar::is_identifier(sonar::member_property(parent), STRICTLY_READING_METHODS);
    }
    false
}

fn is_for_iteration_pattern(r: &Reference) -> bool {
    let Some(for_stmt) = sonar::find_first_matching_ancestor(r.identifier, |n| {
        matches!(n.kind(), Kind::ForOfStatement | Kind::ForInStatement)
    }) else {
        return false;
    };
    sonar::unparen(for_stmt.as_for_in_or_of_statement().expression()) == r.identifier
}

fn is_element_read(r: &Reference) -> bool {
    let Some(parent) = sonar::estree_parent(r.identifier) else {
        return false;
    };
    sonar::is_member_expression(parent)
        && sonar::is_computed_member(parent)
        && !is_element_write_in_empty(parent)
}

fn is_writing_assignment_operator(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::EqualsToken
            | Kind::BarBarEqualsToken
            | Kind::AmpersandAmpersandEqualsToken
            | Kind::QuestionQuestionEqualsToken
    )
}

fn is_assignment_pattern(node: P<Node>) -> bool {
    if node.kind() != Kind::BinaryExpression
        || node.as_binary_expression().operator_token.kind() != Kind::EqualsToken
    {
        return false;
    }
    let Some(parent) = sonar::estree_parent(node) else {
        return false;
    };
    match parent.kind() {
        Kind::ArrayLiteralExpression => sonar::is_destructuring_pattern(parent),
        Kind::PropertyAssignment => parent.parent().is_some_and(sonar::is_destructuring_pattern),
        _ => false,
    }
}

fn is_element_write_in_empty(member_expression: P<Node>) -> bool {
    let ancestors = sonar::ancestors_chain(member_expression, &[]);
    let assignment = ancestors
        .iter()
        .copied()
        .find(|&n| sonar::is_assignment_expression(n) && !is_assignment_pattern(n));
    if let Some(assign) = assignment
        && is_writing_assignment_operator(assign.as_binary_expression().operator_token.kind())
    {
        let left = sonar::unparen(assign.as_binary_expression().left);
        return left == member_expression || ancestors.contains(&left);
    }
    false
}
