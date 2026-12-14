//! Port of `J-Floor/tsgolint`'s `internal/rules/solid_no_destructure/solid_no_destructure.go`.
//!
//! Destructuring component props breaks Solid's reactivity, so the props must be
//! read with property accesses. The rule reports a destructured props parameter
//! and, where the rewrite is faithful, fixes it to `props.x` accesses, with
//! `mergeProps`/`splitProps` (or `merge`/`omit`, Solid 2.0) for defaults and rest.

use std::fmt::Write;

use rustc_hash::FxHashSet;
use tsrs_ast::{self as ast, Kind, Node, SourceFile, Symbol};
use tsrs_checker::Checker;
use tsrs_core::P;
use tsrs_core::json::{self, Value};

use super::shared::solid_shared::{self, Edit, SolidVersion};
use crate::protocol::{Diagnostic, Fix, Range, RuleMessage};
use crate::rule::{Listener, Rule, RuleContext};

const NO_DESTRUCTURE_MESSAGE: &str =
    "Destructuring component props breaks Solid's reactivity; use property access instead.";

/// One destructured property: the key it reads, the local name it binds and its default.
#[derive(Clone, Copy)]
struct BindingInfo {
    key: P<Node>,
    local: P<Node>,
    computed: bool,
    init: Option<P<Node>>,
}

pub struct SolidNoDestructure {
    v2: bool,
    stack: Vec<bool>,
}

impl SolidNoDestructure {
    pub fn new(options: &Value) -> Result<Self, String> {
        let obj = match options {
            Value::Null => None,
            Value::Object(map) => Some(map),
            Value::Array(items) => match items.first() {
                None | Some(Value::Null) => None,
                Some(Value::Object(map)) => Some(map),
                Some(_) => return Err("solid-no-destructure: options must be an object".into()),
            },
            _ => return Err("solid-no-destructure: options must be an object".into()),
        };
        let version = SolidVersion::parse(obj.and_then(|map| map.get("solidVersion")))?;
        Ok(Self { v2: version >= SolidVersion(2), stack: Vec::new() })
    }
}

impl Rule for SolidNoDestructure {
    fn initialize(&mut self, _context: &mut RuleContext<'_>) {
        self.stack.clear();
    }

    fn listens_to(&self, listener: Listener) -> bool {
        matches!(
            listener,
            Listener::Enter(
                Kind::JsxElement
                    | Kind::JsxSelfClosingElement
                    | Kind::JsxFragment
                    | Kind::ArrowFunction
                    | Kind::FunctionExpression
                    | Kind::FunctionDeclaration
                    | Kind::MethodDeclaration
                    | Kind::Constructor
                    | Kind::GetAccessor
                    | Kind::SetAccessor
            ) | Listener::Exit(
                Kind::ArrowFunction
                    | Kind::FunctionExpression
                    | Kind::FunctionDeclaration
                    | Kind::MethodDeclaration
                    | Kind::Constructor
                    | Kind::GetAccessor
                    | Kind::SetAccessor
            )
        )
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, context: &mut RuleContext<'_>) {
        match listener {
            Listener::Enter(
                Kind::JsxElement | Kind::JsxSelfClosingElement | Kind::JsxFragment,
            ) => {
                if let Some(has_jsx) = self.stack.last_mut() {
                    *has_jsx = true;
                }
            }
            Listener::Enter(
                Kind::ArrowFunction
                | Kind::FunctionExpression
                | Kind::FunctionDeclaration
                | Kind::MethodDeclaration
                | Kind::Constructor
                | Kind::GetAccessor
                | Kind::SetAccessor,
            ) => {
                self.stack.push(false);
            }
            Listener::Exit(
                Kind::ArrowFunction
                | Kind::FunctionExpression
                | Kind::FunctionDeclaration
                | Kind::MethodDeclaration
                | Kind::Constructor
                | Kind::GetAccessor
                | Kind::SetAccessor,
            ) => {
                let has_jsx = self.stack.pop().unwrap_or(false);
                let params = node.parameters();
                if params.len() != 1 || !has_jsx || !is_component(node) {
                    return;
                }
                let param = params[0].as_parameter_declaration();
                if param.initializer().is_some()
                    || param.dot_dot_dot_token().is_some()
                    || param.name().kind() != Kind::ObjectBindingPattern
                {
                    return;
                }
                let pattern = param.name();
                // The report runs from the pattern to the end of its type annotation, if any.
                let mut text_range = solid_shared::range(context.source_file, pattern);
                if let Some(annotation) = param.type_() {
                    text_range = Range {
                        pos: text_range.pos,
                        end: annotation.end().expect_source("parsed lint node"),
                    };
                }
                let message = RuleMessage {
                    id: "noDestructure".into(),
                    description: NO_DESTRUCTURE_MESSAGE.into(),
                    help: String::new(),
                };
                let mut checker = DestructureChecker {
                    checker: context.checker,
                    file: context.source_file,
                    v2: self.v2,
                };
                if checker.can_fix(node, pattern) {
                    let fixes = if context.options.fix {
                        vec![checker.fix(node, pattern)]
                    } else {
                        Vec::new()
                    };
                    context.report_diagnostic(Diagnostic {
                        range: Some(text_range),
                        message,
                        fixes,
                        ..Default::default()
                    });
                } else {
                    context.report_range(text_range, message);
                }
            }
            _ => {}
        }
    }
}

