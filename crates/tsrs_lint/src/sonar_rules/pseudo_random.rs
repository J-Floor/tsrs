//! Port of `SonarJS` rule `pseudo-random` (S2245) from `internal/rules/pseudo_random`.

use rustc_hash::FxHashMap;
use tsrs_ast::{self as ast, Kind, ModifierFlags, Node, SourceFile};
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};
use crate::sonar_rules::shared as sonar;

const CRYPTO_MODULES: &[&str] = &[
    "crypto",
    "node:crypto",
    "jsonwebtoken",
    "jose",
    "passport",
    "express-session",
    "cookie-session",
    "crypto-js",
    "node-forge",
    "tweetnacl",
    "sjcl",
    "jsrsasign",
    "elliptic",
    "bcrypt",
    "bcryptjs",
    "argon2",
    "scrypt",
    "pbkdf2",
    "jws",
    "jwt-simple",
    "express-jwt",
    "otplib",
    "speakeasy",
    "next-auth",
];

const CRYPTO_PREFIXES: &[&str] = &["@noble/", "@aws-crypto/", "@auth/"];

const SECURITY_KEYWORDS: &[&str] = &[
    "aes",
    "asymmetric",
    "auth",
    "certificate",
    "chacha20",
    "cipher",
    "crypto",
    "cryptography",
    "decrypt",
    "ecc",
    "encrypt",
    "encryption",
    "hmac",
    "insecurerandom",
    "iv",
    "nonce",
    "password",
    "pbkdf2",
    "poly1305",
    "randombytes",
    "rsa",
    "salt",
    "scrypt",
    "secret",
    "secure",
    "security",
    "sessionid",
    "signature",
    "token",
    "verify",
];

fn build_safe_generator_message() -> RuleMessage {
    RuleMessage {
        id: "safeGenerator".into(),
        description: "Make sure that using this pseudorandom number generator is safe here.".into(),
        help: String::new(),
    }
}

fn is_security_keyword(word: &str) -> bool {
    SECURITY_KEYWORDS.contains(&word)
}

/// `import x from 'crypto-js/aes'` counts as `'crypto-js'`; `'@scope/pkg/sub'` as `'@scope/pkg'`.
fn package_name(module_name: &str) -> &str {
    if module_name.starts_with('@') {
        if let Some(first_slash) = module_name.find('/') {
            let rest = &module_name[first_slash + 1..];
            if let Some(second_slash) = rest.find('/') {
                return &module_name[..first_slash + 1 + second_slash];
            }
        }
        return module_name;
    }
    module_name.split('/').next().unwrap_or(module_name)
}

fn is_crypto_module(module_name: &str) -> bool {
    CRYPTO_MODULES.contains(&module_name)
        || CRYPTO_MODULES.contains(&package_name(module_name))
        || CRYPTO_PREFIXES.iter().any(|&prefix| module_name.starts_with(prefix))
}

/// Splits `camelCase`/`snake_case` names into lowercase words. A word matches a keyword when the
/// word itself, its letters-only parts (`aes256` -> `aes`, while `pbkdf2` still matches whole), or
/// the word joined with the previous one match, so `sessionId` matches `sessionid` and
/// `randomBytes` matches `randombytes`.
fn has_keyword(identifier: &str) -> bool {
    let bytes = identifier.as_bytes();
    let mut spaced = Vec::with_capacity(bytes.len() + 4);
    for (i, &cur) in bytes.iter().enumerate() {
        if i > 0 {
            let prev = bytes[i - 1];
            if ((prev.is_ascii_lowercase() || prev.is_ascii_digit()) && cur.is_ascii_uppercase())
                || (prev.is_ascii_uppercase()
                    && cur.is_ascii_uppercase()
                    && bytes.get(i + 1).is_some_and(u8::is_ascii_lowercase))
            {
                spaced.push(b' ');
            }
        }
        spaced.push(cur);
    }
    let spaced_str = String::from_utf8(spaced).unwrap_or_else(|_| identifier.to_owned());
    let lowered = spaced_str.to_lowercase();
    let words: Vec<&str> = lowered
        .split(|c: char| !(c.is_ascii_lowercase() || c.is_ascii_digit()))
        .filter(|s| !s.is_empty())
        .collect();
    for (i, &word) in words.iter().enumerate() {
        if is_security_keyword(word) {
            return true;
        }
        if word.split(|c: char| c.is_ascii_digit()).filter(|s| !s.is_empty()).any(is_security_keyword)
        {
            return true;
        }
        if i > 0 {
            let mut joined = String::with_capacity(words[i - 1].len() + word.len());
            joined.push_str(words[i - 1]);
            joined.push_str(word);
            if is_security_keyword(&joined) {
                return true;
            }
        }
    }
    false
}

