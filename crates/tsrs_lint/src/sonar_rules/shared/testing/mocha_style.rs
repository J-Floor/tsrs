//! Port of `internal/sonar/testing/mocha_style_test_frameworks*.go` and `mocha_style_skipped_tests.go`.

use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use crate::rule::{RuleContext, trim_node_range};
use crate::sonar_rules::shared as sonar;

use super::expect_call_chain::{is_call_expression, is_member_expression};

pub const TEST_FUNCTION_NAMES: &[&str] = &["it", "specify", "test"];
pub const SUPPORTED_TEST_FRAMEWORKS: &[&str] =
    &["bun:test", "jest", "mocha", "node:test", "vitest", "@playwright/test"];
pub const SUITE_FUNCTION_NAMES: &[&str] = &["describe", "context", "suite"];
pub const PLAYWRIGHT_TEST_MODIFIERS: &[&str] = &["only", "fail"];

const MOCHA_STYLE_TEST_FRAMEWORKS: &[&str] = &["bun:test", "jest", "mocha", "test", "vitest"];
const COMMON_MOCHA_TEST_MODIFIERS: &[&str] = &["only", "concurrent"];
const JEST_TEST_MODIFIER: &str = "failing";
const VITEST_TEST_MODIFIER: &str = "sequential";
const PLAYWRIGHT_TEST_FQN: &str = "@playwright.test.test";
const NODE_TEST_MODULE_NAME: &str = "node:test";
const NODE_TEST_DEFAULT_BINDING: &str = "test";

const JEST_SKIP_FUNCTIONS: &[&str] = &["test", "it", "describe"];
const MOCHA_SKIP_FUNCTIONS: &[&str] = &["it", "describe", "context", "specify"];

pub fn is_jasmine_skipped_test(node: P<Node>) -> bool {
    sonar::is_identifier(sonar::callee(node), &["xit", "xdescribe", "xcontext"])
}

pub fn is_jest_skipped_test(node: P<Node>) -> bool {
    JEST_SKIP_FUNCTIONS.iter().any(|&name| sonar::is_method_invocation(node, name, "skip", 0))
        || sonar::is_identifier(sonar::callee(node), &["xtest", "xit", "xdescribe"])
}

pub fn is_mocha_skipped_test(node: P<Node>) -> bool {
    MOCHA_SKIP_FUNCTIONS.iter().any(|&name| sonar::is_method_invocation(node, name, "skip", 0))
        || sonar::is_identifier(sonar::callee(node), &["xit", "xdescribe", "xcontext", "xspecify"])
}

#[derive(Clone, Debug)]
pub struct MochaCalleeParts {
    pub base: P<Node>,
    pub modifiers: Vec<String>,
}

pub fn get_mocha_callee_parts(node: Option<P<Node>>) -> Option<MochaCalleeParts> {
    let mut modifiers = Vec::new();
    let mut current = node;
    let mut applied_as_call = false;

    while let Some(curr) = current {
        if is_call_expression(Some(curr)) {
            current = sonar::callee(curr);
            applied_as_call = true;
        } else if is_qualifying_member(Some(curr)) {
            let name = sonar::member_property(curr)?.text().to_owned();
            if name == "each" && !applied_as_call {
                return None;
            }
            modifiers.insert(0, name);
            current = sonar::member_object(curr);
            applied_as_call = false;
        } else {
            break;
        }
    }

    let base = current?;
    if base.kind() == Kind::Identifier { Some(MochaCalleeParts { base, modifiers }) } else { None }
}

pub fn collect_member_chain(node: P<Node>) -> (P<Node>, Vec<String>) {
    let mut qualifiers = Vec::new();
    let mut current = node;
    while is_qualifying_member(Some(current)) {
        if let Some(prop) = sonar::member_property(current) {
            qualifiers.insert(0, prop.text().to_owned());
        }
        let Some(obj) = sonar::member_object(current) else {
            break;
        };
        current = obj;
    }
    (current, qualifiers)
}

