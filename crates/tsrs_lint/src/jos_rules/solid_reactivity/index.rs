//! Symbol and reference index for the `solid-reactivity` rule.
//!
//! Port of `J-Floor/tsgolint`'s `internal/rules/solid_reactivity/index.go`.
//! `ESLint`'s scope manager gives each variable its references; here the checker's
//! symbols do, and one pass over the file collects them. Declaration names are
//! not references (`ESLint`'s init references are always filtered out by the rule),
//! JSX tag names are not references (`ESLint`'s `JSXIdentifier` never reaches the
//! `Identifier` branches), and names in type positions are not references.

use std::sync::LazyLock;
use std::sync::atomic::{AtomicBool, Ordering};

use regex::Regex;
use rustc_hash::FxHashMap;
use tsrs_ast::{self as ast, Kind, Node, SourceFile, Symbol};
use tsrs_checker::Checker;
use tsrs_core::{P, TextPos};

use super::esview::{es_parent, unary_operator, unparen, unparen_opt};
use crate::jos_rules::shared::solid_shared;

/// One read or write of a variable.
#[derive(Clone, Copy)]
pub(super) struct Reference {
    pub identifier: P<Node>,
    pub write: bool,
    pub read: bool,
}

impl Reference {
    pub(super) fn is_read_only(self) -> bool {
        self.read && !self.write
    }
}

/// The upstream test harness switch: a name with no import before the use
/// matches as if it came from `solid-js`, unless an import of that name from
/// another module came before it. Only the tests set it.
static BARE_NAMES: AtomicBool = AtomicBool::new(false);

/// Enables or disables the upstream test-harness switch matching bare Solid
/// primitive names without an import. Intended only for tests.
pub fn set_bare_names_for_testing(enabled: bool) {
    BARE_NAMES.store(enabled, Ordering::Relaxed);
}

struct ImportBinding {
    pos: TextPos,
    local: &'static str,
    solid: bool,
}

/// `trackImports` from `eslint-plugin-solid`. `ESLint` sees only the imports that
/// come before the node being checked, so each imported name keeps all its
/// bindings in source order, and a lookup takes the last one before the node.
struct ImportTracker {
    imports: FxHashMap<&'static str, Vec<ImportBinding>>,
}

const DEFAULT_SOURCE_PATTERN: &str =
    r"^(?:solid-js(?:/?|\b)|@solidjs/signals(?:/?|\b)|@solidjs/web(?:/?|\b))";

static DEFAULT_SOURCE_REGEX: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(DEFAULT_SOURCE_PATTERN).expect("valid default source regex"));

enum SourceMatcher {
    Default,
    Custom(Regex),
}

impl SourceMatcher {
    fn new(module_sources: &[String]) -> Self {
        if module_sources.is_empty() {
            return Self::Default;
        }
        let mut pattern = String::from(DEFAULT_SOURCE_PATTERN);
        pattern.push_str("|^(?:");
        for (i, source) in module_sources.iter().enumerate() {
            if i > 0 {
                pattern.push('|');
            }
            pattern.push_str(&regex::escape(source));
        }
        pattern.push_str(")$");
        Self::Custom(Regex::new(&pattern).expect("valid solid source regex"))
    }

    fn is_match(&self, specifier: &str) -> bool {
        match self {
            Self::Default => DEFAULT_SOURCE_REGEX.is_match(specifier),
            Self::Custom(re) => re.is_match(specifier),
        }
    }
}

/// Per-file symbol and reference data.
pub(super) struct Index {
    file: P<SourceFile>,
    refs: FxHashMap<P<Symbol>, Vec<Reference>>,
    imports: ImportTracker,
}

