//! Port of `J-Floor/tsgolint`'s `internal/rules/unicorn_consistent_boolean_name/`
//! (originally `eslint-plugin-unicorn`'s `consistent-boolean-name`, MIT License).
//!
//! Enforces consistent naming for boolean variables, parameters, and functions.

mod checks;
mod expressions;
mod is_boolean;
mod jsdoc;
mod jsdoc_type;
mod node_types;
mod type_annotations;
mod type_helpers;
mod type_info;
mod type_state;
mod variables;

use std::rc::Rc;
use std::sync::LazyLock;

use regex::Regex;
use rustc_hash::{FxHashMap, FxHashSet};
use tsrs_ast::{self as ast, Kind, ModifierFlags, Node, SourceFile, Symbol};
use tsrs_checker::Type;
use tsrs_core::P;
use tsrs_core::json::Value;

use crate::jos_rules::shared::unicorn_shared;
use crate::protocol::{Diagnostic, Fix, Range, RuleMessage, Suggestion};
use crate::rule::{Listener, Rule, RuleContext};

use self::type_state::modifier_nodes;
use self::variables::{ScopeVariable, VariableKey};

pub(super) const MESSAGE_ID: &str = "consistent-boolean-name";
pub(super) const MESSAGE_ID_NON_BOOLEAN: &str = "non-boolean-prefix";
pub(super) const MESSAGE_ID_RENAME: &str = "rename";

