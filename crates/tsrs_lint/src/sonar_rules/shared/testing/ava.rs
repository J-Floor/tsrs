//! Port of `internal/sonar/testing/ava.go`.

use std::sync::LazyLock;

use rustc_hash::FxHashSet;
use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use crate::rule::RuleContext;
use crate::sonar_rules::shared as sonar;

use super::expect_call_chain::{is_call_node, is_member_expression};
use super::mocha::TestCase;
use super::test_frameworks::FrameworkTestCase;

const AVA_MODULE: &str = "ava";

static AVA_TEST_NAME: LazyLock<regress::Regex> = LazyLock::new(|| {
    regress::Regex::new(r"^ava(?:\.serial)?(?:\.failing)?(?:\.(only|skip))?$")
        .expect("valid ava test regex")
});

static AVA_TODO_NAME: LazyLock<regress::Regex> = LazyLock::new(|| {
    regress::Regex::new(r"^ava(?:\.serial)?\.todo$").expect("valid ava todo regex")
});

const AVA_ASSERTION_METHODS: &[&str] = &[
    "assert",
    "deepEqual",
    "fail",
    "false",
    "falsy",
    "is",
    "like",
    "not",
    "notDeepEqual",
    "notRegex",
    "notThrows",
    "notThrowsAsync",
    "pass",
    "plan",
    "regex",
    "snapshot",
    "throws",
    "throwsAsync",
    "true",
    "truthy",
    "try",
];

fn is_ava_assertion_method(method: &str) -> bool {
    AVA_ASSERTION_METHODS.contains(&method)
}

pub fn ava_is_enabled(ctx: &mut RuleContext<'_>) -> bool {
    sonar::get_dependencies_sanitize_paths(ctx).has(AVA_MODULE)
        && sonar::imports_module(ctx, &[AVA_MODULE])
}

pub fn ava_get_test_declaration(
    ctx: &mut RuleContext<'_>,
    call: P<Node>,
) -> Option<(bool, String)> {
    if call.arguments().is_empty() {
        return None;
    }
    let callee = sonar::callee(call)?;
    let name = sonar::get_fully_qualified_name(ctx, callee)?;
    if AVA_TODO_NAME.find(&name).is_some() {
        return Some((false, String::new()));
    }
    if let Some(m) = AVA_TEST_NAME.find(&name) {
        let modifier = m.group(1).map_or_default(|r| name[r].to_owned());
        return Some((modifier != "skip", modifier));
    }
    None
}

pub fn ava_extract_test_case(ctx: &mut RuleContext<'_>, call: P<Node>) -> Option<TestCase> {
    let arguments = call.arguments();
    let first = arguments.first().copied();
    let second = arguments.get(1).copied();
    let callback = ava_resolve_callback(ctx, first).or_else(|| ava_resolve_callback(ctx, second))?;
    Some(TestCase { node: sonar::callee(call)?, callback })
}

fn ava_resolve_callback(ctx: &mut RuleContext<'_>, node: Option<P<Node>>) -> Option<P<Node>> {
    let node = sonar::unparen(node?);
    if sonar::is_function_node(node) {
        return Some(node);
    }
    if sonar::is_identifier(Some(node), &[]) {
        return resolve_local_helper(ctx, node);
    }
    None
}

fn ava_static_property_name(property: Option<P<Node>>, computed: bool) -> Option<String> {
    let property = property?;
    if !computed && sonar::is_identifier(Some(property), &[]) {
        return Some(property.text().to_owned());
    }
    if sonar::is_string_literal(property) {
        return Some(property.text().to_owned());
    }
    if computed && sonar::is_static_template_literal(property) {
        return sonar::cook_template_literal(property);
    }
    None
}

pub(crate) fn first_parameter_identifier(callback: P<Node>) -> Option<P<Node>> {
    let parameters = callback.parameters();
    let &first = parameters.first()?;
    let parameter = first.as_parameter_declaration();
    if parameter.dot_dot_dot_token().is_some() || parameter.initializer().is_some() {
        return None;
    }
    let name = first.name()?;
    sonar::is_identifier(Some(name), &[]).then_some(name)
}