fn is_qualifying_member(node: Option<P<Node>>) -> bool {
    let Some(node) = node else {
        return false;
    };
    is_member_expression(Some(node))
        && !sonar::is_computed_member(node)
        && sonar::is_identifier(sonar::member_property(node), &[])
}

pub fn is_mocha_test_construct(
    ctx: &mut RuleContext<'_>,
    node: P<Node>,
    constructs: &[&str],
    allow_parameterized: bool,
) -> bool {
    let Some(callee_parts) = get_mocha_callee_parts(sonar::callee(node)) else {
        return false;
    };
    let Some((construct_name, modifiers)) = get_mocha_construct_and_modifiers(ctx, &callee_parts)
    else {
        return false;
    };
    if !constructs.contains(&construct_name.as_str()) {
        return false;
    }
    !modifiers.iter().any(|modifier| {
        !((allow_parameterized && modifier == "each")
            || is_concrete_mocha_test_modifier(ctx, modifier))
    })
}

fn is_concrete_mocha_test_modifier(ctx: &mut RuleContext<'_>, modifier: &str) -> bool {
    COMMON_MOCHA_TEST_MODIFIERS.contains(&modifier)
        || (modifier == JEST_TEST_MODIFIER && is_test_framework_active(ctx, "jest"))
        || (modifier == VITEST_TEST_MODIFIER && is_test_framework_active(ctx, "vitest"))
}

fn is_test_framework_active(ctx: &mut RuleContext<'_>, framework: &str) -> bool {
    sonar::imports_or_depends_on_module(ctx, &[framework], &[framework])
}

pub fn get_playwright_test_qualifiers(
    ctx: &mut RuleContext<'_>,
    node: P<Node>,
) -> Option<Vec<String>> {
    let (base, qualifiers) = collect_member_chain(node);
    if sonar::get_fully_qualified_name(ctx, base).as_deref() == Some(PLAYWRIGHT_TEST_FQN) {
        Some(qualifiers)
    } else {
        None
    }
}

fn find_import_or_require_definition(
    sm: &sonar::ScopeManager,
    var_id: sonar::VariableId,
) -> Option<sonar::Definition> {
    let var = sm.var(var_id);
    for def in &var.defs {
        if def.def_type == sonar::DefinitionType::ImportBinding
            || is_supported_require_binding(def.node)
        {
            return Some(def.clone());
        }
    }
    None
}

fn get_mocha_base_construct_name(ctx: &mut RuleContext<'_>, identifier: P<Node>) -> Option<String> {
    let scope_id = sonar::get_scope(ctx, identifier);
    let var_id = sonar::get_variable_from_scope(ctx, scope_id, identifier.text());
    let (has_defs, def_opt) = if let Some(vid) = var_id {
        let sm_rc = sonar::get_scope_manager(ctx);
        let sm = sm_rc.borrow();
        let has_defs = !sm.var(vid).defs.is_empty();
        let def_opt = find_import_or_require_definition(&sm, vid);
        (has_defs, def_opt)
    } else {
        (false, None)
    };

    if let Some(definition) = def_opt {
        let fqn = sonar::get_fully_qualified_name(ctx, identifier);
        if let Some(name) = get_mocha_construct_name_from_fqn(fqn.as_deref()) {
            return Some(name);
        }
        if fqn.as_deref() == Some(NODE_TEST_DEFAULT_BINDING)
            && is_node_test_default_binding_definition(&definition)
        {
            return Some("test".to_owned());
        }
        return None;
    }

    if !has_defs {
        return Some(identifier.text().to_owned());
    }
    None
}

fn get_mocha_construct_and_modifiers(
    ctx: &mut RuleContext<'_>,
    callee_parts: &MochaCalleeParts,
) -> Option<(String, Vec<String>)> {
    let construct_name = get_mocha_base_construct_name(ctx, callee_parts.base)?;
    if construct_name == "test"
        && is_node_test_default_binding(ctx, callee_parts.base)
        && !callee_parts.modifiers.is_empty()
    {
        let first = callee_parts.modifiers[0].as_str();
        if TEST_FUNCTION_NAMES.contains(&first) || SUITE_FUNCTION_NAMES.contains(&first) {
            return Some((first.to_owned(), callee_parts.modifiers[1..].to_vec()));
        }
    }
    Some((construct_name, callee_parts.modifiers.clone()))
}

