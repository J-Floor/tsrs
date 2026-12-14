//! Port of `SonarJS` rule `post-message` (S2819) from `internal/rules/post_message`.

use tsrs_ast::{self as ast, Kind, Node};
use tsrs_checker::{Type, TypeFlags};
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};
use crate::sonar_rules::shared as sonar;

const POST_MESSAGE_NAME: &str = "postMessage";
const ADD_EVENT_LISTENER_NAME: &str = "addEventListener";
const ON_MESSAGE_NAME: &str = "onmessage";

fn build_specify_target_message() -> RuleMessage {
    RuleMessage {
        id: "specifyTarget".into(),
        description: "Specify a target origin for this message.".into(),
        help: String::new(),
    }
}

fn build_verify_origin_message() -> RuleMessage {
    RuleMessage {
        id: "verifyOrigin".into(),
        description: "Verify the origin of the received message.".into(),
        help: String::new(),
    }
}

#[derive(Default)]
pub struct PostMessage;

impl Rule for PostMessage {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(listener, Listener::Enter(Kind::CallExpression | Kind::BinaryExpression))
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        if !sonar::is_required_parser_services(ctx) {
            return;
        }
        match listener {
            Listener::Enter(Kind::CallExpression) => {
                if node.expression().is_some_and(|e| e.kind() == Kind::ImportKeyword) {
                    return;
                }
                let Some(callee) = sonar::callee(node) else {
                    return;
                };
                if esquery_name(Some(callee)) == POST_MESSAGE_NAME
                    || member_property_name(callee) == POST_MESSAGE_NAME
                {
                    check_post_message_call(node, ctx);
                }
                if member_property_name(callee) == ADD_EVENT_LISTENER_NAME {
                    check_add_event_listener_call(node, ctx);
                }
            }
            Listener::Enter(Kind::BinaryExpression) if sonar::is_assignment_expression(node) => {
                check_on_message_assignment(node, ctx);
            }
            _ => {}
        }
    }
}

fn esquery_name(node: Option<P<Node>>) -> &'static str {
    let Some(node) = node else {
        return "";
    };
    match node.kind() {
        Kind::Identifier => node.text(),
        Kind::PrivateIdentifier => node.text().strip_prefix('#').unwrap_or_else(|| node.text()),
        _ => "",
    }
}

fn member_property_name(node: P<Node>) -> &'static str {
    if !sonar::is_member_expression(node) || sonar::has_chain_expression_parent(node) {
        return "";
    }
    esquery_name(sonar::member_property(node))
}

fn is_window_object(node: P<Node>, ctx: &mut RuleContext<'_>) -> bool {
    let resolved_type = sonar::get_type_from_tree_node(ctx, node);
    if !sonar::is_any_or_unknown_type(resolved_type) {
        return resolves_to_dom_window(resolved_type, ctx);
    }
    contains_window_name(node)
}

fn resolves_to_dom_window(t: P<Type>, ctx: &mut RuleContext<'_>) -> bool {
    if t.flags().intersects(TypeFlags::UnionOrIntersection) {
        t.types().iter().any(|&member| {
            has_member(member, POST_MESSAGE_NAME, ctx) && has_member(member, "frames", ctx)
        })
    } else {
        has_member(t, POST_MESSAGE_NAME, ctx) && has_member(t, "frames", ctx)
    }
}

fn has_member(t: P<Type>, property_name: &str, ctx: &mut RuleContext<'_>) -> bool {
    ctx.checker.get_property_of_type(t, property_name).is_some()
}

fn check_post_message_call(call_expr: P<Node>, ctx: &mut RuleContext<'_>) {
    let Some(callee) = sonar::callee(call_expr) else {
        return;
    };
    let arguments = call_expr.arguments();
    if arguments.len() != 2 && arguments.len() != 3 {
        return;
    }
    let Some(target_origin) =
        sonar::get_value_of_expression(ctx, arguments[1], &sonar::is_literal, false)
    else {
        return;
    };
    if target_origin.kind() != Kind::StringLiteral || target_origin.text() != "*" {
        return;
    }
    if callee.kind() == Kind::Identifier {
        ctx.report_node(callee, build_specify_target_message());
    }
    if !sonar::is_member_expression(callee) {
        return;
    }
    if let Some(obj) = sonar::member_object(callee)
        && is_window_object(obj, ctx)
    {
        ctx.report_node(callee, build_specify_target_message());
    }
}

