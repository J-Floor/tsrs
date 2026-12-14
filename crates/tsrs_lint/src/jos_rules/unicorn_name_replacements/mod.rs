//! Port of `J-Floor/tsgolint`'s `internal/rules/unicorn_name_replacements/unicorn_name_replacements.go`.
//!
//! Disallow abbreviated or discouraged identifier names, and rename them when the replacement is unambiguous.

mod dictionary;

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::sync::OnceLock;

use regex::Regex;
use rustc_hash::{FxHashMap, FxHashSet};
use tsrs_ast::{self as ast, Kind, ModifierFlags, Node, SourceFile, Symbol, SymbolFlags};
use tsrs_checker::Checker;
use tsrs_core::{LanguageVariant, P};
use tsrs_core::json::Value;

use self::dictionary::{
    DEFAULT_ALLOW_LIST, DEFAULT_IGNORE, DEFAULT_REPLACEMENTS, is_typescript_reserved_word,
};
use super::shared::unicorn_shared::{
    Token, is_function, static_string_value, symbol_of_identifier, tokens, trimmed_range,
};
use crate::protocol::{Diagnostic, Fix, Range, RuleMessage, Suggestion};
use crate::rule::{Listener, Rule, RuleContext};

const MESSAGE_REPLACE: &str = "replace";
const MESSAGE_SUGGESTION: &str = "suggestion";
const MESSAGE_RENAME: &str = "rename";
const ANOTHER_NAME: &str = "A more descriptive name will do too.";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum ImportCheck {
    #[default]
    Internal,
    Off,
    On,
}

impl ImportCheck {
    fn parse(value: &Value, field: &str) -> Result<Self, String> {
        match value {
            Value::Null => Ok(Self::Internal),
            Value::Bool(true) => Ok(Self::On),
            Value::Bool(false) => Ok(Self::Off),
            Value::String(text) if text == "internal" => Ok(Self::Internal),
            _ => Err(format!(
                "unicorn-name-replacements: {field} must be a boolean or \"internal\""
            )),
        }
    }
}

struct PreparedOptions {
    replacements: BTreeMap<String, BTreeMap<String, bool>>,
    allow_list: FxHashMap<String, bool>,
    ignore: Vec<Regex>,
    variables: bool,
    filenames: bool,
    shorthand_properties: bool,
    defaults: ImportCheck,
    shorthands: ImportCheck,
}

pub struct UnicornNameReplacements {
    options: PreparedOptions,
}

fn valid_identifier_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"^[\p{L}\p{Nl}$_][\p{L}\p{Nl}\p{Mn}\p{Mc}\p{Nd}\p{Pc}$\u{200c}\u{200d}]*$",
        )
        .expect("valid identifier regex")
    })
}

fn jsdoc_param_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"@param\b").expect("jsdoc param regex"))
}

fn parse_optional_bool(value: Option<&Value>, default: bool, field: &str) -> Result<bool, String> {
    match value {
        None | Some(Value::Null) => Ok(default),
        Some(Value::Bool(b)) => Ok(*b),
        Some(_) => Err(format!("unicorn-name-replacements: {field} must be a boolean")),
    }
}

fn default_replacement_entry(name: &str) -> BTreeMap<String, bool> {
    let mut entry = BTreeMap::new();
    for &(key, values) in DEFAULT_REPLACEMENTS {
        if key == name {
            for &value in values {
                entry.insert(value.to_owned(), true);
            }
            break;
        }
    }
    entry
}