const DEFAULT_PREFIXES: &[&str] = &[
    "is", "are", "has", "have", "can", "should", "was", "were", "does", "did", "will", "requires",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CheckMode {
    Always,
    Prohibit,
    Never,
    None,
}

impl CheckMode {
    fn from_str(s: &str) -> Self {
        match s {
            "always" => Self::Always,
            "prohibit" => Self::Prohibit,
            "never" => Self::Never,
            _ => Self::None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BooleanState {
    Boolean,
    NonBoolean,
    Unknown,
}

pub(super) struct RuleOptions {
    pub(super) check_variables: CheckMode,
    pub(super) check_arguments: CheckMode,
    pub(super) check_functions: CheckMode,
    pub(super) prefixes: Vec<String>,
    pub(super) ignore: Vec<Regex>,
}

impl RuleOptions {
    fn parse(options: &Value) -> Result<Self, String> {
        let obj = match options {
            Value::Null => None,
            Value::Object(map) => Some(map),
            Value::Array(list) => match list.first() {
                None | Some(Value::Null) => None,
                Some(Value::Object(map)) => Some(map),
                Some(_) => {
                    return Err("unicorn-consistent-boolean-name: options must be an object".into());
                }
            },
            _ => {
                return Err("unicorn-consistent-boolean-name: options must be an object".into());
            }
        };

        let read_mode = |key: &str, fallback: CheckMode| -> CheckMode {
            obj.and_then(|map| map.get(key))
                .and_then(|value| match value {
                    Value::String(s) => Some(CheckMode::from_str(s)),
                    _ => None,
                })
                .unwrap_or(fallback)
        };

        let check_variables = read_mode("checkVariables", CheckMode::Always);
        let check_arguments = read_mode("checkArguments", CheckMode::Always);
        let check_functions = read_mode("checkFunctions", CheckMode::Always);
        // `checkMethods` and `checkFields` are accepted by the schema (default "never"),
        // matching the Go port where methods and fields are not checked yet.
        let _check_methods = read_mode("checkMethods", CheckMode::Never);
        let _check_fields = read_mode("checkFields", CheckMode::Never);

        let prefixes = enabled_prefixes(obj.and_then(|map| map.get("prefixes")));

        let mut ignore = Vec::new();
        if let Some(Value::Array(items)) = obj.and_then(|map| map.get("ignore")) {
            for item in items {
                if let Value::String(pattern) = item
                    && let Ok(compiled) = Regex::new(pattern)
                {
                    ignore.push(compiled);
                }
            }
        }

        Ok(Self { check_variables, check_arguments, check_functions, prefixes, ignore })
    }
}

/// Merges the user's `prefixes` map over the defaults, preserving JSON key order.
fn enabled_prefixes(raw: Option<&Value>) -> Vec<String> {
    let mut order: Vec<String> = Vec::from_iter(DEFAULT_PREFIXES.iter().map(|&s| s.to_owned()));
    let mut values: FxHashMap<String, bool> =
        DEFAULT_PREFIXES.iter().map(|&s| (s.to_owned(), true)).collect();

    if let Some(Value::Object(map)) = raw {
        for (key, value) in map {
            let Value::Bool(enabled) = value else {
                break;
            };
            let name: &str = key;
            if !values.contains_key(name) {
                order.push(name.to_owned());
            }
            values.insert(name.to_owned(), *enabled);
        }
    }

    order.into_iter().filter(|name| values.get(name).copied().unwrap_or(false)).collect()
}

#[derive(Default)]
struct FileCache {
    by_name: Option<FxHashMap<&'static str, Vec<P<Node>>>>,
    ref_index: Option<ReferenceIndex>,
    variables: FxHashMap<VariableKey, Rc<ScopeVariable>>,
}

impl FileCache {
    fn clear(&mut self) {
        self.by_name = None;
        self.ref_index = None;
        self.variables.clear();
    }
}

/// Maps each identifier of the file to the symbol it resolves to. `order` records the
/// source order of the walk so merged answers keep the order a file walk gives.
#[derive(Default)]
pub(super) struct ReferenceIndex {
    pub(super) order: FxHashMap<P<Node>, usize>,
    pub(super) by_symbol: FxHashMap<P<Symbol>, Vec<P<Node>>>,
    pub(super) jsx_tags_by_name: FxHashMap<&'static str, Vec<P<Node>>>,
}

pub struct UnicornConsistentBooleanName {
    options: RuleOptions,
    cache: FileCache,
}

impl UnicornConsistentBooleanName {
    pub fn new(options: &Value) -> Result<Self, String> {
        Ok(Self { options: RuleOptions::parse(options)?, cache: FileCache::default() })
    }
}

impl Rule for UnicornConsistentBooleanName {
    fn initialize(&mut self, _context: &mut RuleContext<'_>) {
        self.cache.clear();
    }

    fn listens_to(&self, listener: Listener) -> bool {
        !self.options.prefixes.is_empty()
            && matches!(
                listener,
                Listener::Enter(
                    Kind::VariableDeclaration | Kind::Parameter | Kind::FunctionDeclaration
                )
            )
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, context: &mut RuleContext<'_>) {
        if self.options.prefixes.is_empty() {
            return;
        }
        let mut runner = Runner { options: &self.options, cache: &mut self.cache, ctx: context };
        match listener {
            Listener::Enter(Kind::VariableDeclaration | Kind::FunctionDeclaration) => {
                if let Some(name) = node.name()
                    && name.kind() == Kind::Identifier
                    && runner.is_first_declaration(node)
                {
                    runner.check_variable(name, node);
                }
            }
            Listener::Enter(Kind::Parameter) => {
                if let Some(name) = node.name()
                    && name.kind() == Kind::Identifier
                    && node.parent().is_none_or(|parent| parent.kind() != Kind::SetAccessor)
                {
                    runner.check_variable(name, node);
                }
            }
            _ => {}
        }
    }
}

struct Runner<'a, 'ctx> {
    options: &'a RuleOptions,
    cache: &'a mut FileCache,
    ctx: &'a mut RuleContext<'ctx>,
}

impl Runner<'_, '_> {
    #[inline]
    pub(super) fn file(&self) -> P<SourceFile> {
        self.ctx.source_file
    }

    #[inline]
    pub(super) fn type_of(&mut self, node: P<Node>) -> P<Type> {
        self.ctx.checker.get_type_at_location(node)
    }

    /// `getAvailableVariableName`: append `_` until no binding visible from `anchors` takes the name.
    pub(super) fn available_name(&mut self, candidate: &str, anchors: &[P<Node>]) -> String {
        let mut name = candidate.to_owned();
        if !is_valid_identifier(&name) {
            name.push('_');
            if !is_valid_identifier(&name) {
                return String::new();
            }
        }
        while self.unsafe_name(&name, anchors) {
            name.push('_');
        }
        name
    }

    fn unsafe_name(&mut self, candidate: &str, anchors: &[P<Node>]) -> bool {
        if candidate == "arguments" {
            for &visible in anchors {
                let mut current = Some(visible);
                while let Some(ancestor) = current {
                    if matches!(
                        ancestor.kind(),
                        Kind::FunctionDeclaration
                            | Kind::FunctionExpression
                            | Kind::MethodDeclaration
                            | Kind::Constructor
                            | Kind::GetAccessor
                            | Kind::SetAccessor
                    ) {
                        return true;
                    }
                    current = ancestor.parent();
                }
            }
        }
        self.ensure_identifiers_by_name();
        let matching = self
            .cache
            .by_name
            .as_ref()
            .and_then(|map| map.get(candidate))
            .cloned()
            .unwrap_or_default();
        for identifier in matching {
            let symbol = unicorn_shared::symbol_of_identifier(self.ctx.checker, identifier);
            let scope = match symbol {
                Some(sym) if is_declared_by(sym, identifier) => declaration_scope(identifier),
                None => scope_of(identifier),
                Some(_) => continue,
            };
            for &visible in anchors {
                if is_ancestor_or_self(scope, visible) {
                    return true;
                }
            }
        }
        false
    }

    /// Lists the identifiers that resolve to `symbol`, the declaration included.
    /// A JSX tag name counts too, so JSX use blocks the rename; a JSX attribute name never does.
    pub(super) fn references(&mut self, symbol: P<Symbol>) -> Vec<P<Node>> {
        self.ensure_reference_index();
        let index = self.cache.ref_index.as_ref().expect("reference index initialized");
        let mut found = Vec::new();
        let mut seen = FxHashSet::default();
        if let Some(by_sym) = index.by_symbol.get(&symbol) {
            for &candidate in by_sym {
                if seen.insert(candidate) {
                    found.push(candidate);
                }
            }
        }
        if let Some(by_jsx) = index.jsx_tags_by_name.get(symbol.name()) {
            for &candidate in by_jsx {
                if seen.insert(candidate) {
                    found.push(candidate);
                }
            }
        }
        found.sort_by_key(|node| index.order.get(node).copied().unwrap_or(0));
        found
    }

    fn ensure_reference_index(&mut self) {
        if self.cache.ref_index.is_some() {
            return;
        }
        let mut index = ReferenceIndex::default();
        let root = self.file().as_node();
        self.collect_references(root, &mut index);
        self.cache.ref_index = Some(index);
    }

    fn collect_references(&mut self, node: P<Node>, index: &mut ReferenceIndex) {
        if node.kind() == Kind::Identifier && !is_jsx_attribute_name(node) {
            let order = index.order.len();
            index.order.insert(node, order);
            if let Some(resolved) = self.resolved_symbol(node) {
                index.by_symbol.entry(resolved).or_default().push(node);
            }
            if is_jsx_tag_name(node) {
                index.jsx_tags_by_name.entry(node.text()).or_default().push(node);
            }
        }
        node.for_each_child(&mut |child| {
            self.collect_references(child, index);
            false
        });
    }

    /// The symbol an identifier resolves to, following local export specifiers.
    fn resolved_symbol(&mut self, node: P<Node>) -> Option<P<Symbol>> {
        let mut resolved = unicorn_shared::symbol_of_identifier(self.ctx.checker, node);
        if let Some(parent) = node.parent()
            && parent.kind() == Kind::ExportSpecifier
            && parent.property_name().is_none()
        {
            resolved = self.ctx.checker.get_export_specifier_local_target_symbol(parent);
        }
        resolved
    }

    /// An exported, re-exported, or JSX-used name gets no rename suggestion.
    fn should_suggest_rename(declaration: P<Node>, identifiers: &[P<Node>]) -> bool {
        if is_exported_declaration(declaration) {
            return false;
        }
        for &identifier in identifiers {
            let Some(parent) = identifier.parent() else {
                continue;
            };
            if matches!(
                parent.kind(),
                Kind::JsxOpeningElement | Kind::JsxSelfClosingElement | Kind::JsxClosingElement
            ) {
                return false;
            }
        }
        true
    }

    /// Emits the `consistent-boolean-name` diagnostic for a name: one suggestion per enabled
    /// prefix, and an autofix when the name is safe to rename.
    pub(super) fn report_rename(
        &mut self,
        identifier: P<Node>,
        name: &str,
        name_for_prefix_check: &str,
        declaration: P<Node>,
        init: Option<P<Node>>,
    ) {
        let symbol = unicorn_shared::symbol_of_identifier(self.ctx.checker, identifier);
        let identifiers = match symbol {
            Some(sym) => self.references(sym),
            None => vec![identifier],
        };
        let mut anchors = Vec::with_capacity(identifiers.len() + 1);
        anchors.push(identifier);
        anchors.extend_from_slice(&identifiers);

        let message = RuleMessage {
            id: MESSAGE_ID.into(),
            description: format!(
                "Boolean name `{name_for_prefix_check}` should start with {}.",
                format_prefixes(&self.options.prefixes)
            ),
            help: String::new(),
        };
        let range = name_range(self.file(), identifier);

        if !Self::should_suggest_rename(declaration, &identifiers)
            || is_parameter_property(declaration)
        {
            self.ctx.report_range(range, message);
            return;
        }

        let want_fixes = self.ctx.options.fix;
        let want_suggestions = self.ctx.options.fix_suggestions;
        if !want_fixes && !want_suggestions {
            self.ctx.report_range(range, message);
            return;
        }

        let documented_name = if declaration.kind() == Kind::Parameter {
            self.parameter_name_range(declaration)
        } else {
            None
        };

        let mut suggestions = Vec::new();
        let mut autofix = Vec::new();
        let first_prefix = self.options.prefixes[0].as_str();
        let plain = react_hook_replacement_name(name, name_for_prefix_check, first_prefix);
        let prefix_count = self.options.prefixes.len();

        for index in 0..prefix_count {
            let prefix = self.options.prefixes[index].as_str();
            let candidate = react_hook_replacement_name(name, name_for_prefix_check, prefix);
            let replacement = self.available_name(&candidate, &anchors);
            let mut fixes = rename_fixes(self.file(), &identifiers, &replacement);
            if let Some(doc_range) = documented_name {
                fixes.push(Fix { text: replacement.clone(), range: doc_range });
            }
            if want_fixes
                && index == 0
                && replacement == plain
                && self.is_autofixable(declaration, init)
            {
                autofix.clone_from(&fixes);
            }
            if want_suggestions {
                suggestions.push(Suggestion {
                    message: RuleMessage {
                        id: MESSAGE_ID_RENAME.into(),
                        description: format!("Rename to `{replacement}`."),
                        help: String::new(),
                    },
                    fixes,
                });
            }
        }

        self.ctx.report_diagnostic(Diagnostic {
            range: Some(range),
            message,
            fixes: autofix,
            suggestions,
            ..Default::default()
        });
    }

    fn ensure_identifiers_by_name(&mut self) {
        if self.cache.by_name.is_none() {
            self.cache.by_name = Some(identifiers_by_name(self.file()));
        }
    }

    pub(super) fn ignored_name(&self, name: &str) -> bool {
        self.options.ignore.iter().any(|pattern| pattern.is_match(name))
    }

    /// A name declared more than once (redeclared variables, overloads) is checked once,
    /// at its first declaration.
    fn is_first_declaration(&mut self, node: P<Node>) -> bool {
        let Some(name) = node.name() else {
            return true;
        };
        let Some(symbol) = unicorn_shared::symbol_of_identifier(self.ctx.checker, name) else {
            return true;
        };
        let decls = symbol.declarations();
        decls.is_empty() || decls[0] == node
    }
}

pub(super) fn strip_leading_underscores(name: &str) -> &str {
    name.trim_start_matches('_')
}

fn is_upper_case(text: &str) -> bool {
    text == text.to_uppercase()
}

pub(super) fn upper_first(text: &str) -> String {
    let mut chars = text.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let mut out = String::with_capacity(text.len());
    for ch in first.to_uppercase() {
        out.push(ch);
    }
    out.push_str(chars.as_str());
    out
}

pub(super) fn lower_first(text: &str) -> String {
    let mut chars = text.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let mut out = String::with_capacity(text.len());
    for ch in first.to_lowercase() {
        out.push(ch);
    }
    out.push_str(chars.as_str());
    out
}

static SCREAMING_CASE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Z][\dA-Z_]*$").expect("valid screamingCase regex"));

pub(super) fn is_screaming_case(name: &str) -> bool {
    SCREAMING_CASE.is_match(strip_leading_underscores(name))
}

static REACT_HOOK_NAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^use[\dA-Z]").expect("valid reactHookName regex"));

pub(super) fn is_react_hook_name(name: &str) -> bool {
    REACT_HOOK_NAME.is_match(name)
}

/// Returns the first enabled prefix that `name` starts with.
pub(super) fn boolean_prefix<'a>(name: &str, prefixes: &'a [String]) -> Option<&'a str> {
    let name = strip_leading_underscores(name);
    for prefix in prefixes {
        let upper_prefix = format!("{}_", prefix.to_uppercase());
        if name.starts_with(&upper_prefix) {
            return Some(prefix.as_str());
        }
        if let Some(rest) = name.strip_prefix(prefix.as_str())
            && let Some(next) = rest.chars().next()
            && (next.is_numeric() || next.is_uppercase() || next == '_')
        {
            return Some(prefix.as_str());
        }
    }
    None
}

fn replacement_name(name: &str, prefix: &str) -> String {
    let stripped = strip_leading_underscores(name);
    let leading = &name[..name.len() - stripped.len()];
    if is_upper_case(stripped) {
        format!("{leading}{}_{stripped}", prefix.to_uppercase())
    } else {
        format!("{leading}{prefix}{}", upper_first(stripped))
    }
}

fn react_hook_replacement_name(name: &str, name_for_prefix_check: &str, prefix: &str) -> String {
    if name == name_for_prefix_check {
        return replacement_name(name, prefix);
    }
    let hook_name = if is_screaming_case(name_for_prefix_check) {
        replacement_name(name_for_prefix_check, prefix)
    } else {
        format!("{prefix}{}", upper_first(name_for_prefix_check))
    };
    format!("use{}", upper_first(&hook_name))
}

fn format_prefixes(prefixes: &[String]) -> String {
    let mut out = String::new();
    for (index, prefix) in prefixes.iter().enumerate() {
        if index > 0 {
            out.push_str(", ");
        }
        out.push('`');
        out.push_str(prefix);
        out.push('`');
    }
    out
}

const RESERVED_WORDS: &[&str] = &[
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "debugger",
    "default",
    "delete",
    "do",
    "else",
    "enum",
    "export",
    "extends",
    "false",
    "finally",
    "for",
    "function",
    "if",
    "import",
    "in",
    "instanceof",
    "new",
    "null",
    "return",
    "super",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "typeof",
    "var",
    "void",
    "while",
    "with",
    "as",
    "implements",
    "interface",
    "let",
    "package",
    "private",
    "protected",
    "public",
    "static",
    "yield",
    "any",
    "boolean",
    "constructor",
    "declare",
    "get",
    "module",
    "require",
    "number",
    "set",
    "string",
    "symbol",
    "type",
    "from",
    "of",
];

static IDENTIFIER_PATTERN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[\p{L}_$][\p{L}\p{Nl}\p{Nd}\p{Mn}\p{Mc}\p{Pc}$]*$")
        .expect("valid identifierPattern regex")
});