struct DestructureChecker<'a> {
    checker: &'a mut Checker,
    file: P<SourceFile>,
    v2: bool,
}

impl DestructureChecker<'_> {
    /// The key as the fix writes it: an identifier name, or the source text of the key.
    fn key_text(&self, info: BindingInfo) -> &'static str {
        solid_shared::text(self.file, info.key)
    }

    /// A rewrite is made only when it stays faithful.
    fn can_fix(&mut self, fn_node: P<Node>, pattern: P<Node>) -> bool {
        let mut destructured: FxHashSet<&'static str> = FxHashSet::default();
        for &element in elements(pattern) {
            if is_rest(element) {
                let Some(name) = element.as_binding_element().name() else {
                    return false;
                };
                if name.kind() != Kind::Identifier {
                    return false;
                }
                destructured.insert(name.text());
                continue;
            }
            let Some(info) = info_of(element) else {
                return false;
            };
            destructured.insert(info.local.text());
        }

        // A default that reads another destructured prop overlaps the parameter fix.
        let bindings = self.binding_symbols(pattern);
        let mut conflict = false;
        solid_shared::walk(pattern, &mut |node| {
            if node.kind() == Kind::Identifier
                && !is_binding_name(node)
                && let Some(symbol) = self.symbol_of(node)
                && bindings.contains(&symbol)
            {
                conflict = true;
            }
        });
        if conflict {
            return false;
        }

        // A name the fix introduces must not collide with, or shadow, another.
        for name in ["props", "_props"] {
            if self.declares_or_reads_outside(fn_node, pattern, name, &destructured) {
                return false;
            }
        }
        true
    }

    /// Symbols of a props pattern's bindings.
    fn binding_symbols(&mut self, pattern: P<Node>) -> FxHashSet<P<Symbol>> {
        let mut symbols = FxHashSet::default();
        for &element in elements(pattern) {
            if let Some(name) = element.as_binding_element().name()
                && name.kind() == Kind::Identifier
                && let Some(symbol) = self.symbol_of(name)
            {
                symbols.insert(symbol);
            }
        }
        symbols
    }

    /// Resolves an identifier to its symbol, through shorthand properties too.
    fn symbol_of(&mut self, id: P<Node>) -> Option<P<Symbol>> {
        if let Some(parent) = id.parent()
            && parent.kind() == Kind::ShorthandPropertyAssignment
            && parent.name() == Some(id)
        {
            return self.checker.get_shorthand_assignment_value_symbol(Some(parent));
        }
        self.checker.get_symbol_at_location_exported(id)
    }

    /// Reports whether `name` is declared inside `fn_node`, other than by the destructured
    /// bindings, or read as a value from outside `fn_node`.
    fn declares_or_reads_outside(
        &mut self,
        fn_node: P<Node>,
        pattern: P<Node>,
        name: &str,
        destructured: &FxHashSet<&'static str>,
    ) -> bool {
        let mut found = false;
        solid_shared::walk(fn_node, &mut |node| {
            if found || node.kind() != Kind::Identifier || node.text() != name {
                return;
            }
            if is_binding_name(node) {
                // The destructured binding itself goes away with the fix.
                if destructured.contains(name) && contains(pattern, node) {
                    return;
                }
                found = true;
                return;
            }
            if !is_value_reference(node) {
                return;
            }
            let symbol = self.symbol_of(node);
            if symbol.is_none_or(|sym| !self.declared_within(sym, fn_node)) {
                found = true;
            }
        });
        found
    }

    /// Reports whether one of `symbol`'s declarations lies inside `fn_node`.
    fn declared_within(&self, symbol: P<Symbol>, fn_node: P<Node>) -> bool {
        let fn_pos = fn_node.pos().expect_source("parsed lint node");
        let fn_end = fn_node.end().expect_source("parsed lint node");
        symbol.declarations().iter().any(|&declaration| {
            ast::get_source_file_of_node(declaration) == Some(self.file)
                && declaration.pos().source_offset().is_some_and(|p| p >= fn_pos)
                && declaration.end().source_offset().is_some_and(|e| e <= fn_end)
        })
    }

    /// Rewrites the component: the parameter, the default and rest helpers, and
    /// every read of a destructured name, as one edit set.
    fn fix(&mut self, fn_node: P<Node>, pattern: P<Node>) -> Fix {
        let mut infos = Vec::new();
        let mut rest = None;
        for &element in elements(pattern) {
            if is_rest(element) {
                rest = Some(element);
                continue;
            }
            if let Some(info) = info_of(element) {
                infos.push(info);
            }
        }
        let has_defaults = infos.iter().any(|info| info.init.is_some());

        let (merge_name, split_name) =
            if self.v2 { ("merge", "omit") } else { ("mergeProps", "splitProps") };
        let mut helpers = Vec::new();
        if has_defaults {
            helpers.push(merge_name);
        }
        if rest.is_some() {
            helpers.push(split_name);
        }

        let orig_props = if has_defaults || (rest.is_some() && !self.v2) { "_props" } else { "props" };
        let rest_name = rest
            .and_then(|r| r.as_binding_element().name())
            .filter(|name| name.kind() == Kind::Identifier)
            .map_or("rest", |name| name.text());

        let mut edits = Vec::new();
        let name_range = solid_shared::range(self.file, pattern);
        edits.push(Edit {
            start: name_range.pos,
            end: name_range.end,
            text: orig_props.to_owned(),
        });

        edits.extend(self.import_edits(&helpers));

        let mut defaults = Vec::with_capacity(infos.len());
        for &info in &infos {
            if let Some(init) = info.init {
                let raw_key = self.key_text(info);
                let init_text = solid_shared::text(self.file, init);
                if info.computed {
                    defaults.push(format!("[{raw_key}]: {init_text}"));
                } else {
                    defaults.push(format!("{raw_key}: {init_text}"));
                }
            }
        }

        let mut keys = Vec::with_capacity(infos.len());
        for &info in &infos {
            if info.key.kind() == Kind::Identifier {
                keys.push(json::marshal_string(info.key.text()));
            } else {
                keys.push(self.key_text(info).to_owned());
            }
        }
        let split_array = format!("[{}]", keys.join(", "));

        let mut line = String::new();
        if self.v2 {
            if has_defaults {
                writeln!(
                    line,
                    "  const props = merge({{ {} }}, {orig_props});",
                    defaults.join(", ")
                )
                .unwrap();
            }
            if rest.is_some() {
                if keys.is_empty() {
                    writeln!(line, "  const {rest_name} = omit(props);").unwrap();
                } else {
                    writeln!(line, "  const {rest_name} = omit(props, {});", keys.join(", "))
                        .unwrap();
                }
            }
        } else if has_defaults && rest.is_some() {
            writeln!(
                line,
                "  const [props, {rest_name}] = splitProps(mergeProps({{ {} }}, {orig_props}), {split_array});",
                defaults.join(", ")
            )
            .unwrap();
        } else if has_defaults {
            writeln!(
                line,
                "  const props = mergeProps({{ {} }}, {orig_props});",
                defaults.join(", ")
            )
            .unwrap();
        } else if rest.is_some() {
            writeln!(line, "  const [props, {rest_name}] = splitProps({orig_props}, {split_array});")
                .unwrap();
        }

        if !line.is_empty() {
            edits.extend(self.helper_line_edits(fn_node, &line));
        }

        for info in infos {
            edits.extend(self.read_edits(fn_node, info));
        }
        solid_shared::merge_edits(self.file, edits)
    }

    /// Puts the helper line before the function's first statement,
    /// or turns an expression body into a block around it.
    fn helper_line_edits(&self, fn_node: P<Node>, line: &str) -> Vec<Edit> {
        let Some(body) = fn_node.body() else {
            return Vec::new();
        };
        if body.kind() == Kind::Block {
            let Some(&first) = body.as_block().statements.nodes().first() else {
                return Vec::new();
            };
            let start = solid_shared::range(self.file, first).pos;
            return vec![Edit { start, end: start, text: line.to_owned() }];
        }
        let mut edits = Vec::new();
        let inner = if body.kind() == Kind::ParenthesizedExpression {
            // The arrow's own parentheses go; the block returns the expression in parentheses.
            let body_range = solid_shared::range(self.file, body);
            edits.push(Edit {
                start: body_range.pos,
                end: body_range.pos + 1,
                text: String::new(),
            });
            edits.push(Edit {
                start: body_range.end - 1,
                end: body_range.end,
                text: String::new(),
            });
            body.as_parenthesized_expression().expression()
        } else {
            body
        };
        let inner_range = solid_shared::range(self.file, inner);
        edits.push(Edit {
            start: inner_range.pos,
            end: inner_range.pos,
            text: format!("{{\n{line}  return ("),
        });
        edits.push(Edit {
            start: inner_range.end,
            end: inner_range.end,
            text: ");\n}".to_owned(),
        });
        edits
    }

    /// Rewrites each read of a destructured binding to its props access.
    fn read_edits(&mut self, fn_node: P<Node>, info: BindingInfo) -> Vec<Edit> {
        let access = if info.key.kind() == Kind::Identifier && !info.computed {
            format!(".{}", info.key.text())
        } else {
            format!("[{}]", self.key_text(info))
        };
        let Some(symbol) = self.symbol_of(info.local) else {
            return Vec::new();
        };
        let Some(body) = fn_node.body() else {
            return Vec::new();
        };
        let mut edits = Vec::new();
        solid_shared::walk(body, &mut |node| {
            if node.kind() != Kind::Identifier
                || is_binding_name(node)
                || !is_value_reference(node)
                || is_write(node)
            {
                return;
            }
            if self.symbol_of(node) != Some(symbol) {
                return;
            }
            let r = solid_shared::range(self.file, node);
            edits.push(Edit { start: r.pos, end: r.end, text: format!("props{access}") });
        });
        edits
    }

    /// Adds the missing Solid helpers to the `"solid-js"` import, or adds
    /// the import, as `eslint-plugin-solid` does.
    fn import_edits(&self, helpers: &[&str]) -> Vec<Edit> {
        if helpers.is_empty() {
            return Vec::new();
        }
        let program = self.file.statements.nodes();
        let mut solid_import = None;
        let mut last_import = None;
        for &statement in program {
            if statement.kind() != Kind::ImportDeclaration {
                continue;
            }
            last_import = Some(statement);
            let decl = statement.as_import_declaration();
            if solid_import.is_none()
                && module_name(decl.module_specifier) == "solid-js"
                && !is_type_only_import(decl)
                && !has_namespace_import(decl)
            {
                solid_import = Some(statement);
            }
        }

        let mut imported: FxHashSet<&'static str> = FxHashSet::default();
        let mut named: &[P<Node>] = &[];
        let mut first_specifier = None;
        if let Some(solid) = solid_import {
            if let Some(clause) = solid.as_import_declaration().import_clause {
                let ic = clause.as_import_clause();
                if let Some(bindings) = ic.named_bindings()
                    && bindings.kind() == Kind::NamedImports
                {
                    named = bindings.as_named_imports().elements.nodes();
                }
                if let Some(name) = ic.name() {
                    first_specifier = Some(name);
                }
            }
            for &specifier in named {
                imported.insert(imported_name(specifier));
            }
        }

        let missing: Vec<&str> =
            helpers.iter().copied().filter(|helper| !imported.contains(helper)).collect();
        if missing.is_empty() {
            return Vec::new();
        }
        let joined = missing.join(", ");
        if solid_import.is_some()
            && let Some(&last_named) = named.last()
        {
            let end = solid_shared::range(self.file, last_named).end;
            return vec![Edit { start: end, end, text: format!(", {joined}") }];
        }
        if solid_import.is_some()
            && let Some(first) = first_specifier
        {
            let end = solid_shared::range(self.file, first).end;
            return vec![Edit { start: end, end, text: format!(", {{ {joined} }}") }];
        }
        if let Some(last) = last_import {
            let end = last.end().expect_source("parsed lint node");
            return vec![Edit { start: end, end, text: format!("\n{}", import_line(&joined)) }];
        }
        let start = program.first().map_or(0, |&first| solid_shared::range(self.file, first).pos);
        vec![Edit { start, end: start, text: format!("{}\n", import_line(&joined)) }]
    }
}