impl UnicornNameReplacements {
    pub fn new(options: &Value) -> Result<Self, String> {
        let map = match options {
            Value::Null => None,
            Value::Object(map) => Some(map),
            _ => return Err("unicorn-name-replacements: options must be an object".into()),
        };

        let _check_properties =
            parse_optional_bool(map.and_then(|m| m.get("checkProperties")), false, "checkProperties")?;
        let variables =
            parse_optional_bool(map.and_then(|m| m.get("checkVariables")), true, "checkVariables")?;
        let filenames =
            parse_optional_bool(map.and_then(|m| m.get("checkFilenames")), true, "checkFilenames")?;
        let shorthand_properties = parse_optional_bool(
            map.and_then(|m| m.get("checkShorthandProperties")),
            false,
            "checkShorthandProperties",
        )?;
        let defaults = match map.and_then(|m| m.get("checkDefaultAndNamespaceImports")) {
            None => ImportCheck::Internal,
            Some(v) => ImportCheck::parse(v, "checkDefaultAndNamespaceImports")?,
        };
        let shorthands = match map.and_then(|m| m.get("checkShorthandImports")) {
            None => ImportCheck::Internal,
            Some(v) => ImportCheck::parse(v, "checkShorthandImports")?,
        };
        let extend_replacements = parse_optional_bool(
            map.and_then(|m| m.get("extendDefaultReplacements")),
            true,
            "extendDefaultReplacements",
        )?;
        let extend_allow_list = parse_optional_bool(
            map.and_then(|m| m.get("extendDefaultAllowList")),
            true,
            "extendDefaultAllowList",
        )?;

        let mut replacements: BTreeMap<String, BTreeMap<String, bool>> = BTreeMap::new();
        if extend_replacements {
            for &(name, values) in DEFAULT_REPLACEMENTS {
                let mut entry = BTreeMap::new();
                for &value in values {
                    entry.insert(value.to_owned(), true);
                }
                replacements.insert(name.to_owned(), entry);
            }
        }
        if let Some(raw_replacements) = map.and_then(|m| m.get("replacements")) {
            match raw_replacements {
                Value::Null => {}
                Value::Object(entries) => {
                    for (name, raw) in entries {
                        match raw {
                            Value::Bool(false) => {
                                replacements.insert(name.to_owned(), BTreeMap::new());
                            }
                            Value::Bool(true) | Value::Null => {
                                let merged = if extend_replacements {
                                    default_replacement_entry(name)
                                } else {
                                    BTreeMap::new()
                                };
                                replacements.insert(name.to_owned(), merged);
                            }
                            Value::Object(values) => {
                                let mut merged = if extend_replacements {
                                    default_replacement_entry(name)
                                } else {
                                    BTreeMap::new()
                                };
                                for (key, flag) in values {
                                    let Value::Bool(enabled) = flag else {
                                        return Err(format!(
                                            "unicorn-name-replacements: replacements[{name:?}][{key:?}] must be a boolean"
                                        ));
                                    };
                                    merged.insert(key.to_owned(), *enabled);
                                }
                                replacements.insert(name.to_owned(), merged);
                            }
                            _ => {
                                return Err(format!(
                                    "unicorn-name-replacements: replacements[{name:?}] must be a boolean or object"
                                ));
                            }
                        }
                    }
                }
                _ => {
                    return Err(
                        "unicorn-name-replacements: replacements must be an object".into(),
                    );
                }
            }
        }

        let mut allow_list = FxHashMap::default();
        if extend_allow_list {
            for &name in DEFAULT_ALLOW_LIST {
                allow_list.insert(name.to_owned(), true);
            }
        }
        if let Some(raw_allow) = map.and_then(|m| m.get("allowList")) {
            match raw_allow {
                Value::Null => {}
                Value::Object(entries) => {
                    for (name, flag) in entries {
                        let Value::Bool(enabled) = flag else {
                            return Err(format!(
                                "unicorn-name-replacements: allowList[{name:?}] must be a boolean"
                            ));
                        };
                        allow_list.insert(name.to_owned(), *enabled);
                    }
                }
                _ => {
                    return Err("unicorn-name-replacements: allowList must be an object".into());
                }
            }
        }

        let mut ignore = Vec::with_capacity(DEFAULT_IGNORE.len());
        for &pattern in DEFAULT_IGNORE {
            ignore.push(Regex::new(pattern).expect("default ignore pattern"));
        }
        if let Some(raw_ignore) = map.and_then(|m| m.get("ignore")) {
            match raw_ignore {
                Value::Null => {}
                Value::Array(items) => {
                    for item in items {
                        let Value::String(pattern) = item else {
                            return Err(
                                "unicorn-name-replacements: ignore entries must be strings".into()
                            );
                        };
                        let compiled = Regex::new(pattern).map_err(|err| {
                            format!("unicorn-name-replacements: invalid ignore regex {pattern:?}: {err}")
                        })?;
                        ignore.push(compiled);
                    }
                }
                _ => {
                    return Err("unicorn-name-replacements: ignore must be an array".into());
                }
            }
        }

        Ok(Self {
            options: PreparedOptions {
                replacements,
                allow_list,
                ignore,
                variables,
                filenames,
                shorthand_properties,
                defaults,
                shorthands,
            },
        })
    }
}

