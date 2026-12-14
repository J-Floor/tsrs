//! Module and FQN helpers ported from `internal/sonar/module.go`.

use std::collections::BTreeSet;
use std::rc::Rc;

use rustc_hash::FxHashSet;
use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use crate::rule::RuleContext;

use super::ast::{
    get_unique_write_reference, get_variable_from_scope, is_identifier, is_literal,
    is_string_literal, is_type_only_import, unwrap_typescript_expression,
};
use super::cache::get_or_init_imports;
use super::dependencies::get_dependencies_sanitize_paths;
use super::estree::{
    callee, init, is_member_expression, member_object, member_property, unparen,
};
use super::scope::{
    Definition, DefinitionType, ScopeId, VariableId, get_scope, get_scope_manager,
};

/// Module names imported by the file, sorted and deduplicated (`getCurrentFileImports`).
pub fn get_current_file_imports(ctx: &mut RuleContext<'_>) -> Vec<String> {
    let imports = get_current_file_imports_set(ctx);
    let mut names: Vec<String> = imports.iter().cloned().collect();
    names.sort_unstable();
    names
}

fn get_current_file_imports_set(ctx: &mut RuleContext<'_>) -> Rc<FxHashSet<String>> {
    get_or_init_imports(ctx, compute_current_file_imports)
}

fn compute_current_file_imports(ctx: &mut RuleContext<'_>) -> FxHashSet<String> {
    let mut imports = FxHashSet::default();
    collect_static_imports(ctx, &mut imports);
    collect_scoped_variable_imports(ctx, &mut imports);
    imports
}

fn collect_static_imports(ctx: &RuleContext<'_>, imports: &mut FxHashSet<String>) {
    for &node in ctx.source_file.statements().nodes() {
        if node.kind() == Kind::ImportDeclaration {
            let source = node.as_import_declaration().module_specifier;
            if is_string_literal(source) {
                imports.insert(source.text().to_owned());
            }
        }
    }
}

fn collect_scoped_variable_imports(ctx: &mut RuleContext<'_>, imports: &mut FxHashSet<String>) {
    let sm_rc = get_scope_manager(ctx);
    let sm = sm_rc.borrow();
    for scope in &sm.scopes {
        for &var_id in &scope.variables {
            let var = sm.var(var_id);
            for def in &var.defs {
                let Some(init_node) = init(def.node) else {
                    continue;
                };
                if def.def_type != DefinitionType::Variable {
                    continue;
                }
                let name = get_require_module_name(init_node)
                    .or_else(|| get_dynamic_import_module_name(init_node));
                if let Some(n) = name {
                    imports.insert(n);
                }
            }
        }
    }
}

fn get_require_module_name(node: P<Node>) -> Option<String> {
    let require_call = get_require_call(unwrap_typescript_expression(node))?;
    let module_name = unparen(require_call.arguments()[0]);
    is_string_literal(module_name).then(|| module_name.text().to_owned())
}

fn get_require_call(node: P<Node>) -> Option<P<Node>> {
    if is_require(node) {
        return Some(node);
    }
    if is_member_expression(node)
        && let Some(obj) = member_object(node)
        && is_require(obj)
    {
        return Some(obj);
    }
    None
}

fn get_dynamic_import_module_name(node: P<Node>) -> Option<String> {
    let dyn_import = get_dynamic_import_expression(node)?;
    let args = dyn_import.arguments();
    if args.is_empty() {
        return None;
    }
    let module_name = unparen(args[0]);
    is_string_literal(module_name).then(|| module_name.text().to_owned())
}

fn is_import_expression(node: P<Node>) -> bool {
    node.kind() == Kind::CallExpression
        && node.expression().is_some_and(|e| e.kind() == Kind::ImportKeyword)
}

fn get_dynamic_import_expression(node: P<Node>) -> Option<P<Node>> {
    let node = unparen(node);
    if is_import_expression(node) {
        return Some(node);
    }
    if node.kind() == Kind::AwaitExpression
        && let Some(expr) = node.expression().map(unparen)
        && is_import_expression(expr)
    {
        return Some(expr);
    }
    None
}

/// Reports whether the file imports any of `module_names`.
pub fn imports_module(ctx: &mut RuleContext<'_>, module_names: &[&str]) -> bool {
    if module_names.is_empty() {
        return false;
    }
    let imports = get_current_file_imports_set(ctx);
    module_names.iter().any(|&name| imports.contains(name))
}