fn ava_is_context_reference(
    ctx: &mut RuleContext<'_>,
    expression: P<Node>,
    callback: P<Node>,
) -> bool {
    let Some(parameter) = first_parameter_identifier(callback) else {
        return false;
    };
    let reference = resolve_single_write_expression(ctx, expression);
    if !sonar::is_identifier(Some(reference), &[]) {
        return false;
    }
    let Some(var_id) = sonar::get_variable_from_name(ctx, parameter.text(), parameter) else {
        return false;
    };
    {
        let sm_rc = sonar::get_scope_manager(ctx);
        let sm = sm_rc.borrow();
        let variable = sm.var(var_id);
        if variable.references.iter().any(|&rid| sm.reference(rid).is_write()) {
            return false;
        }
    }
    sonar::get_variable_from_name(ctx, reference.text(), reference) == Some(var_id)
}

fn ava_get_destructured_method(pattern: Option<P<Node>>, binding: P<Node>) -> Option<String> {
    let pattern = pattern?;
    if pattern.kind() != Kind::ObjectBindingPattern {
        return None;
    }
    for &element in pattern.elements() {
        let binding_element = element.as_binding_element();
        if binding_element.dot_dot_dot_token().is_some()
            || binding_element.initializer().is_some()
            || element.name() != Some(binding)
        {
            continue;
        }
        let (key, computed) = if let Some(prop_name) = binding_element.property_name() {
            if prop_name.kind() == Kind::ComputedPropertyName {
                (prop_name.expression().map(sonar::unparen), true)
            } else {
                (Some(prop_name), false)
            }
        } else {
            (element.name(), false)
        };
        return ava_static_property_name(key, computed);
    }
    None
}

fn parameter_pattern(callback: P<Node>) -> Option<P<Node>> {
    let parameters = callback.parameters();
    let &first = parameters.first()?;
    let parameter = first.as_parameter_declaration();
    if parameter.dot_dot_dot_token().is_some() || parameter.initializer().is_some() {
        return None;
    }
    first.name()
}

fn ava_resolve_destructured_method(
    ctx: &mut RuleContext<'_>,
    callee: P<Node>,
    callback: P<Node>,
) -> Option<String> {
    let var_id = sonar::get_variable_from_name(ctx, callee.text(), callee)?;
    let (def_type, def_node, def_name, has_write, unique_write) = {
        let sm_rc = sonar::get_scope_manager(ctx);
        let sm = sm_rc.borrow();
        let variable = sm.var(var_id);
        if variable.defs.len() != 1 {
            return None;
        }
        let def = &variable.defs[0];
        let has_write = variable.references.iter().any(|&rid| sm.reference(rid).is_write());
        let unique_write = sonar::unparen_opt(sonar::get_unique_write_reference(&sm, var_id));
        (def.def_type, def.node, def.name, has_write, unique_write)
    };

    if def_type == sonar::DefinitionType::Parameter && def_node == callback {
        if has_write {
            return None;
        }
        return ava_get_destructured_method(parameter_pattern(callback), def_name);
    }
    if def_type == sonar::DefinitionType::Variable {
        let init = sonar::init(def_node)?;
        if unique_write == Some(init) && ava_is_context_reference(ctx, init, callback) {
            return ava_get_destructured_method(def_node.name(), def_name);
        }
    }
    None
}

fn ava_get_assertion_method(
    ctx: &mut RuleContext<'_>,
    callee: P<Node>,
    callback: P<Node>,
) -> Option<String> {
    let value = resolve_single_write_expression(ctx, callee);
    if sonar::is_identifier(Some(value), &[]) {
        return ava_resolve_destructured_method(ctx, value, callback);
    }
    if is_member_expression(Some(value))
        && let Some(obj) = sonar::member_object(value)
        && ava_is_context_reference(ctx, obj, callback)
    {
        return ava_static_property_name(
            sonar::member_property(value),
            sonar::is_computed_member(value),
        );
    }
    None
}