fn is_node_test_default_binding(ctx: &mut RuleContext<'_>, identifier: P<Node>) -> bool {
    let scope_id = sonar::get_scope(ctx, identifier);
    let Some(var_id) = sonar::get_variable_from_scope(ctx, scope_id, identifier.text()) else {
        return false;
    };
    let sm_rc = sonar::get_scope_manager(ctx);
    let sm = sm_rc.borrow();
    find_import_or_require_definition(&sm, var_id)
        .is_some_and(|def| is_node_test_default_binding_definition(&def))
}

fn is_node_test_default_binding_definition(definition: &sonar::Definition) -> bool {
    if definition.def_type == sonar::DefinitionType::ImportBinding {
        return definition.node.kind() == Kind::ImportClause
            && definition.parent.is_some_and(|p| {
                p.kind() == Kind::ImportDeclaration
                    && p.as_import_declaration().module_specifier.kind() == Kind::StringLiteral
                    && p.as_import_declaration().module_specifier.text() == NODE_TEST_MODULE_NAME
            });
    }
    if definition.def_type != sonar::DefinitionType::Variable
        || definition.node.kind() != Kind::VariableDeclaration
    {
        return false;
    }
    let module_name = sonar::init(definition.node).and_then(|init| {
        let require_call = get_require_call(init)?;
        require_call.arguments().first().map(|&a| sonar::unparen(a))
    });
    sonar::is_identifier(definition.node.name(), &[])
        && module_name
            .is_some_and(|m| sonar::is_string_literal(m) && m.text() == NODE_TEST_MODULE_NAME)
}

fn get_mocha_construct_name_from_fqn(fqn: Option<&str>) -> Option<String> {
    let fqn = fqn?;
    let mut parts = fqn.split('.');
    let first = parts.next()?;
    let second = parts.next()?;
    if parts.next().is_some() || !MOCHA_STYLE_TEST_FRAMEWORKS.contains(&first) {
        return None;
    }
    Some(second.to_owned())
}

fn is_supported_require_binding(node: P<Node>) -> bool {
    if node.kind() != Kind::VariableDeclaration {
        return false;
    }
    let Some(init) = sonar::init(node) else {
        return false;
    };
    let Some(require_call) = get_require_call(init) else {
        return false;
    };
    let Some(&first_arg) = require_call.arguments().first() else {
        return false;
    };
    let module_name = sonar::unparen(first_arg);
    sonar::is_string_literal(module_name) && SUPPORTED_TEST_FRAMEWORKS.contains(&module_name.text())
}

fn get_require_call(node: P<Node>) -> Option<P<Node>> {
    if is_require_call(node) {
        return Some(node);
    }
    if is_member_expression(Some(node)) {
        return get_require_call(sonar::member_object(node)?);
    }
    None
}

fn is_require_call(node: P<Node>) -> bool {
    is_call_expression(Some(node)) && sonar::is_identifier(sonar::callee(node), &["require"])
}

// ---- parameterized tests, hasCallback, getStaticTitle (S5976, S8998, S9078) ----

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParameterizedTestFramework {
    Bun,
    Jest,
    Vitest,
}

const PARAMETERIZED_TEST_JEST_IMPORTS: &[&str] = &["jest", "@jest/globals"];
const PARAMETERIZED_TEST_JEST_DEPENDENCIES: &[&str] = &["jest"];
const PARAMETERIZED_TEST_VITEST_MODULES: &[&str] = &["vitest"];
const PARAMETERIZED_TEST_BUN_MODULES: &[&str] = &["bun:test"];

const PARAMETERIZED_TEST_BUN_FQN_PREFIX: &str = "bun:test.";
const PARAMETERIZED_TEST_JEST_GLOBALS_FQN_PREFIX: &str = "@jest.globals.";