fn is_ts_wrapper(node: P<Node>) -> bool {
    matches!(
        node.kind(),
        Kind::AsExpression
            | Kind::SatisfiesExpression
            | Kind::NonNullExpression
            | Kind::TypeAssertionExpression
    )
}

fn is_method_like(node: P<Node>) -> bool {
    matches!(
        node.kind(),
        Kind::MethodDeclaration | Kind::GetAccessor | Kind::SetAccessor | Kind::Constructor
    )
}

fn is_class(node: P<Node>) -> bool {
    matches!(node.kind(), Kind::ClassDeclaration | Kind::ClassExpression)
}

/// `ESTree` `FunctionDeclaration`, `FunctionExpression` or `ArrowFunctionExpression`.
fn is_estree_function(node: P<Node>) -> bool {
    match node.kind() {
        Kind::FunctionExpression | Kind::ArrowFunction => true,
        Kind::FunctionDeclaration
        | Kind::MethodDeclaration
        | Kind::GetAccessor
        | Kind::SetAccessor
        | Kind::Constructor => node.body().is_some(),
        _ => false,
    }
}

/// A destructuring default (`[a = f] = x`, `({ a: b = f } = x)`) is an `ESTree` `AssignmentPattern`.
fn is_pattern_default(node: P<Node>) -> bool {
    if node.kind() != Kind::BinaryExpression
        || node.as_binary_expression().operator_token.kind() != Kind::EqualsToken
    {
        return false;
    }
    let Some(parent) = node.parent() else {
        return false;
    };
    match parent.kind() {
        Kind::ArrayLiteralExpression => sonar::is_destructuring_pattern(parent),
        Kind::PropertyAssignment => {
            parent.initializer() == Some(node)
                && parent.parent().is_some_and(sonar::is_destructuring_pattern)
        }
        _ => false,
    }
}

fn is_assignment_expression(node: P<Node>) -> bool {
    sonar::is_assignment_expression(node) && !is_pattern_default(node)
}

fn key_node(name: Option<P<Node>>) -> Option<P<Node>> {
    let name = name?;
    if name.kind() == Kind::ComputedPropertyName {
        name.expression().map(sonar::unparen)
    } else {
        Some(name)
    }
}

/// `ESTree` parent, also skipping the TS-only nodes `TemplateSpan` and `ComputedPropertyName`.
fn es_parent(node: P<Node>) -> Option<P<Node>> {
    let mut parent = node.parent();
    while let Some(p) = parent {
        if !matches!(
            p.kind(),
            Kind::ParenthesizedExpression | Kind::TemplateSpan | Kind::ComputedPropertyName
        ) {
            return Some(p);
        }
        parent = p.parent();
    }
    None
}

/// Wrappers and expression nodes that may sit between a function and the variable/property
/// receiving its result.
fn is_pass_through(node: P<Node>) -> bool {
    match node.kind() {
        Kind::CallExpression => node.expression().is_some_and(|e| e.kind() != Kind::ImportKeyword),
        Kind::NewExpression
        | Kind::PropertyAccessExpression
        | Kind::ElementAccessExpression
        | Kind::SpreadElement
        | Kind::SpreadAssignment
        | Kind::AwaitExpression
        | Kind::ConditionalExpression
        | Kind::TemplateExpression
        | Kind::TypeOfExpression
        | Kind::VoidExpression
        | Kind::DeleteExpression => true,
        Kind::ArrayLiteralExpression => sonar::is_array_expression(node),
        Kind::BinaryExpression => !is_assignment_expression(node) && !is_pattern_default(node),
        Kind::PrefixUnaryExpression => {
            !matches!(
                node.as_prefix_unary_expression().operator,
                Kind::PlusPlusToken | Kind::MinusMinusToken
            )
        }
        _ => is_ts_wrapper(node),
    }
}