pub fn ava_is_assertion(
    ctx: &mut RuleContext<'_>,
    node: P<Node>,
    test_case: Option<&FrameworkTestCase>,
) -> bool {
    let Some(test_case) = test_case else {
        return false;
    };
    if test_case.framework != "ava" || !is_call_node(Some(node)) {
        return false;
    }
    let callback = test_case.test_case.callback;
    let Some(raw_callee) = sonar::callee(node) else {
        return false;
    };
    let callee = resolve_single_write_expression(ctx, raw_callee);
    if let Some(method) = ava_get_assertion_method(ctx, callee, callback)
        && is_ava_assertion_method(&method)
    {
        return true;
    }
    if is_member_expression(Some(callee))
        && ava_static_property_name(
            sonar::member_property(callee),
            sonar::is_computed_member(callee),
        )
        .as_deref()
            == Some("skip")
        && let Some(obj) = sonar::member_object(callee)
        && let Some(skipped) = ava_get_assertion_method(ctx, obj, callback)
    {
        return is_ava_assertion_method(&skipped);
    }
    false
}

pub fn ava_get_async_assertion_node(
    ctx: &mut RuleContext<'_>,
    node: P<Node>,
    callback: P<Node>,
) -> Option<P<Node>> {
    let callee = sonar::callee(node)?;
    let method = ava_get_assertion_method(ctx, callee, callback)?;
    if method == "throwsAsync" || method == "notThrowsAsync" { Some(callee) } else { None }
}

pub(crate) fn resolve_local_helper(
    ctx: &mut RuleContext<'_>,
    identifier: P<Node>,
) -> Option<P<Node>> {
    let var_id = sonar::get_variable_from_name(ctx, identifier.text(), identifier)?;
    let sm_rc = sonar::get_scope_manager(ctx);
    let sm = sm_rc.borrow();
    let variable = sm.var(var_id);
    if variable.defs.len() != 1 {
        return None;
    }
    let definition = &variable.defs[0];
    if definition.def_type == sonar::DefinitionType::FunctionName
        && definition.node.kind() == Kind::FunctionDeclaration
        && definition.node.body().is_some()
    {
        if variable.references.iter().any(|&rid| sm.reference(rid).is_write()) {
            return None;
        }
        return Some(definition.node);
    }
    if definition.def_type == sonar::DefinitionType::Variable {
        let initializer = sonar::init(definition.node)?;
        if matches!(initializer.kind(), Kind::FunctionExpression | Kind::ArrowFunction)
            && sonar::unparen_opt(sonar::get_unique_write_reference(&sm, var_id))
                == Some(initializer)
        {
            return Some(initializer);
        }
    }
    None
}

pub(crate) fn resolve_single_write_expression(
    ctx: &mut RuleContext<'_>,
    node: P<Node>,
) -> P<Node> {
    let mut seen = FxHashSet::default();
    let mut value = sonar::unwrap_typescript_expression(node);
    while sonar::is_identifier(Some(value), &[]) {
        if !seen.insert(value) {
            break;
        }
        let Some(var_id) = sonar::get_variable_from_name(ctx, value.text(), value) else {
            break;
        };
        let next_write = {
            let sm_rc = sonar::get_scope_manager(ctx);
            let sm = sm_rc.borrow();
            let variable = sm.var(var_id);
            if variable.defs.len() == 1 {
                let def = &variable.defs[0];
                if def.def_type == sonar::DefinitionType::Variable
                    && sonar::is_identifier(def.node.name(), &[])
                {
                    sonar::get_unique_write_reference(&sm, var_id)
                } else {
                    None
                }
            } else {
                None
            }
        };
        let Some(write) = next_write else {
            break;
        };
        value = sonar::unwrap_typescript_expression(write);
    }
    value
}