fn is_upper_case(text: &str) -> bool {
    text == text.to_uppercase()
}

fn lower_first(text: &str) -> String {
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

fn upper_first(text: &str) -> String {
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

fn is_upper_first(text: &str) -> bool {
    let mut chars = text.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    let mut buf = [0u8; 4];
    is_upper_case(first.encode_utf8(&mut buf))
}

// Case-insensitive first, lower case before upper case.
fn locale_cmp(a: &str, b: &str) -> Ordering {
    let la = a.to_lowercase();
    let lb = b.to_lowercase();
    la.cmp(&lb).then_with(|| b.cmp(a))
}

fn word_replacements(word: &str, options: &PreparedOptions) -> Vec<String> {
    let replacement = options
        .replacements
        .get(&lower_first(word))
        .or_else(|| options.replacements.get(word))
        .or_else(|| options.replacements.get(&upper_first(word)));
    let Some(replacement) = replacement else {
        return Vec::new();
    };
    if is_upper_case(word) || options.allow_list.get(word).copied().unwrap_or(false) {
        return Vec::new();
    }
    let upper = is_upper_first(word);
    let mut names: Vec<String> = replacement
        .iter()
        .filter(|&(_, &enabled)| enabled)
        .map(|(name, _)| if upper { upper_first(name) } else { lower_first(name) })
        .collect();
    names.sort_by(|a, b| locale_cmp(a, b));
    names
}

// Splits at each character that is not a lowercase letter, and after each non-letter.
fn split_words(name: &str) -> Vec<String> {
    let chars: Vec<char> = name.chars().collect();
    let mut words = Vec::new();
    let mut start = 0usize;
    for index in 1..=chars.len() {
        if index == chars.len() {
            if start < index {
                words.push(chars[start..index].iter().collect());
            }
            break;
        }
        let boundary = !chars[index].is_lowercase() || !chars[index - 1].is_alphabetic();
        if boundary {
            if start < index {
                words.push(chars[start..index].iter().collect());
            }
            start = index;
        }
    }
    words
}

struct Replacements {
    total: usize,
    samples: Vec<String>,
}

fn is_lower_ascii(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_lowercase())
}

fn is_ascii_alpha(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_alphabetic())
}

fn matches_ignore(name: &str, options: &PreparedOptions) -> bool {
    options.ignore.iter().any(|pattern| pattern.is_match(name))
}

fn cartesian_samples(combinations: &[Vec<String>], limit: usize) -> (usize, Vec<Vec<String>>) {
    let mut total = 1usize;
    for items in combinations {
        total = total.saturating_mul(items.len());
    }
    let count = total.min(limit);
    let mut samples = Vec::with_capacity(count);
    for sample_index in 0..count {
        let mut remaining = sample_index;
        let mut combination = vec![String::new(); combinations.len()];
        for (combination_index, items) in combinations.iter().enumerate().rev() {
            let index = remaining % items.len();
            remaining /= items.len();
            combination[combination_index].clone_from(&items[index]);
        }
        samples.push(combination);
    }
    (total, samples)
}