impl Index {
    /// Builds the index for `file` and reads its imports.
    pub(super) fn new(
        file: P<SourceFile>,
        checker: &mut Checker,
        module_sources: &[String],
    ) -> Self {
        let mut idx = Self {
            file,
            refs: FxHashMap::default(),
            imports: ImportTracker { imports: FxHashMap::default() },
        };
        let from_module = SourceMatcher::new(module_sources);
        for &statement in file.statements().nodes() {
            if statement.kind() != Kind::ImportDeclaration {
                continue;
            }
            let decl = statement.as_import_declaration();
            if !matches!(
                decl.module_specifier.kind(),
                Kind::StringLiteral | Kind::NoSubstitutionTemplateLiteral
            ) {
                continue;
            }
            let matches = from_module.is_match(decl.module_specifier.text());
            let Some(clause) = decl.import_clause else {
                continue;
            };
            let Some(bindings) = clause.as_import_clause().named_bindings else {
                continue;
            };
            if bindings.kind() != Kind::NamedImports {
                continue;
            }
            for &element in bindings.as_named_imports().elements.nodes() {
                let spec = element.as_import_specifier();
                let local = spec.name().text();
                let imported = spec.property_name().map_or(local, |prop| prop.text());
                idx.imports.imports.entry(imported).or_default().push(ImportBinding {
                    pos: statement.pos(),
                    local,
                    solid: matches,
                });
            }
        }
        idx.collect(checker, file.as_node());
        idx
    }

    /// The binding of `name` that `ESLint` would have seen when it checks `at`:
    /// the last Solid import of `name` before it. `found` is false when no such
    /// import exists. `blocked` is true when a non-Solid import of `name` comes
    /// before it and no Solid one does.
    fn imported_before(&self, name: &str, at: P<Node>) -> (&'static str, bool, bool) {
        let mut local = "";
        let mut found = false;
        let mut blocked = false;
        if let Some(bindings) = self.imports.imports.get(name) {
            for binding in bindings {
                if binding.pos >= at.pos() {
                    break;
                }
                if binding.solid {
                    local = binding.local;
                    found = true;
                } else {
                    blocked = true;
                }
            }
        }
        (local, found, blocked && !found)
    }

    /// `matchImport` from `trackImports`: whether one of the imported `names`,
    /// as `ESLint` saw it at the node `at`, is bound to `text`.
    pub(super) fn match_import(&self, at: P<Node>, names: &[&str], text: &str) -> bool {
        let bare = BARE_NAMES.load(Ordering::Relaxed);
        for &name in names {
            let (local, found, blocked) = self.imported_before(name, at);
            if found {
                if local == text {
                    return true;
                }
                continue;
            }
            if bare && !blocked && name == text {
                return true;
            }
        }
        false
    }

    pub(super) fn match_import_one(&self, at: P<Node>, name: &str, text: &str) -> bool {
        self.match_import(at, &[name], text)
    }

    /// `findVariable`: the symbol of an identifier, if it is declared in this
    /// file. Globals and unresolved names give `None`, as they do in `ESLint`.
    pub(super) fn resolve(&self, checker: &mut Checker, id: P<Node>) -> Option<P<Symbol>> {
        if id.kind() != Kind::Identifier {
            return None;
        }
        let sym = if let Some(parent) = id.parent()
            && parent.kind() == Kind::ShorthandPropertyAssignment
            && parent.name() == Some(id)
        {
            checker.get_shorthand_assignment_value_symbol(Some(parent))
        } else {
            checker.get_symbol_at_location_exported(id)
        }?;
        if !self.declared_in_file(sym) {
            return None;
        }
        Some(sym)
    }

    fn declared_in_file(&self, sym: P<Symbol>) -> bool {
        sym.declarations().iter().any(|&decl| ast::get_source_file_of_node(decl) == Some(self.file))
    }

    /// The first declaration of a symbol in this file: `ESLint`'s `defs[0]`.
    pub(super) fn variable_definition(&self, sym: P<Symbol>) -> Option<P<Node>> {
        let decls = sym.declarations();
        decls
            .iter()
            .copied()
            .find(|&decl| ast::get_source_file_of_node(decl) == Some(self.file))
            .or_else(|| decls.first().copied())
    }

    /// `variable.references`.
    pub(super) fn refs_of(&self, sym: P<Symbol>) -> &[Reference] {
        self.refs.get(&sym).map_or(&[], Vec::as_slice)
    }

    /// Records the references of every identifier under `node`, in source order.
    fn collect(&mut self, checker: &mut Checker, node: P<Node>) {
        if node.kind() == Kind::Identifier {
            self.record(checker, node);
            return;
        }
        match node.kind() {
            Kind::JsxOpeningElement | Kind::JsxSelfClosingElement => {
                // The tag name is JSXIdentifier in ESTree, never a reference here.
                self.collect_attributes(checker, node);
                return;
            }
            Kind::JsxClosingElement | Kind::JsxOpeningFragment | Kind::JsxClosingFragment => {
                return;
            }
            Kind::JsxAttribute => {
                if let Some(init) = node.initializer() {
                    self.collect(checker, init);
                }
                return;
            }
            _ => {}
        }
        if ast::is_part_of_type_node(node) {
            return;
        }
        node.for_each_child(&mut |child| {
            self.collect(checker, child);
            false
        });
    }