fn is_valid_identifier(name: &str) -> bool {
    IDENTIFIER_PATTERN.is_match(name) && !RESERVED_WORDS.contains(&name)
}

/// Nearest enclosing scope node of `node`.
fn scope_of(node: P<Node>) -> P<Node> {
    let mut current = node.parent();
    while let Some(ancestor) = current {
        if matches!(
            ancestor.kind(),
            Kind::SourceFile
                | Kind::Block
                | Kind::CaseBlock
                | Kind::ModuleBlock
                | Kind::ForStatement
                | Kind::ForInStatement
                | Kind::ForOfStatement
                | Kind::CatchClause
        ) {
            return ancestor;
        }
        if unicorn_shared::is_function(ancestor) || ancestor.kind() == Kind::FunctionDeclaration {
            return ancestor;
        }
        current = ancestor.parent();
    }
    node
}

fn declaration_scope(identifier: P<Node>) -> P<Node> {
    if let Some(parent) = identifier.parent()
        && matches!(parent.kind(), Kind::FunctionDeclaration | Kind::ClassDeclaration)
        && parent.name() == Some(identifier)
        && parent.parent().is_some()
    {
        return scope_of(parent);
    }
    scope_of(identifier)
}

fn is_declared_by(symbol: P<Symbol>, identifier: P<Node>) -> bool {
    symbol.declarations().iter().any(|&decl| decl.name() == Some(identifier))
}