fn check_add_event_listener_call(call_expr: P<Node>, ctx: &mut RuleContext<'_>) {
    let Some(callee) = sonar::callee(call_expr) else {
        return;
    };
    let args = call_expr.arguments();
    let Some(obj) = sonar::member_object(callee) else {
        return;
    };
    if !sonar::is_member_expression(callee)
        || !is_window_object(obj, ctx)
        || args.len() < 2
        || !is_message_type_event(args[0], ctx)
        || is_window_aliased_to_worker_global(obj, ctx)
    {
        return;
    }

    check_message_listener(ctx, args[1], callee);
}

fn check_on_message_assignment(assignment: P<Node>, ctx: &mut RuleContext<'_>) {
    let binary = assignment.as_binary_expression();
    let left = sonar::unparen(binary.left);
    if binary.operator_token.kind() != Kind::EqualsToken
        || !sonar::is_member_expression(left)
        || sonar::is_computed_member(left)
        || !sonar::is_identifier(sonar::member_property(left), &[ON_MESSAGE_NAME])
    {
        return;
    }
    let Some(obj) = sonar::member_object(left) else {
        return;
    };
    if !is_window_message_receiver(obj, ctx) {
        return;
    }

    check_message_listener(ctx, binary.right(), left);
}

fn is_window_message_receiver(node: P<Node>, ctx: &mut RuleContext<'_>) -> bool {
    let receiver = sonar::get_unique_write_usage_or_node(ctx, node, true);
    if receiver.kind() != Kind::Identifier
        || (receiver.text() != "window" && receiver.text() != "globalThis")
    {
        return false;
    }

    let receiver_type = sonar::get_type_from_tree_node(ctx, receiver);
    let on_message = ctx.checker.get_property_of_type(receiver_type, ON_MESSAGE_NAME);
    let is_dom_window = on_message.is_some_and(|sym| {
        sym.declarations().iter().any(|&declaration| {
            ast::get_source_file_of_node(declaration)
                .is_some_and(|sf| sf.file_name().ends_with("lib.dom.d.ts"))
        })
    });
    is_dom_window && !is_window_aliased_to_worker_global(node, ctx)
}

fn is_window_worker_write(reference: &sonar::Reference) -> bool {
    reference.is_write()
        && reference.identifier.text() == "window"
        && sonar::is_identifier(reference.write_expr, &["self", "global"])
}

fn is_window_aliased_to_worker_global(node: P<Node>, ctx: &mut RuleContext<'_>) -> bool {
    let variable = sonar::get_variable_from_name(ctx, "window", node);
    let sm_rc = sonar::get_scope_manager(ctx);
    if let Some(var_id) = variable {
        let sm = sm_rc.borrow();
        let var = sm.var(var_id);
        if !var.defs.is_empty() {
            return false;
        }
        return var.references.iter().any(|&rid| is_window_worker_write(sm.reference(rid)));
    }
    let sm = sm_rc.borrow();
    let scope_id = sm.get_scope(node);
    sm.scope(scope_id).through.iter().any(|&rid| is_window_worker_write(sm.reference(rid)))
}

fn check_message_listener(ctx: &mut RuleContext<'_>, listener_node: P<Node>, report_node: P<Node>) {
    let resolved_target = sonar::get_unique_write_usage_or_node(ctx, listener_node, false);
    let mut listener = sonar::resolve_function(ctx, resolved_target);
    if let Some(func) = listener
        && let Some(body) = func.body().map(sonar::unparen)
        && body.kind() == Kind::CallExpression
        && body.expression().is_some_and(|e| e.kind() != Kind::ImportKeyword)
        && !sonar::has_chain_expression_parent(body)
    {
        listener = sonar::resolve_function(ctx, body);
    }
    let Some(listener) = listener else {
        return;
    };
    let params = listener.parameters();
    let Some(&first_param) = params.first() else {
        return;
    };
    let Some(event) = estree_identifier_param(first_param) else {
        return;
    };

    if !has_verified_origin(ctx, listener, event) {
        ctx.report_node(report_node, build_verify_origin_message());
    }
}