/// Reports whether the file imports any of `imports` or depends on any of `dependencies`.
pub fn imports_or_depends_on_module(
    ctx: &mut RuleContext<'_>,
    imports: &[&str],
    dependencies: &[&str],
) -> bool {
    if imports_module(ctx, imports) {
        return true;
    }
    let sanitized_deps = get_dependencies_sanitize_paths(ctx);
    dependencies.iter().any(|&dep| sanitized_deps.has(dep))
}

/// `isRequire(node)`: `require(x)` with exactly one argument.
pub fn is_require(node: P<Node>) -> bool {
    node.kind() == Kind::CallExpression
        && is_identifier(callee(node), &["require"])
        && node.arguments().len() == 1
}

fn get_module_name_from_require(node: P<Node>) -> Option<P<Node>> {
    if is_require(node) {
        let module_name = unparen(node.arguments()[0]);
        if is_literal(module_name) {
            return Some(module_name);
        }
    }
    None
}

/// Resolves the fully qualified name of `node` through imports/requires, stripping `node:` prefix.
pub fn get_fully_qualified_name(ctx: &mut RuleContext<'_>, node: P<Node>) -> Option<String> {
    let mut fqn = Vec::new();
    let mut visited_vars = Vec::new();
    let raw = get_fully_qualified_name_raw(ctx, node, &mut fqn, None, &mut visited_vars)?;
    Some(remove_node_prefix_if_exists(&raw).to_owned())
}

fn unshift(fqn: &mut Vec<String>, values: impl IntoIterator<Item = String>) {
    let mut prefix: Vec<String> = values.into_iter().collect();
    prefix.append(fqn);
    *fqn = prefix;
}

fn get_fully_qualified_name_raw(
    ctx: &mut RuleContext<'_>,
    node: P<Node>,
    fqn: &mut Vec<String>,
    scope: Option<ScopeId>,
    visited_vars: &mut Vec<VariableId>,
) -> Option<String> {
    let node = unparen(node);
    let node_to_check = reduce_to_identifier(node, fqn);

    if !is_identifier(Some(node_to_check), &[]) {
        if node.kind() == Kind::CallExpression
            && let Some(c) = callee(node)
        {
            let mut qualifiers = Vec::new();
            let maybe_require = reduce_to(Kind::CallExpression, c, &mut qualifiers);
            if let Some(module) = get_module_name_from_require(maybe_require)
                && is_string_literal(module)
            {
                unshift(&mut qualifiers, [module.text().to_owned()]);
                return Some(qualifiers.join("."));
            }
        }
        return None;
    }

    let scope_id = scope.unwrap_or_else(|| get_scope(ctx, node));
    let var_id = get_variable_from_scope(ctx, scope_id, node_to_check.text())?;

    let sm_rc = get_scope_manager(ctx);
    let (def_count, writeable, var_scope, matched_def, unique_write) = {
        let sm = sm_rc.borrow();
        let var = sm.var(var_id);
        let def = var
            .defs
            .iter()
            .find(|d| {
                matches!(d.def_type, DefinitionType::ImportBinding | DefinitionType::Variable)
            })
            .cloned();
        let unique_write = get_unique_write_reference(&sm, var_id);
        (var.defs.len(), var.writeable, var.scope, def, unique_write)
    };

    if def_count > 1 {
        return None;
    }

    // built-in variable or cycle
    if writeable == Some(false) || visited_vars.contains(&var_id) {
        unshift(fqn, [node_to_check.text().to_owned()]);
        return Some(fqn.join("."));
    }

    let definition = matched_def?;

    if let Some(from_import) =
        check_fqn_from_import(ctx, var_id, var_scope, &definition, fqn, visited_vars)
    {
        return Some(from_import);
    }

    if let Some(from_require) =
        check_fqn_from_require(ctx, var_id, var_scope, &definition, unique_write, fqn, visited_vars)
    {
        return Some(from_require);
    }

    None
}

fn check_fqn_from_import(
    ctx: &mut RuleContext<'_>,
    var_id: VariableId,
    var_scope: ScopeId,
    definition: &Definition,
    fqn: &mut Vec<String>,
    visited_vars: &mut Vec<VariableId>,
) -> Option<String> {
    if definition.def_type != DefinitionType::ImportBinding {
        return None;
    }
    let specifier = definition.node;
    let import_decl = definition.parent;
    if is_type_only_import_binding(specifier, import_decl) {
        return None;
    }
    add_import_specifier_qualifier(specifier, fqn);
    if let Some(decl) = import_decl
        && decl.kind() == Kind::ImportDeclaration
    {
        let source = decl.as_import_declaration().module_specifier;
        if is_string_literal(source) {
            unshift(fqn, source.text().split('/').map(str::to_owned));
            return Some(fqn.join("."));
        }
    }
    check_fqn_from_ts_import_equals(ctx, var_id, var_scope, import_decl, fqn, visited_vars)
}