/// The name a function is directly bound to (`const f = () => {}`, `{ f: () => {} }`).
fn direct_binding(fn_node: P<Node>) -> Option<P<Node>> {
    let mut child = fn_node;
    let mut parent = sonar::estree_parent(fn_node);
    while let Some(p) = parent
        && is_ts_wrapper(p)
    {
        child = p;
        parent = sonar::estree_parent(p);
    }
    let parent = parent?;
    match parent.kind() {
        Kind::VariableDeclaration => {
            if sonar::init(parent) == Some(child) {
                parent.name()
            } else {
                None
            }
        }
        Kind::BinaryExpression => {
            let binary = parent.as_binary_expression();
            if is_assignment_expression(parent) && sonar::unparen(binary.right()) == child {
                Some(sonar::unparen(binary.left))
            } else {
                None
            }
        }
        Kind::PropertyAssignment => {
            if parent.initializer().map(sonar::unparen) == Some(child) {
                key_node(parent.name())
            } else {
                None
            }
        }
        Kind::PropertyDeclaration => {
            if ast::has_syntactic_modifier(parent, ModifierFlags::Accessor)
                || parent.initializer().map(sonar::unparen) != Some(child)
            {
                None
            } else {
                key_node(parent.name())
            }
        }
        _ => None,
    }
}

/// The name receiving the function or its result.
fn naming_target(fn_node: P<Node>) -> Option<P<Node>> {
    if is_method_like(fn_node) {
        return key_node(fn_node.name());
    }
    let mut parent = es_parent(fn_node);
    while let Some(p) = parent
        && is_pass_through(p)
    {
        parent = es_parent(p);
    }
    let parent = parent?;
    match parent.kind() {
        Kind::VariableDeclaration => parent.name(),
        Kind::BinaryExpression => {
            if is_assignment_expression(parent) {
                Some(sonar::unparen(parent.as_binary_expression().left))
            } else {
                None
            }
        }
        Kind::PropertyAssignment => key_node(parent.name()),
        Kind::MethodDeclaration | Kind::GetAccessor | Kind::SetAccessor | Kind::Constructor => {
            if ast::has_syntactic_modifier(parent, ModifierFlags::Abstract) {
                None
            } else {
                key_node(parent.name())
            }
        }
        Kind::PropertyDeclaration => {
            if ast::has_syntactic_modifier(parent, ModifierFlags::Accessor) {
                None
            } else {
                key_node(parent.name())
            }
        }
        _ => None,
    }
}

/// Reports `ESTree` `JSXIdentifier` tokens: tag names, their member parts, and attribute names.
fn is_jsx_name(node: P<Node>) -> bool {
    let Some(parent) = node.parent() else {
        return false;
    };
    match parent.kind() {
        Kind::JsxAttribute => return parent.name() == Some(node),
        Kind::JsxNamespacedName => return true,
        _ => {}
    }
    let mut top = node;
    while let Some(p) = top.parent()
        && p.kind() == Kind::PropertyAccessExpression
    {
        top = p;
    }
    ast::is_jsx_tag_name(top)
}

#[derive(Clone, Copy, Debug)]
struct Span {
    start: u32,
    end: u32,
}

#[derive(Clone, Debug)]
struct Token {
    start: u32,
    end: u32,
    value: String,
}

fn start_of(text: &str, node: P<Node>) -> u32 {
    tsrs_scanner::skip_trivia(text, node.pos().expect_source("node pos"))
}

fn end_of(node: P<Node>) -> u32 {
    node.end().expect_source("node end")
}

/// `ESTree` range of the function-like node (a method's `FunctionExpression` starts after its key
/// and modifiers).
fn function_range(text: &str, fn_node: P<Node>) -> Span {
    let mut start = start_of(text, fn_node);
    if is_method_like(fn_node) {
        if let Some(modifiers) = fn_node.modifiers()
            && let Some(&last_mod) = modifiers.nodes().last()
        {
            start = start.max(end_of(last_mod));
        }
        if let Some(name) = fn_node.name() {
            start = start.max(end_of(name));
        }
    }
    Span { start, end: end_of(fn_node) }
}

/// The range of a node holding a name; the `ESTree` id of a declarator includes its type annotation.
fn name_range(text: &str, target: P<Node>) -> Span {
    let mut end = end_of(target);
    if let Some(parent) = target.parent()
        && parent.kind() == Kind::VariableDeclaration
        && parent.name() == Some(target)
        && let Some(ty) = sonar::estree_type_annotation(parent.type_node())
    {
        end = end_of(ty);
    }
    Span { start: start_of(text, target), end }
}

