//! Port of `SonarJS` rule `no-incompatible-assertion-types` (S5845) from
//! `internal/rules/no_incompatible_assertion_types`.

use rustc_hash::FxHashSet;
use tsrs_ast::{Kind, Node};
use tsrs_checker::{Checker, Type, TypeFlags};
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};
use crate::sonar_rules::shared as sonar;
use crate::sonar_rules::shared::testing::{
    Assertion, AssertionComparison, AssertionKind, extract_test_assertion,
};

const INCOMPATIBLE_STATIC_TYPES_MESSAGE: &str = "Review this equality assertion: the compared expressions have incompatible static types (\"{{actual}}\" and \"{{expected}}\").";

fn build_incompatible_static_types_message(actual: &str, expected: &str) -> RuleMessage {
    RuleMessage {
        id: "incompatibleStaticTypes".into(),
        description: sonar::expand_message(
            INCOMPATIBLE_STATIC_TYPES_MESSAGE,
            &[("actual", actual), ("expected", expected)],
        ),
        help: String::new(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PrimitiveCategory {
    String,
    Number,
    Boolean,
    BigInt,
    Symbol,
    Null,
    Undefined,
    Object,
}

#[derive(Default)]
pub struct NoIncompatibleAssertionTypes {
    monkey_patched_receivers: FxHashSet<sonar::VariableId>,
}

impl Rule for NoIncompatibleAssertionTypes {
    fn initialize(&mut self, _ctx: &mut RuleContext<'_>) {
        self.monkey_patched_receivers.clear();
    }

    fn listens_to(&self, listener: Listener) -> bool {
        matches!(listener, Listener::Enter(Kind::BinaryExpression | Kind::CallExpression))
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        if !sonar::is_required_parser_services(ctx) {
            return;
        }
        match listener {
            Listener::Enter(Kind::BinaryExpression) => {
                if sonar::is_assignment_expression(node) {
                    self.collect_monkey_patched_receiver(ctx, node);
                }
            }
            Listener::Enter(Kind::CallExpression) => {
                if node.expression().is_some_and(|e| e.kind() == Kind::ImportKeyword) {
                    return;
                }
                self.check_assertion(ctx, node);
            }
            _ => {}
        }
    }
}

impl NoIncompatibleAssertionTypes {
    fn has_stable_primitive_type(
        &self,
        ctx: &mut RuleContext<'_>,
        node: P<Node>,
        node_type: P<Type>,
    ) -> bool {
        if self.get_monkey_patched_receiver(ctx, node).is_some() {
            return false;
        }
        if get_primitive_categories(node_type).is_none() {
            return false;
        }
        let Some(root_identifier) = get_root_identifier(node) else {
            return true;
        };

        let Some(var_id) = sonar::get_variable_from_name(ctx, root_identifier.text(), node) else {
            return true;
        };
        let write_exprs: Vec<Option<P<Node>>> = {
            let sm_rc = sonar::get_scope_manager(ctx);
            let sm = sm_rc.borrow();
            sm.var(var_id)
                .references
                .iter()
                .map(|&rid| sm.reference(rid))
                .filter(|r| r.is_write())
                .map(|r| r.write_expr)
                .collect()
        };
        for write_expr in write_exprs {
            if !is_precisely_typed_write(ctx, write_expr) {
                return false;
            }
        }
        true
    }

    fn get_monkey_patched_receiver(
        &self,
        ctx: &mut RuleContext<'_>,
        node: P<Node>,
    ) -> Option<sonar::VariableId> {
        let callee = sonar::callee(node)?;
        if !is_call_expression(node) || !is_member_expression(callee) {
            return None;
        }
        let obj = sonar::member_object(callee)?;
        let root_identifier = get_root_identifier(obj)?;
        let var_id = sonar::get_variable_from_name(ctx, root_identifier.text(), node)?;
        self.monkey_patched_receivers.contains(&var_id).then_some(var_id)
    }

    fn collect_monkey_patched_receiver(&mut self, ctx: &mut RuleContext<'_>, node: P<Node>) {
        if !sonar::is_assignment_expression(node) {
            return;
        }
        let binary = node.as_binary_expression();
        let left = sonar::unparen(binary.left);
        if binary.operator_token.kind() != Kind::EqualsToken
            || !sonar::is_member_expression(left)
            || !is_function_like_expression(sonar::unparen(binary.right()))
        {
            return;
        }

        let Some(obj) = sonar::member_object(left) else {
            return;
        };
        let Some(root_identifier) = get_root_identifier(obj) else {
            return;
        };

        if let Some(var_id) = sonar::get_variable_from_name(ctx, root_identifier.text(), node) {
            self.monkey_patched_receivers.insert(var_id);
        }
    }

    fn check_assertion(&self, ctx: &mut RuleContext<'_>, node: P<Node>) {
        let Some(assertion) = extract_test_assertion(ctx, node) else {
            return;
        };
        if !is_relevant_assertion(assertion) {
            return;
        }
        let Some(expected_node) = assertion.expected else {
            return;
        };

        let raw_actual = sonar::get_type_from_tree_node(ctx, assertion.actual);
        let actual_type = ctx.checker.get_base_type_of_literal_type_exported(raw_actual);
        let raw_expected = sonar::get_type_from_tree_node(ctx, expected_node);
        let expected_type = ctx.checker.get_base_type_of_literal_type_exported(raw_expected);
        if !self.has_stable_primitive_type(ctx, assertion.actual, actual_type)
            || !self.has_stable_primitive_type(ctx, expected_node, expected_type)
        {
            return;
        }

        if let Some((actual, expected)) =
            get_incompatibility(actual_type, expected_type, ctx.checker)
        {
            sonar::report_node(
                ctx,
                assertion.report_node,
                build_incompatible_static_types_message(&actual, &expected),
                &[],
            );
        }
    }
}

fn is_relevant_assertion(assertion: Assertion) -> bool {
    assertion.kind == AssertionKind::Comparison
        && matches!(
            assertion.comparison,
            Some(AssertionComparison::Strict | AssertionComparison::Deep)
        )
}

fn get_incompatibility(
    actual_type: P<Type>,
    expected_type: P<Type>,
    checker: &mut Checker,
) -> Option<(String, String)> {
    let actual_categories = get_primitive_categories(actual_type)?;
    let expected_categories = get_primitive_categories(expected_type)?;

    for &actual_category in &actual_categories {
        for &expected_category in &expected_categories {
            if actual_category == expected_category
                || is_conservative_category(actual_category)
                || is_conservative_category(expected_category)
            {
                return None;
            }
        }
    }

    Some((
        checker.type_to_string_exported(actual_type),
        checker.type_to_string_exported(expected_type),
    ))
}

fn is_conservative_category(category: PrimitiveCategory) -> bool {
    matches!(
        category,
        PrimitiveCategory::Object | PrimitiveCategory::Null | PrimitiveCategory::Undefined
    )
}

fn get_primitive_categories(t: P<Type>) -> Option<Vec<PrimitiveCategory>> {
    let members: &[P<Type>] = if t.is_union() { t.types() } else { std::slice::from_ref(&t) };
    let mut categories = Vec::with_capacity(members.len());
    for &member in members {
        categories.push(get_primitive_category(member)?);
    }
    Some(categories)
}

fn get_primitive_category(t: P<Type>) -> Option<PrimitiveCategory> {
    let flags = t.flags();
    let indeterminate_flags =
        TypeFlags::Any | TypeFlags::Unknown | TypeFlags::TypeParameter | TypeFlags::IndexedAccess;
    if flags.intersects(indeterminate_flags) {
        return None;
    }
    if flags.intersects(TypeFlags::StringLike) {
        return Some(PrimitiveCategory::String);
    }
    if flags.intersects(TypeFlags::NumberLike) {
        return Some(PrimitiveCategory::Number);
    }
    if flags.intersects(TypeFlags::BooleanLike) {
        return Some(PrimitiveCategory::Boolean);
    }
    if flags.intersects(TypeFlags::BigIntLike) {
        return Some(PrimitiveCategory::BigInt);
    }
    if flags.intersects(TypeFlags::ESSymbolLike) {
        return Some(PrimitiveCategory::Symbol);
    }
    if flags.intersects(TypeFlags::Null) {
        return Some(PrimitiveCategory::Null);
    }
    if flags.intersects(TypeFlags::Undefined | TypeFlags::Void) {
        return Some(PrimitiveCategory::Undefined);
    }
    if flags.intersects(TypeFlags::Object) {
        return Some(PrimitiveCategory::Object);
    }
    None
}

fn is_precisely_typed_write(ctx: &mut RuleContext<'_>, write_expr: Option<P<Node>>) -> bool {
    let Some(write_expr) = write_expr else {
        return false;
    };
    let raw = sonar::get_type_from_tree_node(ctx, write_expr);
    let base = ctx.checker.get_base_type_of_literal_type_exported(raw);
    get_primitive_categories(base).is_some()
}

fn get_root_identifier(node: P<Node>) -> Option<P<Node>> {
    let mut current = sonar::unparen(node);
    while sonar::is_member_expression(current) {
        let obj = sonar::member_object(current)?;
        current = obj;
    }
    (current.kind() == Kind::Identifier).then_some(current)
}

fn is_function_like_expression(node: P<Node>) -> bool {
    matches!(node.kind(), Kind::FunctionExpression | Kind::ArrowFunction)
}

fn is_call_expression(child: P<Node>) -> bool {
    child.kind() == Kind::CallExpression
        && child.expression().is_some_and(|e| e.kind() != Kind::ImportKeyword)
        && !sonar::has_chain_expression_parent(child)
}

fn is_member_expression(child: P<Node>) -> bool {
    sonar::is_member_expression(child) && !sonar::has_chain_expression_parent(child)
}