const PARAMETERIZED_TEST_COMMON_MODIFIERS: &[&str] = &["only", "concurrent"];
const PARAMETERIZED_TEST_JEST_MODIFIERS: &[&str] = &["failing"];
const PARAMETERIZED_TEST_VITEST_MODIFIERS: &[&str] = &["fails", "sequential"];
const PARAMETERIZED_TEST_NAMES: &[&str] = &["test", "it"];
const PARAMETERIZED_SUITE_NAMES: &[&str] = &["describe", "suite"];
const PARAMETERIZED_BUN_CONSTRUCTS: &[&str] = &["test", "describe"];

#[derive(Clone, Copy, Debug, Default)]
pub struct ParameterizedTestFrameworks {
    pub bun: bool,
    pub jest: bool,
    pub vitest: bool,
}

pub fn get_parameterized_test_frameworks(ctx: &mut RuleContext<'_>) -> ParameterizedTestFrameworks {
    ParameterizedTestFrameworks {
        bun: sonar::imports_or_depends_on_module(
            ctx,
            PARAMETERIZED_TEST_BUN_MODULES,
            PARAMETERIZED_TEST_BUN_MODULES,
        ),
        jest: sonar::imports_or_depends_on_module(
            ctx,
            PARAMETERIZED_TEST_JEST_IMPORTS,
            PARAMETERIZED_TEST_JEST_DEPENDENCIES,
        ),
        vitest: sonar::imports_or_depends_on_module(
            ctx,
            PARAMETERIZED_TEST_VITEST_MODULES,
            PARAMETERIZED_TEST_VITEST_MODULES,
        ),
    }
}

pub fn has_callback(node: P<Node>) -> bool {
    node.arguments().iter().any(|&arg| sonar::is_function_node(sonar::unparen(arg)))
}

pub fn has_supported_parameterized_callback(ctx: &mut RuleContext<'_>, node: P<Node>) -> bool {
    if has_callback(node) {
        return true;
    }
    let arguments = node.arguments();
    if arguments.len() < 2 {
        return false;
    }
    let callback = sonar::unparen(arguments[1]);
    if !sonar::is_identifier(Some(callback), &[]) {
        return false;
    }
    let scope_id = sonar::get_scope(ctx, callback);
    let Some(var_id) = sonar::get_variable_from_scope(ctx, scope_id, callback.text()) else {
        return false;
    };
    let sm_rc = sonar::get_scope_manager(ctx);
    let sm = sm_rc.borrow();
    let variable = sm.var(var_id);
    if variable.defs.len() != 1 {
        return false;
    }
    let definition = &variable.defs[0];
    if definition.def_type == sonar::DefinitionType::FunctionName {
        return !variable.references.iter().any(|&rid| sm.reference(rid).is_write());
    }
    if definition.def_type != sonar::DefinitionType::Variable {
        return false;
    }
    let Some(initializer) = sonar::init(definition.node) else {
        return false;
    };
    sonar::is_function_node(initializer)
        && sonar::unparen_opt(sonar::get_unique_write_reference(&sm, var_id)) == Some(initializer)
}

pub fn is_supported_parameterized_declaration(
    ctx: &mut RuleContext<'_>,
    node: P<Node>,
    active_frameworks: ParameterizedTestFrameworks,
) -> bool {
    let Some(parts) = get_mocha_callee_parts(sonar::callee(node)) else {
        return false;
    };
    if parts.modifiers.last().map(String::as_str) != Some("each") {
        return false;
    }
    let Some(name) = get_parameterized_construct_name(ctx, parts.base) else {
        return false;
    };
    if !PARAMETERIZED_TEST_NAMES.contains(&name.as_str())
        && !PARAMETERIZED_SUITE_NAMES.contains(&name.as_str())
    {
        return false;
    }
    let Some(framework) = get_parameterized_framework(ctx, parts.base, active_frameworks) else {
        return false;
    };
    if (name == "suite" && framework != ParameterizedTestFramework::Vitest)
        || (framework == ParameterizedTestFramework::Bun
            && !PARAMETERIZED_BUN_CONSTRUCTS.contains(&name.as_str()))
    {
        return false;
    }
    let modifiers = &parts.modifiers[..parts.modifiers.len() - 1];
    !modifiers
        .iter()
        .any(|modifier| !is_supported_parameterized_modifier(modifier, &name, framework))
}

