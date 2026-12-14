//! Port of `SonarJS` rule `no-unused-collection` (S4030) from `internal/rules/no_unused_collection`.

use tsrs_ast::{self as ast, Kind, ModifierFlags, Node, SourceFile};
use tsrs_core::P;

use crate::protocol::{Range, RuleMessage};
use crate::rule::{Listener, Rule, RuleContext, trim_node_range};
use crate::sonar_rules::shared as sonar;
use crate::sonar_rules::shared::{DefinitionType, Reference, ScopeId, ScopeManager, ScopeType, VariableId};

fn build_unused_collection_message() -> RuleMessage {
    RuleMessage {
        id: "unusedCollection".into(),
        description: "Either use this collection's contents or remove the collection.".into(),
        help: String::new(),
    }
}

#[derive(Default)]
pub struct NoUnusedCollection;

impl Rule for NoUnusedCollection {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(listener, Listener::Enter(Kind::EndOfFile))
    }

    fn visit(&mut self, _listener: Listener, _node: P<Node>, ctx: &mut RuleContext<'_>) {
        let root_scope = sonar::get_scope(ctx, ctx.source_file.as_node());
        let sm_rc = sonar::get_scope_manager(ctx);
        let sm = sm_rc.borrow();
        let mut unused_idents = Vec::new();
        collect_unused_collections(&sm, root_scope, &mut unused_idents);
        drop(sm);
        for ident in unused_idents {
            let range = identifier_range(ctx.source_file, ident);
            ctx.report_range(range, build_unused_collection_message());
        }
    }
}

fn identifier_range(file: P<SourceFile>, name: P<Node>) -> Range {
    let r = trim_node_range(file, name);
    if let Some(decl) = name.parent()
        && decl.kind() == Kind::VariableDeclaration
        && decl.name() == Some(name)
    {
        let d = decl.as_variable_declaration();
        if let Some(type_node) = sonar::estree_type_annotation(d.type_()) {
            return Range { pos: r.pos, end: type_node.end().expect_source("type end") };
        }
        if let Some(excl) = d.exclamation_token() {
            return Range { pos: r.pos, end: excl.end().expect_source("exclamation end") };
        }
    }
    r
}

fn collect_unused_collections(
    sm: &ScopeManager,
    scope_id: ScopeId,
    unused: &mut Vec<P<Node>>,
) {
    let scope = sm.scope(scope_id);
    if scope.scope_type != ScopeType::Global {
        for &var_id in &scope.variables {
            if is_unused_collection(sm, var_id)
                && let Some(&first_ident) = sm.var(var_id).identifiers.first()
            {
                unused.push(first_ident);
            }
        }
    }
    for &child_scope in &scope.child_scopes {
        collect_unused_collections(sm, child_scope, unused);
    }
}

fn is_exported(sm: &ScopeManager, var_id: VariableId) -> bool {
    let var = sm.var(var_id);
    let Some(definition) = var.defs.first() else {
        return false;
    };
    if definition.def_type != DefinitionType::Variable {
        return false;
    }
    let Some(parent) = definition.parent else {
        return false;
    };
    parent.parent().is_some_and(|stmt| {
        stmt.kind() == Kind::VariableStatement
            && ast::has_syntactic_modifier(stmt, ModifierFlags::Export)
    })
}

fn is_unused_collection(sm: &ScopeManager, var_id: VariableId) -> bool {
    if is_exported(sm, var_id) {
        return false;
    }
    let var = sm.var(var_id);
    if var.references.len() <= 1 {
        return false;
    }
    let mut assign_collection = false;
    for &ref_id in &var.references {
        let r = sm.reference(ref_id);
        if r.is_write_only() {
            if is_reference_assigning_collection(r) {
                assign_collection = true;
            } else {
                return false;
            }
        } else if is_read(r) {
            return false;
        }
    }
    assign_collection
}

fn is_reference_assigning_collection(r: &Reference) -> bool {
    let Some(decl_or_expr_stmt) = sonar::find_first_matching_ancestor(r.identifier, |n| {
        matches!(n.kind(), Kind::VariableDeclaration | Kind::ExpressionStatement)
    }) else {
        return false;
    };
    if decl_or_expr_stmt.kind() == Kind::VariableDeclaration
        && let Some(init_node) = sonar::init(decl_or_expr_stmt)
    {
        return is_collection_type(init_node);
    }
    if decl_or_expr_stmt.kind() == Kind::ExpressionStatement {
        let Some(expr) = decl_or_expr_stmt.expression().map(sonar::unparen) else {
            return false;
        };
        return sonar::is_assignment_expression(expr)
            && sonar::is_reference_to(r, sonar::unparen(expr.as_binary_expression().left))
            && is_collection_type(sonar::unparen(expr.as_binary_expression().right()));
    }
    false
}

fn is_collection_type(node: P<Node>) -> bool {
    if node.kind() == Kind::ArrayLiteralExpression {
        return true;
    }
    if matches!(node.kind(), Kind::CallExpression | Kind::NewExpression) {
        if sonar::has_chain_expression_parent(node) {
            return false;
        }
        return sonar::is_identifier(sonar::callee(node), sonar::COLLECTION_CONSTRUCTOR);
    }
    false
}

fn is_read(r: &Reference) -> bool {
    let Some(expression_statement) = sonar::find_first_matching_ancestor(r.identifier, |n| {
        n.kind() == Kind::ExpressionStatement
    }) else {
        return true;
    };
    !(sonar::is_element_write(expression_statement, r, false)
        || is_writing_method_call(expression_statement, r))
}

fn is_writing_method_call(statement: P<Node>, r: &Reference) -> bool {
    let Some(call) = statement.expression().map(sonar::unparen) else {
        return false;
    };
    if call.kind() == Kind::CallExpression
        && !sonar::has_chain_expression_parent(call)
        && call.expression().is_none_or(|e| e.kind() != Kind::ImportKeyword)
        && let Some(c) = sonar::callee(call)
        && sonar::is_member_expression(c)
        && !sonar::has_chain_expression_parent(c)
        && let Some(obj) = sonar::member_object(c)
    {
        return sonar::is_reference_to(r, obj)
            && sonar::is_identifier(sonar::member_property(c), sonar::WRITING_METHODS);
    }
    false
}