    fn collect_attributes(&mut self, checker: &mut Checker, element: P<Node>) {
        let Some(attributes) = element.attributes() else {
            return;
        };
        for &attribute in attributes.properties() {
            self.collect(checker, attribute);
        }
    }

    /// Adds an identifier as a reference of its variable, when it is one.
    fn record(&mut self, checker: &mut Checker, id: P<Node>) {
        if is_declaration_name(id) || is_jsx_attribute_name(id) || is_property_name(id) {
            return;
        }
        if ast::is_part_of_type_node(id) {
            return;
        }
        let Some(sym) = self.resolve(checker, id) else {
            return;
        };
        let (write, read) = classify_access(id);
        self.refs.entry(sym).or_default().push(Reference { identifier: id, write, read });
    }

    /// `getDeclaredVariables`: the symbols bound by the names of a declaration,
    /// in source order.
    pub(super) fn declared_variables(
        &self,
        checker: &mut Checker,
        decl: P<Node>,
    ) -> Vec<P<Symbol>> {
        let mut names = Vec::new();
        match decl.kind() {
            Kind::FunctionDeclaration | Kind::FunctionExpression | Kind::ClassDeclaration => {
                if let Some(name) = decl.name() {
                    names.push(name);
                }
            }
            _ => {
                collect_binding_names(decl.name(), &mut names);
            }
        }
        let mut out = Vec::with_capacity(names.len());
        for name in names {
            if let Some(sym) = self.resolve(checker, name) {
                out.push(sym);
            }
        }
        out
    }

    /// `getNthDestructuredVar`: the variable bound to the `n`th element of an
    /// array pattern, or to the property keyed by `n` in an object pattern,
    /// when that element is a plain identifier.
    pub(super) fn nth_destructured_variable(
        &self,
        checker: &mut Checker,
        id: Option<P<Node>>,
        n: usize,
    ) -> Option<P<Symbol>> {
        let id = id?;
        match id.kind() {
            Kind::ArrayLiteralExpression => {
                // An assignment target such as `[a] = createSignal()` is an array literal.
                self.nth_array_variable(
                    checker,
                    id.as_array_literal_expression().elements.nodes(),
                    n,
                )
            }
            Kind::ArrayBindingPattern => self.nth_array_variable(checker, pattern_elements(id), n),
            Kind::ObjectBindingPattern => {
                for &element in pattern_elements(id) {
                    if element.kind() != Kind::BindingElement {
                        continue;
                    }
                    let Some(key) = element.property_name() else {
                        continue;
                    };
                    if !literal_key_is(key, n) {
                        continue;
                    }
                    if element.initializer().is_some() {
                        return None;
                    }
                    return self.identifier_variable(checker, element.name());
                }
                None
            }
            Kind::ObjectLiteralExpression => {
                for &property in id.as_object_literal_expression().properties.nodes() {
                    if property.kind() != Kind::PropertyAssignment {
                        continue;
                    }
                    let Some(key) = property.name() else {
                        continue;
                    };
                    if !literal_key_is(key, n) {
                        continue;
                    }
                    return self.identifier_variable(checker, unparen_opt(property.initializer()));
                }
                None
            }
            _ => None,
        }
    }

    /// The variable of element `n` of an array pattern or literal, when that
    /// element is a plain identifier.
    fn nth_array_variable(
        &self,
        checker: &mut Checker,
        elements: &[P<Node>],
        n: usize,
    ) -> Option<P<Symbol>> {
        let &element = elements.get(n)?;
        if element.kind() == Kind::BindingElement {
            if element.as_binding_element().dot_dot_dot_token().is_some()
                || element.initializer().is_some()
            {
                return None;
            }
            return self.identifier_variable(checker, element.name());
        }
        self.identifier_variable(checker, Some(element))
    }