fn add_import_specifier_qualifier(specifier: P<Node>, fqn: &mut Vec<String>) {
    if specifier.kind() != Kind::ImportSpecifier {
        return;
    }
    if let Some(imported) = specifier.property_name_or_name()
        && imported.kind() == Kind::Identifier
        && imported.text() != "default"
    {
        unshift(fqn, [imported.text().to_owned()]);
    }
}

fn check_fqn_from_ts_import_equals(
    ctx: &mut RuleContext<'_>,
    var_id: VariableId,
    var_scope: ScopeId,
    import_decl: Option<P<Node>>,
    fqn: &mut Vec<String>,
    visited_vars: &mut Vec<VariableId>,
) -> Option<String> {
    let decl = import_decl?;
    if decl.kind() != Kind::ImportEqualsDeclaration {
        return None;
    }
    let imported_module = decl.as_import_equals_declaration().module_reference;
    if imported_module.kind() == Kind::ExternalModuleReference {
        let expression = unparen(imported_module.as_external_module_reference().expression());
        if is_string_literal(expression) {
            unshift(fqn, expression.text().split('/').map(str::to_owned));
            return Some(fqn.join("."));
        }
    }
    if imported_module.kind() == Kind::QualifiedName {
        visited_vars.push(var_id);
        return get_fully_qualified_name_raw(
            ctx,
            imported_module,
            fqn,
            Some(var_scope),
            visited_vars,
        );
    }
    None
}

fn is_type_only_import_binding(specifier: P<Node>, import_decl: Option<P<Node>>) -> bool {
    import_decl.is_some_and(|d| d.kind() == Kind::ImportDeclaration && is_type_only_import(d))
        || (specifier.kind() == Kind::ImportSpecifier && specifier.is_type_only())
        || import_decl
            .is_some_and(|d| d.kind() == Kind::ImportEqualsDeclaration && d.is_type_only())
}

fn check_fqn_from_require(
    ctx: &mut RuleContext<'_>,
    var_id: VariableId,
    var_scope: ScopeId,
    definition: &Definition,
    unique_write: Option<P<Node>>,
    fqn: &mut Vec<String>,
    visited_vars: &mut Vec<VariableId>,
) -> Option<String> {
    let value = unique_write?;
    if definition.def_type != DefinitionType::Variable {
        return None;
    }
    if let Some(id) = definition.node.name()
        && id.kind() == Kind::ObjectBindingPattern
    {
        for &property in id.as_binding_pattern().elements.nodes() {
            let element = property.as_binding_element();
            if element.dot_dot_dot_token().is_none()
                && element.initializer().is_none()
                && property.name() == Some(definition.name)
            {
                unshift(fqn, [binding_property_key_name(property).to_owned()]);
            }
        }
    }
    let node_to_check =
        reduce_to(Kind::CallExpression, unwrap_typescript_expression(value), fqn);
    if let Some(module) = get_module_name_from_require(node_to_check)
        && is_string_literal(module)
    {
        unshift(fqn, module.text().split('/').map(str::to_owned));
        return Some(fqn.join("."));
    }
    visited_vars.push(var_id);
    get_fully_qualified_name_raw(ctx, node_to_check, fqn, Some(var_scope), visited_vars)
}

fn binding_property_key_name(element: P<Node>) -> &'static str {
    let Some(mut key) = element.property_name().or_else(|| element.name()) else {
        return "";
    };
    if key.kind() == Kind::ComputedPropertyName {
        key = unparen(key.as_computed_property_name().expression);
    }
    if key.kind() == Kind::Identifier { key.text() } else { "" }
}

/// Strips a leading `"node:"` prefix if present (`removeNodePrefixIfExists`).
pub fn remove_node_prefix_if_exists(fqn: &str) -> &str {
    fqn.strip_prefix("node:").unwrap_or(fqn)
}

fn reduce_to_identifier(node: P<Node>, fqn: &mut Vec<String>) -> P<Node> {
    reduce_to(Kind::Identifier, node, fqn)
}