fn name_replacements(name: &str, options: &PreparedOptions) -> Replacements {
    if is_upper_case(name)
        || options.allow_list.get(name).copied().unwrap_or(false)
        || matches_ignore(name, options)
    {
        return Replacements { total: 0, samples: Vec::new() };
    }
    let exact = word_replacements(name, options);
    if !exact.is_empty() {
        let total = exact.len();
        let samples = exact.into_iter().take(3).collect();
        return Replacements { total, samples };
    }
    if is_lower_ascii(name) {
        return Replacements { total: 0, samples: Vec::new() };
    }
    let words = split_words(name);
    let mut has_replacements = false;
    let mut combinations = Vec::with_capacity(words.len());
    for word in words {
        let found = word_replacements(&word, options);
        if found.is_empty() {
            combinations.push(vec![word]);
        } else {
            has_replacements = true;
            combinations.push(found);
        }
    }
    if !has_replacements {
        return Replacements { total: 0, samples: Vec::new() };
    }
    let (total, samples) = cartesian_samples(&combinations, 3);
    let mut joined = Vec::with_capacity(samples.len());
    for parts in samples {
        // `retVal` -> `returnValue` + `Value` -> `returnValue`: drop a word that ends the word before it.
        let mut combined = String::new();
        for (index, word) in parts.iter().enumerate() {
            if index > 0 && is_ascii_alpha(word) && parts[index - 1].ends_with(word.as_str()) {
                continue;
            }
            combined.push_str(word);
        }
        joined.push(combined);
    }
    Replacements { total, samples: joined }
}

fn build_message(discouraged: &str, reps: &Replacements, name_type: &str) -> RuleMessage {
    if reps.total == 1 {
        return RuleMessage {
            id: MESSAGE_REPLACE.into(),
            description: format!(
                "The {name_type} `{discouraged}` should be named `{}`. {ANOTHER_NAME}",
                reps.samples[0]
            ),
            help: String::new(),
        };
    }
    let quoted: Vec<String> = reps.samples.iter().map(|sample| format!("`{sample}`")).collect();
    let mut replacements_text = quoted.join(", ");
    let omitted = reps.total.saturating_sub(reps.samples.len());
    if omitted > 0 {
        let count = if omitted > 99 { "99+".to_owned() } else { omitted.to_string() };
        replacements_text.push_str(", ... (");
        replacements_text.push_str(&count);
        replacements_text.push_str(" more omitted)");
    }
    RuleMessage {
        id: MESSAGE_SUGGESTION.into(),
        description: format!(
            "Please rename the {name_type} `{discouraged}`. Suggested names are: {replacements_text}. {ANOTHER_NAME}"
        ),
        help: String::new(),
    }
}

fn is_valid_identifier(name: &str) -> bool {
    valid_identifier_regex().is_match(name) && !is_typescript_reserved_word(name)
}

struct Variable {
    identifier: P<Node>,
    symbol: Option<P<Symbol>>,
    exported: bool,
    parameter: bool,
}

fn binding_identifiers(name: Option<P<Node>>, out: &mut Vec<P<Node>>) {
    let Some(name) = name else {
        return;
    };
    match name.kind() {
        Kind::Identifier => out.push(name),
        Kind::ObjectBindingPattern | Kind::ArrayBindingPattern => {
            for &element in name.elements() {
                if element.kind() == Kind::BindingElement {
                    binding_identifiers(element.name(), out);
                }
            }
        }
        _ => {}
    }
}

fn has_export_modifier(node: P<Node>) -> bool {
    ast::has_syntactic_modifier(node, ModifierFlags::Export)
}

fn collect_variables(checker: &mut Checker, file: P<SourceFile>) -> Vec<Variable> {
    fn add(
        checker: &mut Checker,
        identifier: Option<P<Node>>,
        exported: bool,
        parameter: bool,
        found: &mut Vec<Variable>,
    ) {
        let Some(identifier) = identifier else {
            return;
        };
        if identifier.kind() != Kind::Identifier {
            return;
        }
        let symbol = checker.get_symbol_at_location_exported(identifier);
        found.push(Variable { identifier, symbol, exported, parameter });
    }

    fn visit(checker: &mut Checker, node: P<Node>, found: &mut Vec<Variable>) {
        match node.kind() {
            Kind::VariableDeclaration => {
                if node.parent().is_none_or(|p| p.kind() != Kind::CatchClause) {
                    let mut names = Vec::new();
                    binding_identifiers(node.name(), &mut names);
                    let exported = node
                        .parent()
                        .and_then(|p| p.parent())
                        .is_some_and(has_export_modifier);
                    for name in names {
                        add(checker, Some(name), exported, false, found);
                    }
                }
            }
            Kind::Parameter => {
                if node.parent().is_none_or(|p| p.kind() != Kind::IndexSignature) {
                    let mut names = Vec::new();
                    binding_identifiers(node.name(), &mut names);
                    for name in names {
                        add(checker, Some(name), false, true, found);
                    }
                }
            }
            Kind::TypeParameter
            | Kind::FunctionExpression
            | Kind::ClassExpression
            | Kind::ImportClause
            | Kind::NamespaceImport
            | Kind::ImportSpecifier
            | Kind::ImportEqualsDeclaration => {
                add(checker, node.name(), false, false, found);
            }
            Kind::ModuleDeclaration
            | Kind::FunctionDeclaration
            | Kind::ClassDeclaration
            | Kind::InterfaceDeclaration
            | Kind::TypeAliasDeclaration
            | Kind::EnumDeclaration => {
                add(checker, node.name(), has_export_modifier(node), false, found);
            }
            Kind::CatchClause => {
                if let Some(declaration) = node.as_catch_clause().variable_declaration {
                    let mut names = Vec::new();
                    binding_identifiers(declaration.name(), &mut names);
                    for name in names {
                        add(checker, Some(name), false, false, found);
                    }
                }
            }
            _ => {}
        }
        node.for_each_child(&mut |child| {
            visit(checker, child, found);
            false
        });
    }

    let mut found = Vec::new();
    visit(checker, file.as_node(), &mut found);
    found.sort_by_key(|v| v.identifier.pos());
    found
}