fn starts_with_ascii_lower(name: &str) -> bool {
    name.as_bytes().first().is_some_and(u8::is_ascii_lowercase)
}

fn starts_with_ascii_upper(name: &str) -> bool {
    name.as_bytes().first().is_some_and(u8::is_ascii_uppercase)
}

/// Component test from `eslint-plugin-solid`: a `PascalCase` or anonymous function,
/// not a render prop, and not a callback of a lowercase callee.
fn is_component(fn_node: P<Node>) -> bool {
    if solid_shared::function_name(fn_node).is_some_and(starts_with_ascii_lower) {
        return false;
    }
    let Some(parent) = solid_shared::es_parent(fn_node) else {
        return true;
    };
    if parent.kind() == Kind::JsxExpression {
        return false;
    }
    if parent.kind() == Kind::CallExpression && argument_of(parent, fn_node) {
        let callee = solid_shared::unparen(parent.as_call_expression().expression);
        return callee.kind() == Kind::Identifier && starts_with_ascii_upper(callee.text());
    }
    true
}

/// Reports whether `node` is an argument of `call`, parentheses removed.
fn argument_of(call: P<Node>, node: P<Node>) -> bool {
    call.as_call_expression()
        .arguments
        .nodes()
        .iter()
        .any(|&arg| solid_shared::unparen(arg) == node)
}

