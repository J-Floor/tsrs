//! Port of `internal/sonar/testinglibrary/testing_library.go`.

use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use crate::rule::RuleContext;
use crate::sonar_rules::shared as sonar;

pub const TESTING_LIBRARY_MODULES: &[&str] = &[
    "@testing-library/dom",
    "@testing-library/react",
    "@testing-library/vue",
    "@testing-library/angular",
    "@testing-library/svelte",
];

#[derive(Clone, Copy, Debug, Default)]
pub struct DirectTestingLibraryBindingOptions {
    pub allow_namespace_import: bool,
    pub allow_subpath_import: bool,
}

pub fn is_direct_testing_library_binding(
    ctx: &mut RuleContext<'_>,
    node: P<Node>,
    imported_name: &str,
    options: DirectTestingLibraryBindingOptions,
) -> bool {
    let node = sonar::unparen(node);
    if sonar::is_identifier(Some(node), &[]) {
        return is_direct_named_import(ctx, node, imported_name, options.allow_subpath_import);
    }

    if !options.allow_namespace_import
        || node.kind() != Kind::PropertyAccessExpression
        || sonar::has_chain_expression_parent(node)
    {
        return false;
    }
    let Some(object) = sonar::member_object(node) else {
        return false;
    };
    !sonar::is_computed_member(node)
        && sonar::is_identifier(Some(object), &[])
        && sonar::is_identifier(sonar::member_property(node), &[imported_name])
        && is_direct_namespace_import(ctx, object, options.allow_subpath_import)
}

fn is_direct_named_import(
    ctx: &mut RuleContext<'_>,
    node: P<Node>,
    imported_name: &str,
    allow_subpath_import: bool,
) -> bool {
    let Some(var_id) = sonar::get_variable_from_name(ctx, node.text(), node) else {
        return false;
    };
    let sm_rc = sonar::get_scope_manager(ctx);
    let sm = sm_rc.borrow();
    let variable = sm.var(var_id);
    if variable.defs.len() != 1 {
        return false;
    }
    let definition = &variable.defs[0];
    if definition.def_type != sonar::DefinitionType::ImportBinding {
        return false;
    }
    let def_node = definition.node;
    if def_node.kind() != Kind::ImportSpecifier {
        return false;
    }
    let specifier = def_node.as_import_specifier();
    let imported = specifier.property_name().unwrap_or_else(|| specifier.name());
    sonar::is_identifier(Some(imported), &[imported_name])
        && import_source_is_testing_library(definition.parent, allow_subpath_import)
}

fn is_direct_namespace_import(
    ctx: &mut RuleContext<'_>,
    node: P<Node>,
    allow_subpath_import: bool,
) -> bool {
    let Some(var_id) = sonar::get_variable_from_name(ctx, node.text(), node) else {
        return false;
    };
    let sm_rc = sonar::get_scope_manager(ctx);
    let sm = sm_rc.borrow();
    let variable = sm.var(var_id);
    if variable.defs.len() != 1 {
        return false;
    }
    let definition = &variable.defs[0];
    definition.def_type == sonar::DefinitionType::ImportBinding
        && definition.node.kind() == Kind::NamespaceImport
        && import_source_is_testing_library(definition.parent, allow_subpath_import)
}

fn import_source_is_testing_library(parent: Option<P<Node>>, allow_subpath_import: bool) -> bool {
    let Some(parent) = parent else {
        return false;
    };
    if parent.kind() != Kind::ImportDeclaration {
        return false;
    }
    let source = parent.as_import_declaration().module_specifier;
    sonar::is_string_literal(source)
        && is_testing_library_module(source.text(), allow_subpath_import)
}

fn is_testing_library_module(module_name: &str, allow_subpath_import: bool) -> bool {
    for &module in TESTING_LIBRARY_MODULES {
        if module_name == module
            || (allow_subpath_import
                && module_name.starts_with(module)
                && module_name.as_bytes().get(module.len()) == Some(&b'/'))
        {
            return true;
        }
    }
    false
}

pub fn imports_testing_library(ctx: &mut RuleContext<'_>) -> bool {
    for module_name in sonar::get_current_file_imports(ctx) {
        if is_testing_library_module(&module_name, true) {
            return true;
        }
    }
    false
}