fn references(checker: &mut Checker, file: P<SourceFile>, symbol: P<Symbol>) -> Vec<P<Node>> {
    fn visit(
        checker: &mut Checker,
        node: P<Node>,
        symbol: P<Symbol>,
        found: &mut Vec<P<Node>>,
    ) {
        if node.kind() == Kind::Identifier && symbol_of_identifier(checker, node) == Some(symbol) {
            found.push(node);
        }
        node.for_each_child(&mut |child| {
            visit(checker, child, symbol, found);
            false
        });
    }
    let mut found = Vec::new();
    visit(checker, file.as_node(), symbol, &mut found);
    found
}

fn is_internal_import(source: &str) -> bool {
    !source.contains("node_modules") && (source.starts_with('.') || source.starts_with('/'))
}

fn import_source(identifier: P<Node>) -> Option<&'static str> {
    let mut parent = identifier.parent();
    while let Some(p) = parent {
        if matches!(
            p.kind(),
            Kind::ImportDeclaration | Kind::VariableDeclaration | Kind::ImportEqualsDeclaration
        ) {
            break;
        }
        parent = p.parent();
    }
    let parent = parent?;
    if parent.kind() == Kind::ImportDeclaration {
        return Some(
            static_string_value(parent.as_import_declaration().module_specifier).unwrap_or(""),
        );
    }
    None
}

fn require_source(node: P<Node>) -> Option<&'static str> {
    if node.kind() != Kind::CallExpression {
        return None;
    }
    let call = node.as_call_expression();
    if call.question_dot_token().is_some() {
        return None;
    }
    let callee = call.expression;
    let args = call.arguments.nodes();
    if callee.kind() != Kind::Identifier || callee.text() != "require" || args.len() != 1 {
        return None;
    }
    static_string_value(args[0])
}

fn comment_attachment_parent(node: P<Node>) -> Option<P<Node>> {
    let parent = node.parent()?;
    if parent.kind() == Kind::VariableDeclarationList {
        return parent.parent();
    }
    Some(parent)
}

fn can_have_attached_comment(node: P<Node>) -> bool {
    match node.kind() {
        Kind::BinaryExpression => {
            ast::is_assignment_operator(node.as_binary_expression().operator_token.kind())
        }
        Kind::ExportAssignment
        | Kind::ExpressionStatement
        | Kind::MethodDeclaration
        | Kind::PropertyAssignment
        | Kind::ShorthandPropertyAssignment
        | Kind::PropertyDeclaration
        | Kind::PropertySignature
        | Kind::TypeAliasDeclaration
        | Kind::VariableDeclaration
        | Kind::VariableStatement => true,
        _ => false,
    }
}

fn last_token_before(file: P<SourceFile>, node: P<Node>) -> Option<Token> {
    tokens(file, 0, trimmed_range(file, node).pos).last().copied()
}