/// Range of an outermost function, including the name it is bound to.
fn function_like_span(text: &str, child: P<Node>) -> Option<Span> {
    let (function_span, binding) = match child.kind() {
        Kind::FunctionDeclaration => {
            child.body()?;
            (function_range(text, child), direct_binding(child))
        }
        Kind::FunctionExpression | Kind::ArrowFunction => {
            (function_range(text, child), direct_binding(child))
        }
        Kind::MethodDeclaration | Kind::GetAccessor | Kind::SetAccessor | Kind::Constructor => {
            let parent = child.parent()?;
            if is_class(parent) {
                if ast::has_syntactic_modifier(child, ModifierFlags::Abstract) {
                    return None;
                }
                return Some(Span { start: start_of(text, child), end: end_of(child) });
            }
            if parent.kind() != Kind::ObjectLiteralExpression {
                return None;
            }
            child.body()?;
            (function_range(text, child), key_node(child.name()))
        }
        _ => return None,
    };
    let binding_start = binding.map_or(function_span.start, |b| start_of(text, b));
    Some(Span { start: binding_start.min(function_span.start), end: function_span.end })
}

fn collect_nested_function_ranges(node: P<Node>, text: &str, ranges: &mut Vec<Span>) {
    node.for_each_child(&mut |child| {
        if let Some(function_span) = function_like_span(text, child) {
            ranges.push(function_span);
        } else {
            collect_nested_function_ranges(child, text, ranges);
        }
        false
    });
}

fn nested_function_ranges(text: &str, scope: P<Node>) -> Vec<Span> {
    let mut ranges = Vec::new();
    collect_nested_function_ranges(scope, text, &mut ranges);
    ranges.sort_by_key(|r| r.start);
    ranges
}

fn collect_identifier_tokens(node: P<Node>, text: &str, tokens: &mut Vec<Token>) {
    if matches!(node.kind(), Kind::Identifier | Kind::PrivateIdentifier) {
        if !is_jsx_name(node) {
            let start = start_of(text, node);
            let end = end_of(node);
            tokens.push(Token {
                start,
                end,
                value: text[start as usize..end as usize].to_owned(),
            });
        }
        return;
    }
    node.for_each_child(&mut |child| {
        collect_identifier_tokens(child, text, tokens);
        false
    });
}

#[derive(Default)]
pub struct PseudoRandom {
    has_crypto_import: Option<bool>,
    tokens: Vec<Token>,
    tokens_built: bool,
    local_cache: FxHashMap<P<Node>, bool>,
    header_cache: FxHashMap<P<Node>, bool>,
    naming_cache: FxHashMap<P<Node>, bool>,
}

impl PseudoRandom {
    fn imports_crypto(&mut self, ctx: &mut RuleContext<'_>) -> bool {
        if let Some(cached) = self.has_crypto_import {
            return cached;
        }
        let result = sonar::get_current_file_module_references(ctx)
            .iter()
            .any(|module_name| is_crypto_module(module_name));
        self.has_crypto_import = Some(result);
        result
    }

    fn ensure_tokens(&mut self, file: P<SourceFile>) {
        if self.tokens_built {
            return;
        }
        self.tokens_built = true;
        let text = file.text();
        file.as_node().for_each_child(&mut |child| {
            collect_identifier_tokens(child, text, &mut self.tokens);
            false
        });
        self.tokens.sort_by_key(|t| t.start);
    }

    fn first_token_from(&mut self, file: P<SourceFile>, start: u32) -> usize {
        self.ensure_tokens(file);
        self.tokens.partition_point(|t| t.start < start)
    }

    /// Identifiers in `range`, nested functions included (used for headers and naming targets).
    fn scan_range(&mut self, file: P<SourceFile>, range: Span) -> bool {
        let start_idx = self.first_token_from(file, range.start);
        for tok in &self.tokens[start_idx..] {
            if tok.start >= range.end {
                break;
            }
            if tok.end <= range.end && has_keyword(&tok.value) {
                return true;
            }
        }
        false
    }