fn is_ancestor_or_self(scope: P<Node>, node: P<Node>) -> bool {
    let mut current = Some(node);
    while let Some(n) = current {
        if n == scope {
            return true;
        }
        current = n.parent();
    }
    false
}

/// Indexes every identifier of the file that is not a property name.
fn identifiers_by_name(file: P<SourceFile>) -> FxHashMap<&'static str, Vec<P<Node>>> {
    fn visit(node: P<Node>, found: &mut FxHashMap<&'static str, Vec<P<Node>>>) {
        if node.kind() == Kind::Identifier {
            let is_property = node.parent().is_some_and(|parent| {
                (parent.kind() == Kind::PropertyAccessExpression && parent.name() == Some(node))
                    || (parent.kind() == Kind::PropertyAssignment && parent.name() == Some(node))
                    || (parent.kind() == Kind::BindingElement
                        && parent.property_name() == Some(node))
                    || (parent.kind() == Kind::PropertySignature && parent.name() == Some(node))
                    || (parent.kind() == Kind::ExportSpecifier
                        && parent.property_name().is_some()
                        && parent.name() == Some(node))
            });
            if !is_property {
                found.entry(node.text()).or_default().push(node);
            }
        }
        node.for_each_child(&mut |child| {
            visit(child, found);
            false
        });
    }
    let mut found = FxHashMap::default();
    visit(file.as_node(), &mut found);
    found
}