fn attached_comment(file: P<SourceFile>, node: P<Node>) -> Option<Token> {
    let mut commentable = node;
    let mut previous = last_token_before(file, commentable);
    while previous.is_none_or(|t| !t.is_comment())
        && let Some(next) = comment_attachment_parent(commentable)
        && can_have_attached_comment(next)
    {
        commentable = next;
        previous = last_token_before(file, commentable);
    }
    let previous = previous?;
    if !previous.is_comment() {
        return None;
    }
    let start = trimmed_range(file, commentable).pos;
    let between = &file.text()[previous.end as usize..start as usize];
    if between.bytes().filter(|&b| b == b'\n').count() > 1 {
        return None;
    }
    Some(previous)
}

fn has_jsdoc_param_comment(file: P<SourceFile>, function: Option<P<Node>>) -> bool {
    let Some(function) = function else {
        return false;
    };
    let Some(comment) = attached_comment(file, function) else {
        return false;
    };
    if comment.kind != Kind::MultiLineCommentTrivia {
        return false;
    }
    let raw = &file.text()[comment.pos as usize..comment.end as usize];
    let body = raw.strip_prefix("/*").unwrap_or(raw);
    let body = body.strip_suffix("*/").unwrap_or(body);
    body.trim_start_matches([' ', '\t', '\r', '\n']).starts_with('*')
        && jsdoc_param_regex().is_match(body)
}

fn should_check_import_name(v: &Variable, options: &PreparedOptions) -> bool {
    let identifier = v.identifier;
    let Some(parent) = identifier.parent() else {
        return true;
    };
    let mut is_default_or_namespace = false;
    let mut shorthand = false;
    match parent.kind() {
        Kind::ImportClause | Kind::NamespaceImport => {
            is_default_or_namespace = true;
        }
        Kind::ImportSpecifier => {
            let spec = parent.as_import_specifier();
            shorthand = spec.property_name().is_none();
            if let Some(prop) = spec.property_name()
                && prop.kind() == Kind::Identifier
                && prop.text() == "default"
            {
                is_default_or_namespace = true;
            }
        }
        _ => {}
    }
    let mut source = import_source(identifier);
    if parent.kind() == Kind::VariableDeclaration
        && parent.name() == Some(identifier)
        && let Some(init) = parent.as_variable_declaration().initializer()
        && let Some(required) = require_source(init)
    {
        is_default_or_namespace = true;
        source = Some(required);
    }
    let internal = source.is_some_and(is_internal_import);
    if is_default_or_namespace {
        if options.defaults == ImportCheck::Off {
            return false;
        }
        if options.defaults == ImportCheck::Internal && !internal {
            return false;
        }
    }
    if shorthand {
        if options.shorthands == ImportCheck::Off {
            return false;
        }
        if options.shorthands == ImportCheck::Internal && !internal {
            return false;
        }
    }
    true
}

fn rename_fixes(file: P<SourceFile>, identifiers: &[P<Node>], name: &str) -> Vec<Fix> {
    let mut fixes = Vec::with_capacity(identifiers.len());
    for &identifier in identifiers {
        let mut text = name.to_owned();
        if let Some(parent) = identifier.parent() {
            if parent.kind() == Kind::ImportSpecifier
                && parent.as_import_specifier().property_name().is_none()
            {
                text = format!("{} as {name}", identifier.text());
            } else if parent.kind() == Kind::ShorthandPropertyAssignment
                || (parent.kind() == Kind::BindingElement
                    && parent.as_binding_element().property_name().is_none()
                    && parent
                        .parent()
                        .is_some_and(|gp| gp.kind() == Kind::ObjectBindingPattern))
            {
                text = format!("{}: {name}", identifier.text());
            }
        }
        fixes.push(Fix { range: trimmed_range(file, identifier), text });
    }
    fixes
}

fn is_shorthand_pattern(identifier: P<Node>) -> bool {
    let Some(parent) = identifier.parent() else {
        return false;
    };
    parent.kind() == Kind::BindingElement
        && parent.as_binding_element().property_name().is_none()
        && parent.as_binding_element().initializer().is_none()
        && parent.parent().is_some_and(|gp| gp.kind() == Kind::ObjectBindingPattern)
}