fn elements(pattern: P<Node>) -> &'static [P<Node>] {
    pattern.as_binding_pattern().elements.nodes()
}

fn is_rest(element: P<Node>) -> bool {
    element.as_binding_element().dot_dot_dot_token().is_some()
}

/// The key, binding and default of one property, or `None` when the binding is a nested pattern.
fn info_of(element: P<Node>) -> Option<BindingInfo> {
    let binding = element.as_binding_element();
    let local = binding.name()?;
    if local.kind() != Kind::Identifier {
        return None;
    }
    let mut info =
        BindingInfo { key: local, local, computed: false, init: binding.initializer() };
    if let Some(key) = binding.property_name() {
        if key.kind() == Kind::ComputedPropertyName {
            info.key = key.as_computed_property_name().expression;
            info.computed = true;
        } else {
            info.key = key;
        }
    }
    Some(info)
}

/// The identifier declares a variable, parameter or import, as opposed to reading one or naming a
/// property.
fn is_binding_name(id: P<Node>) -> bool {
    let Some(parent) = id.parent() else {
        return false;
    };
    if parent.name() != Some(id) {
        return false;
    }
    matches!(
        parent.kind(),
        Kind::VariableDeclaration
            | Kind::Parameter
            | Kind::BindingElement
            | Kind::FunctionDeclaration
            | Kind::FunctionExpression
            | Kind::ClassDeclaration
            | Kind::ClassExpression
            | Kind::ImportClause
            | Kind::ImportSpecifier
            | Kind::NamespaceImport
            | Kind::ImportEqualsDeclaration
            | Kind::EnumDeclaration
    )
}

