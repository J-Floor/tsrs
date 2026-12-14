//! Port of `internal/sonar/testing/supertest.go`.

use rustc_hash::{FxHashMap, FxHashSet};
use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use crate::rule::RuleContext;
use crate::sonar_rules::shared as sonar;

use super::ava::{resolve_local_helper, resolve_single_write_expression};
use super::expect_call_chain::{is_call_expression, is_call_node, is_member_expression};
use super::other_frameworks::is_async_or_generator;

pub fn supertest_is_assertion(ctx: &mut RuleContext<'_>, node: P<Node>) -> bool {
    if !is_call_node(Some(node)) {
        return false;
    }
    if let Some(fqn) = sonar::get_fully_qualified_name(ctx, node)
        && is_supertest_fqn_assertion(&fqn)
    {
        return true;
    }
    let mut helper = SupertestHelper { visiting: FxHashSet::default() };
    helper.value(ctx, node, &FxHashMap::default(), true).assertion
}

fn is_supertest_fqn_assertion(fqn: &str) -> bool {
    if fqn.is_empty() {
        return false;
    }
    let names: Vec<&str> = fqn.split('.').collect();
    names.len() >= 3 && names[0] == "supertest" && names[names.len() - 1] == "expect"
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SupertestRequestKind {
    None,
    Agent,
    Test,
}

#[derive(Clone, Copy)]
struct SupertestValue {
    kind: SupertestRequestKind,
    assertion: bool,
    plugin: bool,
}

const SUPERTEST_UNKNOWN: SupertestValue =
    SupertestValue { kind: SupertestRequestKind::None, assertion: false, plugin: false };
const SUPERTEST_PLUGIN_REQUEST: SupertestValue =
    SupertestValue { kind: SupertestRequestKind::None, assertion: false, plugin: true };

type SupertestParameterValues = FxHashMap<sonar::VariableId, SupertestValue>;

struct SupertestHelper {
    visiting: FxHashSet<P<Node>>,
}

impl SupertestHelper {
    fn value(
        &mut self,
        ctx: &mut RuleContext<'_>,
        node: P<Node>,
        arguments_by_parameter: &SupertestParameterValues,
        root: bool,
    ) -> SupertestValue {
        let unwrapped = sonar::unwrap_typescript_expression(node);
        let root = root && unwrapped == node;
        let node = unwrapped;
        if !self.visiting.insert(node) {
            return SUPERTEST_UNKNOWN;
        }
        let result = if sonar::is_identifier(Some(node), &[]) {
            self.identifier_value(ctx, node, arguments_by_parameter)
        } else if !is_call_node(Some(node))
            || sonar::is_optional(node)
            || (!root && sonar::has_chain_expression_parent(node))
        {
            SUPERTEST_UNKNOWN
        } else {
            self.call_value(ctx, node, arguments_by_parameter)
        };
        self.visiting.remove(&node);
        result
    }

    fn identifier_value(
        &mut self,
        ctx: &mut RuleContext<'_>,
        node: P<Node>,
        parameters: &SupertestParameterValues,
    ) -> SupertestValue {
        if let Some(var_id) = sonar::get_variable_from_name(ctx, node.text(), node)
            && let Some(&param_val) = parameters.get(&var_id)
        {
            return SupertestValue { assertion: false, ..param_val };
        }
        let resolved = resolve_single_write_expression(ctx, node);
        if resolved == node {
            return SUPERTEST_UNKNOWN;
        }
        let mut result = self.value(ctx, resolved, parameters, false);
        result.assertion = false;
        result
    }

    fn call_value(
        &mut self,
        ctx: &mut RuleContext<'_>,
        node: P<Node>,
        parameters: &SupertestParameterValues,
    ) -> SupertestValue {
        if is_supertest_call(ctx, node) {
            return SupertestValue {
                kind: SupertestRequestKind::Agent,
                assertion: false,
                plugin: false,
            };
        }
        let Some(raw_callee) = sonar::callee(node) else {
            return SUPERTEST_UNKNOWN;
        };
        let callee = sonar::unwrap_typescript_expression(raw_callee);
        if is_member_expression(Some(callee)) {
            return self.method_value(ctx, callee, parameters);
        }
        if !sonar::is_identifier(Some(callee), &[]) {
            return SUPERTEST_UNKNOWN;
        }
        if node.arguments().iter().any(|&arg| arg.kind() == Kind::SpreadElement) {
            return SUPERTEST_UNKNOWN;
        }
        if let Some(helper) = resolve_local_helper(ctx, callee)
            && !is_async_or_generator(helper)
        {
            return self.helper_value(ctx, helper, node, parameters);
        }
        SUPERTEST_UNKNOWN
    }

    fn method_value(
        &mut self,
        ctx: &mut RuleContext<'_>,
        callee: P<Node>,
        parameters: &SupertestParameterValues,
    ) -> SupertestValue {
        let Some(mut method) = sonar::member_property(callee) else {
            return SUPERTEST_UNKNOWN;
        };
        let computed = sonar::is_computed_member(callee);
        if computed {
            method = resolve_single_write_expression(ctx, method);
        }
        let name = if (!computed && sonar::is_identifier(Some(method), &[]))
            || sonar::is_string_literal(method)
        {
            Some(method.text())
        } else {
            None
        };
        if name == Some("use") {
            return SUPERTEST_PLUGIN_REQUEST;
        }
        if sonar::is_optional(callee) {
            return SUPERTEST_UNKNOWN;
        }
        let Some(name) = name else {
            return SUPERTEST_UNKNOWN;
        };
        let Some(obj) = sonar::member_object(callee) else {
            return SUPERTEST_UNKNOWN;
        };
        let receiver = self.value(ctx, obj, parameters, false);
        if receiver.plugin {
            return receiver;
        }
        if receiver.kind == SupertestRequestKind::None
            || (name == "expect" && receiver.kind != SupertestRequestKind::Test)
        {
            return SUPERTEST_UNKNOWN;
        }
        SupertestValue {
            kind: SupertestRequestKind::Test,
            assertion: receiver.assertion || name == "expect",
            plugin: false,
        }
    }

    fn helper_value(
        &mut self,
        ctx: &mut RuleContext<'_>,
        helper: P<Node>,
        call: P<Node>,
        outer_parameters: &SupertestParameterValues,
    ) -> SupertestValue {
        let parameters = self.bind_arguments(ctx, helper, call, outer_parameters);
        if let Some(returned) = sonar::get_returned_expression(helper) {
            return self.value(ctx, returned, &parameters, false);
        }
        if let Some(body) = helper.body()
            && body.kind() == Kind::Block
        {
            let statements = body.as_block().statements.nodes();
            if statements.len() == 1
                && statements[0].kind() == Kind::ExpressionStatement
                && let Some(expr) = statements[0].expression()
            {
                return SupertestValue {
                    kind: SupertestRequestKind::None,
                    assertion: self.value(ctx, expr, &parameters, false).assertion,
                    plugin: false,
                };
            }
        }
        SUPERTEST_UNKNOWN
    }

    fn bind_arguments(
        &mut self,
        ctx: &mut RuleContext<'_>,
        helper: P<Node>,
        call: P<Node>,
        outer_parameters: &SupertestParameterValues,
    ) -> SupertestParameterValues {
        let mut parameters = outer_parameters.clone();
        let arguments = call.arguments();
        for (index, &parameter) in helper.parameters().iter().enumerate() {
            if parameter.as_parameter_declaration().dot_dot_dot_token().is_some() {
                continue;
            }
            let Some(binding) = parameter.name() else {
                continue;
            };
            if !sonar::is_identifier(Some(binding), &[]) {
                continue;
            }
            let Some(var_id) = sonar::get_variable_from_name(ctx, binding.text(), binding) else {
                continue;
            };
            let reassigned = {
                let sm_rc = sonar::get_scope_manager(ctx);
                let sm = sm_rc.borrow();
                has_non_init_write(&sm, var_id)
            };
            if reassigned {
                continue;
            }
            let input = arguments.get(index).copied().or_else(|| parameter.initializer());
            let val = if let Some(inp) = input {
                self.value(ctx, inp, outer_parameters, false)
            } else {
                SUPERTEST_UNKNOWN
            };
            parameters.insert(var_id, val);
        }
        parameters
    }
}

fn has_non_init_write(sm: &sonar::ScopeManager, var_id: sonar::VariableId) -> bool {
    sm.var(var_id).references.iter().any(|&rid| {
        let r = sm.reference(rid);
        r.is_write() && !r.init
    })
}

fn is_supertest_call(ctx: &mut RuleContext<'_>, returned: P<Node>) -> bool {
    let Some(raw_callee) = sonar::callee(returned) else {
        return false;
    };
    let callee = sonar::unwrap_typescript_expression(raw_callee);
    let fqn = sonar::get_fully_qualified_name(ctx, callee)
        .or_else(|| sonar::get_fully_qualified_name(ctx, returned));
    let Some(fqn) = fqn else {
        return false;
    };
    if fqn != "supertest" && fqn != "supertest.agent" {
        return false;
    }
    has_direct_supertest_origin(ctx, callee, &fqn)
}

fn has_direct_supertest_origin(ctx: &mut RuleContext<'_>, callee: P<Node>, fqn: &str) -> bool {
    if !sonar::is_identifier(Some(callee), &[]) {
        return fqn == "supertest" && is_stable_supertest_require(ctx, callee);
    }
    let Some(var_id) = sonar::get_variable_from_name(ctx, callee.text(), callee) else {
        return false;
    };
    let (def, has_write, unique_write) = {
        let sm_rc = sonar::get_scope_manager(ctx);
        let sm = sm_rc.borrow();
        let variable = sm.var(var_id);
        if variable.defs.len() != 1 {
            return false;
        }
        let has_write = variable.references.iter().any(|&rid| sm.reference(rid).is_write());
        let unique_write = sonar::unparen_opt(sonar::get_unique_write_reference(&sm, var_id));
        (variable.defs[0].clone(), has_write, unique_write)
    };
    if def.def_type == sonar::DefinitionType::ImportBinding {
        return is_stable_supertest_import(has_write, &def, fqn);
    }
    is_stable_supertest_require_binding(ctx, unique_write, &def, fqn)
}

fn is_stable_supertest_import(has_write: bool, definition: &sonar::Definition, fqn: &str) -> bool {
    let specifier = definition.node;
    if specifier.kind() == Kind::ImportSpecifier {
        let imp = specifier.as_import_specifier();
        let imported = imp.property_name().unwrap_or_else(|| imp.name());
        let name = imported.text();
        return definition.parent.is_some_and(|p| {
            p.kind() == Kind::ImportDeclaration
                && p.as_import_declaration().module_specifier.text() == "supertest"
        }) && (name == "default" || name == "agent")
            && !has_write;
    }
    fqn == "supertest"
        && matches!(specifier.kind(), Kind::ImportClause | Kind::NamespaceImport)
        && !has_write
}

fn is_stable_supertest_require_binding(
    ctx: &mut RuleContext<'_>,
    unique_write: Option<P<Node>>,
    definition: &sonar::Definition,
    fqn: &str,
) -> bool {
    if definition.def_type != sonar::DefinitionType::Variable || fqn != "supertest" {
        return false;
    }
    let id = definition.node.name();
    let Some(init) = sonar::init(definition.node) else {
        return false;
    };
    sonar::is_identifier(id, &[])
        && unique_write == Some(init)
        && is_stable_supertest_require(ctx, init)
}

fn is_stable_supertest_require(ctx: &mut RuleContext<'_>, node: P<Node>) -> bool {
    if !is_call_expression(Some(node)) || !sonar::is_require_module(node, &["supertest"]) {
        return false;
    }
    let Some(callee) = sonar::callee(node) else {
        return false;
    };
    let var_id = sonar::get_variable_from_name(ctx, "require", callee);
    let sm_rc = sonar::get_scope_manager(ctx);
    let sm = sm_rc.borrow();
    if let Some(vid) = var_id {
        let variable = sm.var(vid);
        if !variable.defs.is_empty() {
            return false;
        }
        return !variable.references.iter().any(|&rid| {
            let r = sm.reference(rid);
            r.identifier.text() == "require" && r.is_write()
        });
    }
    let global = sm.scope(sm.global_scope);
    !global.through.iter().any(|&rid| {
        let r = sm.reference(rid);
        r.identifier.text() == "require" && r.is_write()
    })
}