fn filepath_base(path: &str) -> &str {
    path.rfind(['/', '\\']).map_or(path, |idx| &path[idx + 1..])
}

fn filepath_ext(name: &str) -> &str {
    match name.rfind('.') {
        Some(idx) if idx > 0 => &name[idx..],
        _ => "",
    }
}

fn report_filename(
    context: &mut RuleContext<'_>,
    file: P<SourceFile>,
    options: &PreparedOptions,
) {
    let filename = filepath_base(file.file_name());
    let extension = filepath_ext(filename);
    let stem = filename.strip_suffix(extension).unwrap_or(filename);
    let mut reps = name_replacements(stem, options);
    if reps.total == 0 {
        return;
    }
    for sample in &mut reps.samples {
        sample.push_str(extension);
    }
    let start = tsrs_scanner::skip_trivia(file.text(), 0);
    context.report_range(
        Range { pos: start, end: file.text().len() as u32 },
        build_message(filename, &reps, "filename"),
    );
}

fn report_range(file: P<SourceFile>, identifier: P<Node>) -> Range {
    let rng = trimmed_range(file, identifier);
    if let Some(parent) = identifier.parent()
        && matches!(parent.kind(), Kind::Parameter | Kind::VariableDeclaration)
        && parent.name() == Some(identifier)
        && let Some(type_node) = parent.type_node()
    {
        return Range { pos: rng.pos, end: trimmed_range(file, type_node).end };
    }
    rng
}

fn parameter_function(identifier: P<Node>) -> Option<P<Node>> {
    let mut current = identifier.parent();
    while let Some(node) = current {
        if ast::is_function_like(node) {
            return Some(node);
        }
        current = node.parent();
    }
    None
}

fn has_accessibility_modifier(parameter: P<Node>) -> bool {
    ast::has_syntactic_modifier(parameter, ModifierFlags::ParameterPropertyModifier)
}

fn is_identifier_name(name: &str) -> bool {
    tsrs_scanner::is_identifier_text(name, LanguageVariant::Standard)
}

fn scope_of_node(node: P<Node>) -> P<Node> {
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
        ) || is_function(ancestor)
        {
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
        return scope_of_node(parent);
    }
    scope_of_node(identifier)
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

#[derive(Default)]
struct FixerNameTracker {
    by_scope: FxHashMap<P<Node>, FxHashSet<String>>,
}

impl FixerNameTracker {
    fn used(&self, name: &str, scopes: &[P<Node>]) -> bool {
        scopes.iter().any(|scope| self.by_scope.get(scope).is_some_and(|set| set.contains(name)))
    }

    fn add(&mut self, name: &str, scopes: &[P<Node>]) {
        for &scope in scopes {
            self.by_scope.entry(scope).or_default().insert(name.to_owned());
        }
    }
}

struct NameIndex {
    file: P<SourceFile>,
    by_name: FxHashMap<&'static str, Vec<P<Node>>>,
    checked: bool,
}

impl NameIndex {
    fn new(file: P<SourceFile>) -> Self {
        Self { file, by_name: FxHashMap::default(), checked: false }
    }

    fn ensure_indexed(&mut self) {
        fn visit(node: P<Node>, by_name: &mut FxHashMap<&'static str, Vec<P<Node>>>) {
            if node.kind() == Kind::Identifier {
                let is_property = node.parent().is_some_and(|parent| {
                    matches!(
                        parent.kind(),
                        Kind::PropertyAccessExpression | Kind::PropertyAssignment
                    ) && parent.name() == Some(node)
                });
                if !is_property {
                    by_name.entry(node.text()).or_default().push(node);
                }
            }
            node.for_each_child(&mut |child| {
                visit(child, by_name);
                false
            });
        }
        if self.checked {
            return;
        }
        self.checked = true;
        visit(self.file.as_node(), &mut self.by_name);
    }