fn reduce_to(kind: Kind, mut node_to_check: P<Node>, fqn: &mut Vec<String>) -> P<Node> {
    while node_to_check.kind() != kind {
        if is_member_expression(node_to_check) {
            if let Some(next) = reduce_member_expression(node_to_check, fqn) {
                node_to_check = next;
            } else {
                break;
            }
        } else if node_to_check.kind() == Kind::CallExpression
            && get_module_name_from_require(node_to_check).is_none()
        {
            if let Some(next) = callee(node_to_check) {
                node_to_check = next;
            } else {
                break;
            }
        } else if node_to_check.kind() == Kind::TaggedTemplateExpression {
            node_to_check = unparen(node_to_check.as_tagged_template_expression().tag);
        } else if node_to_check.kind() == Kind::NewExpression {
            if let Some(next) = callee(node_to_check) {
                node_to_check = next;
            } else {
                break;
            }
        } else if node_to_check.kind() == Kind::NonNullExpression {
            if let Some(expr) = node_to_check.expression() {
                node_to_check = unparen(expr);
            } else {
                break;
            }
        } else if node_to_check.kind() == Kind::QualifiedName {
            let qualified = node_to_check.as_qualified_name();
            unshift(fqn, [qualified.right.text().to_owned()]);
            node_to_check = qualified.left;
        } else if node_to_check.kind() == Kind::ParenthesizedExpression {
            node_to_check = unparen(node_to_check);
        } else {
            break;
        }
    }
    node_to_check
}

fn reduce_member_expression(node: P<Node>, fqn: &mut Vec<String>) -> Option<P<Node>> {
    if let Some(property) = member_property(node)
        && (is_string_literal(property) || is_identifier(Some(property), &[]))
    {
        unshift(fqn, [property.text().to_owned()]);
    }
    member_object(node)
}

/// All literal module references of the file, sorted and deduplicated (`getCurrentFileModuleReferences`).
pub fn get_current_file_module_references(ctx: &mut RuleContext<'_>) -> Vec<String> {
    let mut references = BTreeSet::new();
    let mut pending = vec![ctx.source_file.as_node()];
    while let Some(node) = pending.pop() {
        if let Some(module_name) = get_referenced_module_name(ctx, node) {
            references.insert(module_name);
        }
        node.for_each_child(&mut |child| {
            pending.push(child);
            false
        });
    }
    references.into_iter().collect()
}

fn get_referenced_module_name(ctx: &mut RuleContext<'_>, node: P<Node>) -> Option<String> {
    match node.kind() {
        Kind::ImportDeclaration => {
            let source = node.as_import_declaration().module_specifier;
            if is_string_literal(source) {
                return Some(source.text().to_owned());
            }
        }
        Kind::ExportDeclaration => {
            if let Some(source) = node.as_export_declaration().module_specifier
                && is_string_literal(source)
            {
                return Some(source.text().to_owned());
            }
        }
        Kind::ImportEqualsDeclaration => {
            let module_ref = node.as_import_equals_declaration().module_reference;
            if module_ref.kind() == Kind::ExternalModuleReference {
                let expr = unparen(module_ref.as_external_module_reference().expression());
                if is_string_literal(expr) {
                    return Some(expr.text().to_owned());
                }
            }
        }
        Kind::ImportType => {
            let arg = node.as_import_type_node().argument;
            if arg.kind() == Kind::LiteralType {
                let lit = arg.as_literal_type_node().literal;
                if is_string_literal(lit) {
                    return Some(lit.text().to_owned());
                }
            }
        }
        _ => {}
    }
    if let Some(name) = get_unshadowed_require_module_name(ctx, node) {
        return Some(name);
    }
    get_dynamic_import_module_name(node)
}

fn get_unshadowed_require_module_name(ctx: &mut RuleContext<'_>, node: P<Node>) -> Option<String> {
    let require_call = get_require_call(node)?;
    if is_global_shadowed(ctx, require_call, "require") {
        return None;
    }
    let module_name = unparen(require_call.arguments()[0]);
    is_string_literal(module_name).then(|| module_name.text().to_owned())
}

fn is_global_shadowed(ctx: &mut RuleContext<'_>, node: P<Node>, name: &str) -> bool {
    let scope_id = get_scope(ctx, node);
    let Some(var_id) = get_variable_from_scope(ctx, scope_id, name) else {
        return false;
    };
    let sm_rc = get_scope_manager(ctx);
    let sm = sm_rc.borrow();
    !sm.var(var_id).defs.is_empty()
}