/// An identifier that refers to a value, rather than naming a property or a JSX attribute.
fn is_value_reference(id: P<Node>) -> bool {
    let Some(parent) = id.parent() else {
        return false;
    };
    match parent.kind() {
        Kind::PropertyAccessExpression => return parent.name() != Some(id),
        Kind::JsxAttribute | Kind::QualifiedName => return false,
        _ => {}
    }
    !is_binding_name(id) && !ast::is_declaration_name(id)
        || parent.kind() == Kind::ShorthandPropertyAssignment
}

/// Reports whether `node` lies within the subtree of `root`.
fn contains(root: P<Node>, node: P<Node>) -> bool {
    node.pos().expect_source("parsed lint node") >= root.pos().expect_source("parsed lint node")
        && node.end().expect_source("parsed lint node")
            <= root.end().expect_source("parsed lint node")
}

/// An identifier that is assigned to, which a read-only rewrite leaves alone.
fn is_write(id: P<Node>) -> bool {
    let Some(parent) = solid_shared::es_parent(id) else {
        return false;
    };
    match parent.kind() {
        Kind::BinaryExpression => {
            let binary = parent.as_binary_expression();
            solid_shared::unparen(binary.left) == id
                && ast::is_assignment_operator(binary.operator_token.kind())
        }
        Kind::PrefixUnaryExpression => matches!(
            parent.as_prefix_unary_expression().operator,
            Kind::PlusPlusToken | Kind::MinusMinusToken
        ),
        Kind::PostfixUnaryExpression => matches!(
            parent.as_postfix_unary_expression().operator,
            Kind::PlusPlusToken | Kind::MinusMinusToken
        ),
        _ => false,
    }
}

fn import_line(joined: &str) -> String {
    format!("import {{ {joined} }} from \"solid-js\";")
}

fn module_name(specifier: P<Node>) -> &'static str {
    if specifier.kind() == Kind::StringLiteral { specifier.text() } else { "" }
}

fn is_type_only_import(decl: &ast::ImportDeclaration) -> bool {
    decl.import_clause.is_some_and(|clause| clause.is_type_only())
}

fn has_namespace_import(decl: &ast::ImportDeclaration) -> bool {
    decl.import_clause
        .and_then(|clause| clause.as_import_clause().named_bindings())
        .is_some_and(|bindings| bindings.kind() == Kind::NamespaceImport)
}

fn imported_name(specifier: P<Node>) -> &'static str {
    let spec = specifier.as_import_specifier();
    spec.property_name().unwrap_or_else(|| spec.name()).text()
}