    fn is_unsafe(&mut self, candidate: &str, scopes: &[P<Node>], checker: &mut Checker) -> bool {
        if candidate == "arguments" {
            for &visible in scopes {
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
        for &visible in scopes {
            if checker
                .resolve_name_exported(
                    candidate,
                    visible,
                    SymbolFlags::Value | SymbolFlags::Type | SymbolFlags::Namespace,
                    false,
                )
                .is_some()
            {
                return true;
            }
        }
        self.ensure_indexed();
        let Some(identifiers) = self.by_name.get(candidate) else {
            return false;
        };
        for &identifier in identifiers {
            let symbol = symbol_of_identifier(checker, identifier);
            let scope = match symbol {
                Some(sym) if is_declared_by(sym, identifier) => declaration_scope(identifier),
                None => scope_of_node(identifier),
                Some(_) => continue,
            };
            if scopes.iter().any(|&visible| is_ancestor_or_self(scope, visible)) {
                return true;
            }
        }
        false
    }
}

struct Problem {
    node: P<Node>,
    message: RuleMessage,
    fixes: Vec<Fix>,
    suggestions: Vec<Suggestion>,
}

fn process_file(context: &mut RuleContext<'_>, options: &PreparedOptions) {
    let file = context.source_file;
    if options.filenames {
        report_filename(context, file, options);
    }
    if !options.variables {
        return;
    }
    let variables = collect_variables(context.checker, file);
    let mut fixer_names = FixerNameTracker::default();
    let mut collisions = NameIndex::new(file);
    let mut problems = Vec::new();
    let want_fixes = context.options.fix;
    let want_suggestions = context.options.fix_suggestions;

    for v in &variables {
        let name = v.identifier.text();
        if !should_check_import_name(v, options) {
            continue;
        }
        if !options.shorthand_properties && is_shorthand_pattern(v.identifier) {
            continue;
        }
        let mut reps = name_replacements(name, options);
        if reps.total == 0 {
            continue;
        }
        let identifiers = match v.symbol {
            Some(sym) => references(context.checker, file, sym),
            None => vec![v.identifier],
        };
        let mut scopes = Vec::with_capacity(identifiers.len() + 1);
        scopes.push(scope_of_node(v.identifier));
        for &identifier in &identifiers {
            scopes.push(scope_of_node(identifier));
        }
        let mut available = Vec::with_capacity(reps.samples.len());
        for sample in &reps.samples {
            let mut candidate = sample.clone();
            if !is_valid_identifier(&candidate) {
                candidate.push('_');
                if !is_valid_identifier(&candidate) {
                    continue;
                }
            }
            while collisions.is_unsafe(&candidate, &scopes, context.checker)
                || fixer_names.used(&candidate, &scopes)
            {
                candidate.push('_');
            }
            available.push(candidate);
        }
        if available.is_empty() {
            continue;
        }
        reps.samples = available;
        let msg = build_message(name, &reps, "variable");
        let can_rename = !v.exported
            && (!v.parameter
                || (!v.identifier.parent().is_some_and(has_accessibility_modifier)
                    && !has_jsdoc_param_comment(file, parameter_function(v.identifier))));
        let mut fixes = Vec::new();
        let mut suggestions = Vec::new();
        if reps.total == 1 && can_rename {
            let replacement = &reps.samples[0];
            fixer_names.add(replacement, &scopes);
            if want_fixes {
                fixes = rename_fixes(file, &identifiers, replacement);
            }
        } else if can_rename && reps.total > 1 && want_suggestions {
            for sample in &reps.samples {
                if !is_identifier_name(sample) {
                    continue;
                }
                suggestions.push(Suggestion {
                    message: RuleMessage {
                        id: MESSAGE_RENAME.into(),
                        description: format!("Rename to `{sample}`."),
                        help: String::new(),
                    },
                    fixes: rename_fixes(file, &identifiers, sample),
                });
            }
        }
        problems.push(Problem { node: v.identifier, message: msg, fixes, suggestions });
    }

    for p in problems {
        context.report_diagnostic(Diagnostic {
            range: Some(report_range(file, p.node)),
            message: p.message,
            fixes: p.fixes,
            suggestions: p.suggestions,
            ..Default::default()
        });
    }
}

impl Rule for UnicornNameReplacements {
    fn initialize(&mut self, context: &mut RuleContext<'_>) {
        process_file(context, &self.options);
    }

    fn listens_to(&self, _listener: Listener) -> bool {
        false
    }

    fn visit(&mut self, _listener: Listener, _node: P<Node>, _context: &mut RuleContext<'_>) {}
}