    /// Identifiers of `scope` itself; nested functions are other scopes and are skipped.
    fn scan_local(&mut self, file: P<SourceFile>, scope: P<Node>) -> bool {
        let text = file.text();
        let scope_range = if scope.kind() == Kind::SourceFile {
            Span { start: 0, end: text.len() as u32 }
        } else {
            function_range(text, scope)
        };
        let skipped = nested_function_ranges(text, scope);
        let mut next = 0usize;
        let start_idx = self.first_token_from(file, scope_range.start);
        for tok in &self.tokens[start_idx..] {
            if tok.start >= scope_range.end {
                break;
            }
            if tok.end > scope_range.end {
                continue;
            }
            while next < skipped.len() && skipped[next].end <= tok.start {
                next += 1;
            }
            let in_nested_function = next < skipped.len() && skipped[next].start <= tok.start;
            if !in_nested_function && has_keyword(&tok.value) {
                return true;
            }
        }
        false
    }

    fn local_has_keyword(&mut self, file: P<SourceFile>, scope: P<Node>) -> bool {
        if let Some(&result) = self.local_cache.get(&scope) {
            return result;
        }
        let result = self.scan_local(file, scope);
        self.local_cache.insert(scope, result);
        result
    }

    fn target_has_keyword(&mut self, file: P<SourceFile>, target: P<Node>) -> bool {
        if let Some(&result) = self.naming_cache.get(&target) {
            return result;
        }
        let range = name_range(file.text(), target);
        let result = self.scan_range(file, range);
        self.naming_cache.insert(target, result);
        result
    }

    fn name_has_keyword(&mut self, file: P<SourceFile>, fn_node: P<Node>) -> bool {
        naming_target(fn_node).is_some_and(|target| self.target_has_keyword(file, target))
    }

    /// Name and parameters only, so an anonymous module wrapper (IIFE/AMD) does not pull the whole
    /// file in.
    fn header_has_keyword(&mut self, file: P<SourceFile>, fn_node: P<Node>) -> bool {
        if let Some(&result) = self.header_cache.get(&fn_node) {
            return result;
        }
        let result = fn_node.body().is_some_and(|body| {
            let text = file.text();
            let range = Span { start: function_range(text, fn_node).start, end: start_of(text, body) };
            self.scan_range(file, range)
        });
        self.header_cache.insert(fn_node, result);
        result
    }

    /// Names of enclosing classes, e.g. `InsecureRandomService` around its methods.
    fn class_name_has_keyword(&mut self, file: P<SourceFile>, node: P<Node>) -> bool {
        for cls in sonar::ancestors_chain(node, &[]) {
            if !is_class(cls) {
                continue;
            }
            let target = cls.name().or_else(|| naming_target(cls));
            if target.is_some_and(|t| self.target_has_keyword(file, t)) {
                return true;
            }
        }
        false
    }

    fn is_security_context(&mut self, ctx: &mut RuleContext<'_>, node: P<Node>) -> bool {
        if self.imports_crypto(ctx) {
            return true;
        }
        let file = ctx.source_file;
        let mut functions = Vec::new();
        let mut child = node;
        for ancestor in sonar::ancestors_chain(node, &[]) {
            if is_estree_function(ancestor)
                && (!is_method_like(ancestor)
                    || (ancestor.name() != Some(child) && !ast::is_modifier_like(child)))
            {
                functions.push(ancestor);
            }
            child = ancestor;
        }
        let in_scope = if let Some(&inner) = functions.first() {
            self.local_has_keyword(file, inner)
                || self.name_has_keyword(file, inner)
                || functions[1..]
                    .iter()
                    .any(|&f| self.header_has_keyword(file, f) || self.name_has_keyword(file, f))
        } else {
            self.local_has_keyword(file, file.as_node())
        };
        in_scope || self.class_name_has_keyword(file, node)
    }
}

impl Rule for PseudoRandom {
    fn initialize(&mut self, _ctx: &mut RuleContext<'_>) {
        self.has_crypto_import = None;
        self.tokens.clear();
        self.tokens_built = false;
        self.local_cache.clear();
        self.header_cache.clear();
        self.naming_cache.clear();
    }

    fn listens_to(&self, listener: Listener) -> bool {
        matches!(listener, Listener::Enter(Kind::CallExpression))
    }

    fn visit(&mut self, _listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        if node.expression().is_some_and(|e| e.kind() == Kind::ImportKeyword) {
            return;
        }
        if sonar::get_fully_qualified_name(ctx, node).as_deref() == Some("Math.random")
            && self.is_security_context(ctx, node)
        {
            ctx.report_node(node, build_safe_generator_message());
        }
    }
}