fn estree_identifier_param(param: P<Node>) -> Option<P<Node>> {
    let p = param.as_parameter_declaration();
    let name = param.name()?;
    if p.dot_dot_dot_token().is_some()
        || p.initializer().is_some()
        || name.kind() != Kind::Identifier
    {
        return None;
    }
    Some(name)
}

fn has_verified_origin(ctx: &mut RuleContext<'_>, listener: P<Node>, event: P<Node>) -> bool {
    let sm_rc = sonar::get_scope_manager(ctx);
    let scope_id = sm_rc.borrow().acquire(listener, false);
    let Some(scope_id) = scope_id else {
        return false;
    };
    let event_identifiers: Option<Vec<P<Node>>> = {
        let mut sm = sm_rc.borrow_mut();
        sm.find_variable(scope_id, event.text(), ctx.checker).map(|var_id| {
            sm.var(var_id)
                .references
                .iter()
                .map(|&rid| sm.reference(rid).identifier)
                .collect()
        })
    };
    let Some(event_identifiers) = event_identifiers else {
        return false;
    };

    for &event_ref in &event_identifiers {
        if is_event_origin_compared(event_ref) || is_event_original_event_compared(event_ref) {
            return true;
        }
        if let Some(union_event) = find_union_event(event_ref, &event_identifiers)
            && is_reference_compared(ctx, scope_id, union_event)
        {
            return true;
        }
        if let Some(union_origin) = find_union_origin(event_ref, &event_identifiers)
            && is_event_origin_reference_compared(ctx, scope_id, union_origin)
        {
            return true;
        }
    }
    false
}

fn find_union_event(event: P<Node>, event_identifiers: &[P<Node>]) -> Option<P<Node>> {
    let logical_expr = sonar::estree_parent(event)?;
    if !sonar::is_logical_expression(logical_expr) {
        return None;
    }
    let binary = logical_expr.as_binary_expression();
    let left = sonar::unparen(binary.left);
    let right = sonar::unparen(binary.right());
    if (left == event && is_event_original_event(right, event_identifiers))
        || (right == event && is_event_original_event(left, event_identifiers))
    {
        return extract_variable_declarator_if_exists(logical_expr);
    }
    None
}

fn find_union_origin(event_ref: P<Node>, event_identifiers: &[P<Node>]) -> Option<P<Node>> {
    let member_expr = sonar::estree_parent(event_ref)?;
    if !sonar::is_member_expression(member_expr) || sonar::has_chain_expression_parent(member_expr) {
        return None;
    }
    let logical_expr = sonar::estree_parent(member_expr)?;
    if !sonar::is_logical_expression(logical_expr) {
        return None;
    }
    let binary = logical_expr.as_binary_expression();
    let left = sonar::unparen(binary.left);
    let right = sonar::unparen(binary.right());
    let matches_origin = (left == member_expr
        && is_event_original_event_origin(right, event_identifiers))
        || (right == member_expr && is_event_original_event_origin(left, event_identifiers));
    if !matches_origin {
        return None;
    }
    extract_variable_declarator_if_exists(logical_expr)
}

fn is_event_original_event_origin(member_expr: P<Node>, event_identifiers: &[P<Node>]) -> bool {
    if sonar::has_chain_expression_parent(member_expr) {
        return false;
    }
    let Some(sub_member_expr) = sonar::member_object(member_expr) else {
        return false;
    };
    if !sonar::is_member_expression(sub_member_expr)
        || sonar::has_chain_expression_parent(sub_member_expr)
    {
        return false;
    }
    let is_origin = sonar::is_identifier(sonar::member_property(member_expr), &["origin"]);
    is_event_original_event(sub_member_expr, event_identifiers) && is_origin
}

fn is_reference_compared(
    ctx: &mut RuleContext<'_>,
    scope_id: sonar::ScopeId,
    identifier: P<Node>,
) -> bool {
    check_reference(ctx, scope_id, identifier, |node| {
        let parent = sonar::estree_parent(node)?;
        if sonar::has_chain_expression_parent(parent) {
            return Some(parent);
        }
        sonar::estree_parent(parent)
    })
}

fn is_event_origin_reference_compared(
    ctx: &mut RuleContext<'_>,
    scope_id: sonar::ScopeId,
    identifier: P<Node>,
) -> bool {
    check_reference(ctx, scope_id, identifier, sonar::estree_parent)
}