fn is_jsx_attribute_name(node: P<Node>) -> bool {
    node.parent()
        .is_some_and(|parent| parent.kind() == Kind::JsxAttribute && parent.name() == Some(node))
}

fn is_jsx_tag_name(node: P<Node>) -> bool {
    node.parent().is_some_and(|parent| {
        matches!(
            parent.kind(),
            Kind::JsxOpeningElement | Kind::JsxSelfClosingElement | Kind::JsxClosingElement
        )
    })
}

fn rename_fixes(file: P<SourceFile>, identifiers: &[P<Node>], name: &str) -> Vec<Fix> {
    let mut fixes = Vec::with_capacity(identifiers.len());
    for &identifier in identifiers {
        let text = match identifier.parent() {
            Some(parent)
                if parent.kind() == Kind::ExportSpecifier && parent.property_name().is_none() =>
            {
                format!("{name} as {}", identifier.text())
            }
            Some(parent)
                if parent.kind() == Kind::ShorthandPropertyAssignment
                    || (parent.kind() == Kind::BindingElement
                        && parent.as_binding_element().property_name().is_none()
                        && parent
                            .parent()
                            .is_some_and(|gp| gp.kind() == Kind::ObjectBindingPattern)) =>
            {
                format!("{}: {name}", identifier.text())
            }
            _ => name.to_owned(),
        };
        fixes.push(Fix { text, range: unicorn_shared::trimmed_range(file, identifier) });
    }
    fixes
}