    /// `findVariable` on an identifier node, or `None`.
    pub(super) fn identifier_variable(
        &self,
        checker: &mut Checker,
        node: Option<P<Node>>,
    ) -> Option<P<Symbol>> {
        let node = node?;
        if node.kind() != Kind::Identifier {
            return None;
        }
        self.resolve(checker, node)
    }

    /// `getReturnedVar`: the variable of a plain identifier target.
    pub(super) fn returned_variable(
        &self,
        checker: &mut Checker,
        id: Option<P<Node>>,
    ) -> Option<P<Symbol>> {
        self.identifier_variable(checker, id)
    }
}

/// Reports whether `id` is a name that never refers to a variable: the name of
/// a property access, a property assignment, a class or object member, or the
/// right side of a qualified name.
fn is_property_name(id: P<Node>) -> bool {
    let Some(parent) = id.parent() else {
        return false;
    };
    match parent.kind() {
        Kind::PropertyAccessExpression
        | Kind::PropertyAssignment
        | Kind::MethodDeclaration
        | Kind::PropertyDeclaration
        | Kind::GetAccessor
        | Kind::SetAccessor => parent.name() == Some(id),
        Kind::QualifiedName => parent.as_qualified_name().right == id,
        _ => false,
    }
}

fn is_jsx_attribute_name(id: P<Node>) -> bool {
    id.parent().is_some_and(|p| p.kind() == Kind::JsxAttribute && p.name() == Some(id))
}

/// Reports whether `id` names a declaration: a binding, a function, a class, or
/// an import.
fn is_declaration_name(id: P<Node>) -> bool {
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
            | Kind::ImportSpecifier
            | Kind::ImportClause
            | Kind::NamespaceImport
            | Kind::ImportEqualsDeclaration
    )
}

/// Says whether an identifier writes and reads its variable: an `=` target
/// writes, a compound assignment and `++`/`--` do both, and a destructuring
/// target inside an assignment writes.
fn classify_access(id: P<Node>) -> (bool, bool) {
    let mut cur = id;
    loop {
        let Some(parent) = es_parent(cur) else {
            return (false, true);
        };
        match parent.kind() {
            Kind::BinaryExpression => {
                let binary = parent.as_binary_expression();
                if !ast::is_assignment_operator(binary.operator_token.kind()) {
                    return (false, true);
                }
                if unparen(binary.left) != cur {
                    return (false, true);
                }
                if binary.operator_token.kind() == Kind::EqualsToken {
                    return (true, false);
                }
                return (true, true);
            }
            Kind::PrefixUnaryExpression | Kind::PostfixUnaryExpression => {
                let op = unary_operator(parent);
                if matches!(op, Kind::PlusPlusToken | Kind::MinusMinusToken) {
                    return (true, true);
                }
                return (false, true);
            }
            Kind::ForInStatement | Kind::ForOfStatement => {
                if unparen_opt(parent.initializer()) == Some(cur) {
                    return (true, false);
                }
                return (false, true);
            }
            Kind::ArrayLiteralExpression
            | Kind::ObjectLiteralExpression
            | Kind::SpreadElement
            | Kind::PropertyAssignment
            | Kind::ShorthandPropertyAssignment => {
                cur = parent;
            }
            _ => return (false, true),
        }
    }
}

/// Gathers the identifiers a binding name declares.
fn collect_binding_names(name: Option<P<Node>>, out: &mut Vec<P<Node>>) {
    let Some(name) = name else {
        return;
    };
    match name.kind() {
        Kind::Identifier => out.push(name),
        Kind::ArrayBindingPattern | Kind::ObjectBindingPattern => {
            for &element in pattern_elements(name) {
                if element.kind() == Kind::BindingElement {
                    collect_binding_names(element.name(), out);
                }
            }
        }
        _ => {}
    }
}

/// The elements of a binding pattern.
pub(super) fn pattern_elements(pattern: P<Node>) -> &'static [P<Node>] {
    pattern.as_binding_pattern().elements.nodes()
}

/// A literal property key whose value is `n`, as `ESTree` compares it.
fn literal_key_is(key: P<Node>, n: usize) -> bool {
    if !matches!(key.kind(), Kind::NumericLiteral | Kind::StringLiteral) {
        return false;
    }
    solid_shared::static_string(key).is_some_and(|value| value == n.to_string())
}