fn check_reference(
    ctx: &mut RuleContext<'_>,
    scope_id: sonar::ScopeId,
    identifier: P<Node>,
    callback: impl Fn(P<Node>) -> Option<P<Node>>,
) -> bool {
    if identifier.kind() != Kind::Identifier {
        return false;
    }
    let sm_rc = sonar::get_scope_manager(ctx);
    let ref_identifiers: Option<Vec<P<Node>>> = {
        let mut sm = sm_rc.borrow_mut();
        sm.find_variable(scope_id, identifier.text(), ctx.checker).map(|var_id| {
            sm.var(var_id)
                .references
                .iter()
                .map(|&rid| sm.reference(rid).identifier)
                .collect()
        })
    };
    let Some(ref_identifiers) = ref_identifiers else {
        return false;
    };
    ref_identifiers.into_iter().any(|ident| is_in_if_statement(callback(ident)))
}

fn is_event_original_event(member_expr: P<Node>, event_identifiers: &[P<Node>]) -> bool {
    if !sonar::is_member_expression(member_expr) || sonar::has_chain_expression_parent(member_expr) {
        return false;
    }
    let Some(object) = sonar::member_object(member_expr) else {
        return false;
    };
    let is_event = object.kind() == Kind::Identifier && event_identifiers.contains(&object);
    let is_original_event =
        sonar::is_identifier(sonar::member_property(member_expr), &["originalEvent"]);
    is_event && is_original_event
}

fn extract_variable_declarator_if_exists(node: P<Node>) -> Option<P<Node>> {
    let parent = sonar::estree_parent(node)?;
    if parent.kind() != Kind::VariableDeclaration {
        return None;
    }
    parent.name()
}

fn is_event_origin_compared(event: P<Node>) -> bool {
    is_in_if_statement(find_event_origin(event))
}

fn is_event_original_event_compared(event: P<Node>) -> bool {
    let Some(event_original_event) = find_event_original_event(event) else {
        return false;
    };
    let Some(parent) = sonar::estree_parent(event_original_event) else {
        return false;
    };
    if sonar::has_chain_expression_parent(event_original_event) {
        return false;
    }
    if !is_property_origin(parent) {
        return false;
    }
    is_in_if_statement(Some(event_original_event))
}

fn find_event_origin(event: P<Node>) -> Option<P<Node>> {
    let parent = sonar::estree_parent(event)?;
    if !sonar::is_member_expression(parent) {
        return None;
    }
    is_property_origin(parent).then_some(parent)
}

fn is_property_origin(node: P<Node>) -> bool {
    sonar::is_identifier(sonar::member_property(node), &["origin"])
}

fn find_event_original_event(event: P<Node>) -> Option<P<Node>> {
    let member_expr = sonar::estree_parent(event)?;
    if !sonar::is_member_expression(member_expr) {
        return None;
    }
    let event_candidate = sonar::member_object(member_expr)?;
    let original_event_candidate = sonar::member_property(member_expr);
    if event_candidate == event
        && sonar::is_identifier(original_event_candidate, &["originalEvent"])
    {
        return Some(member_expr);
    }
    None
}

fn is_in_if_statement(node: Option<P<Node>>) -> bool {
    let Some(node) = node else {
        return false;
    };
    sonar::find_first_matching_local_ancestor(node, sonar::is_if_statement).is_some()
}

fn is_message_type_event(event_node: P<Node>, ctx: &mut RuleContext<'_>) -> bool {
    sonar::get_value_of_expression(ctx, event_node, &sonar::is_literal, false).is_some_and(
        |event_value| {
            event_value.kind() == Kind::StringLiteral
                && event_value.text().eq_ignore_ascii_case("message")
        },
    )
}

fn contains_window_name(root: P<Node>) -> bool {
    fn visit(node: P<Node>, found: &mut bool) {
        if node.kind() == Kind::Identifier && contains_window_ignore_case(node.text()) {
            *found = true;
        }
        for child in sonar::children_of(node) {
            visit(child, found);
        }
    }
    let mut found = false;
    visit(root, &mut found);
    found
}

fn contains_window_ignore_case(name: &str) -> bool {
    name.as_bytes().windows(6).any(|w| w.eq_ignore_ascii_case(b"window"))
}