/// The declared name is exported, so a rename would break importers.
pub(super) fn is_exported_declaration(declaration: P<Node>) -> bool {
    if declaration.kind() == Kind::VariableDeclaration {
        return declaration.parent().and_then(|p| p.parent()).is_some_and(has_export_modifier);
    }
    has_export_modifier(declaration)
}

/// The identifier's range, extended over its type annotation as `typescript-estree` does.
pub(super) fn name_range(file: P<SourceFile>, identifier: P<Node>) -> Range {
    let mut text_range = unicorn_shared::trimmed_range(file, identifier);
    if let Some(parent) = identifier.parent()
        && matches!(parent.kind(), Kind::Parameter | Kind::VariableDeclaration)
        && parent.name() == Some(identifier)
    {
        if let Some(annotation) = parent.type_node() {
            text_range = Range {
                pos: text_range.pos,
                end: unicorn_shared::trimmed_range(file, annotation).end,
            };
        } else if let Some(question) = parent.question_token() {
            text_range = Range {
                pos: text_range.pos,
                end: unicorn_shared::trimmed_range(file, question).end,
            };
        }
    }
    text_range
}

/// A parameter whose underscore-only name is checked. Parameters of type signatures are not,
/// so `(_: boolean) => void` stays valid while `function run(_: boolean) {}` is reported.
pub(super) fn is_underscore_checked_parameter(declaration: P<Node>) -> bool {
    if declaration.kind() != Kind::Parameter {
        return false;
    }
    declaration.parent().is_none_or(|parent| {
        !matches!(
            parent.kind(),
            Kind::FunctionType
                | Kind::ConstructorType
                | Kind::CallSignature
                | Kind::ConstructSignature
                | Kind::MethodSignature
        )
    })
}

fn is_parameter_property(declaration: P<Node>) -> bool {
    declaration.kind() == Kind::Parameter
        && ast::has_syntactic_modifier(declaration, ModifierFlags::ParameterPropertyModifier)
}

/// The identifier is the local side of an export specifier, shorthand included.
pub(super) fn is_export_specifier_local(identifier: P<Node>) -> bool {
    let Some(parent) = identifier.parent() else {
        return false;
    };
    if parent.kind() != Kind::ExportSpecifier {
        return false;
    }
    let property_name = parent.property_name();
    property_name.is_none() || property_name == Some(identifier)
}

/// The declaration carries the `export` keyword.
pub(super) fn has_export_modifier(node: P<Node>) -> bool {
    modifier_nodes(node).iter().any(|&modifier| modifier.kind() == Kind::ExportKeyword)
}