fn get_parameterized_construct_name(
    ctx: &mut RuleContext<'_>,
    identifier: P<Node>,
) -> Option<String> {
    if let Some(fqn) = sonar::get_fully_qualified_name(ctx, identifier) {
        for prefix in [
            PARAMETERIZED_TEST_BUN_FQN_PREFIX,
            PARAMETERIZED_TEST_JEST_GLOBALS_FQN_PREFIX,
            "jest.",
            "vitest.",
        ] {
            if let Some(rest) = fqn.strip_prefix(prefix) {
                return Some(rest.to_owned());
            }
        }
    }
    let scope_id = sonar::get_scope(ctx, identifier);
    let var_id = sonar::get_variable_from_scope(ctx, scope_id, identifier.text());
    let has_defs = if let Some(vid) = var_id {
        let sm_rc = sonar::get_scope_manager(ctx);
        let sm = sm_rc.borrow();
        !sm.var(vid).defs.is_empty()
    } else {
        false
    };
    if !has_defs {
        return Some(identifier.text().to_owned());
    }
    None
}

fn get_parameterized_framework(
    ctx: &mut RuleContext<'_>,
    base: P<Node>,
    active_frameworks: ParameterizedTestFrameworks,
) -> Option<ParameterizedTestFramework> {
    if let Some(fqn) = sonar::get_fully_qualified_name(ctx, base) {
        if fqn.starts_with(PARAMETERIZED_TEST_BUN_FQN_PREFIX) {
            return Some(ParameterizedTestFramework::Bun);
        }
        if fqn.starts_with("vitest.") {
            return Some(ParameterizedTestFramework::Vitest);
        }
        if fqn.starts_with("jest.") || fqn.starts_with(PARAMETERIZED_TEST_JEST_GLOBALS_FQN_PREFIX) {
            return Some(ParameterizedTestFramework::Jest);
        }
    }
    if base.text() == "suite" {
        return active_frameworks.vitest.then_some(ParameterizedTestFramework::Vitest);
    }

    let mut active = Vec::new();
    if active_frameworks.bun {
        active.push(ParameterizedTestFramework::Bun);
    }
    if active_frameworks.jest {
        active.push(ParameterizedTestFramework::Jest);
    }
    if active_frameworks.vitest {
        active.push(ParameterizedTestFramework::Vitest);
    }
    if active.len() == 1 { Some(active[0]) } else { None }
}

fn is_supported_parameterized_modifier(
    modifier: &str,
    name: &str,
    framework: ParameterizedTestFramework,
) -> bool {
    if PARAMETERIZED_TEST_COMMON_MODIFIERS.contains(&modifier) {
        return framework != ParameterizedTestFramework::Bun || modifier == "only";
    }
    if !PARAMETERIZED_TEST_NAMES.contains(&name) {
        return framework == ParameterizedTestFramework::Vitest && modifier == "sequential";
    }
    (framework == ParameterizedTestFramework::Jest
        && PARAMETERIZED_TEST_JEST_MODIFIERS.contains(&modifier))
        || (framework == ParameterizedTestFramework::Vitest
            && PARAMETERIZED_TEST_VITEST_MODIFIERS.contains(&modifier))
}

pub fn get_static_title(node: P<Node>) -> Option<String> {
    if sonar::is_string_literal(node) {
        return Some(node.text().to_owned());
    }
    if sonar::is_static_template_literal(node) {
        if let Some(cooked) = sonar::cook_template_literal(node) {
            return Some(cooked);
        }
        let file = tsrs_ast::get_source_file_of_node(node)?;
        let r = trim_node_range(file, node);
        let raw = &file.text()[r.pos as usize..r.end as usize];
        return Some(
            raw.strip_prefix('`').unwrap_or(raw).strip_suffix('`').unwrap_or(raw).to_owned(),
        );
    }
    None
}
