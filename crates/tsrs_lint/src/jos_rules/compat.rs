//! Port of `J-Floor/tsgolint`'s `internal/rules/compat/compat.go`.
//!
//! Reports browser or ECMAScript APIs that the configured Chrome target does not support,
//! unless the build polyfills them.

use std::sync::{Arc, Mutex, OnceLock};

use regex::Regex;
use rustc_hash::{FxHashMap, FxHashSet};
use tsrs_ast::{Kind, Node, SourceFile};
use tsrs_core::P;
use tsrs_core::json::Value;

use super::compat_table::{BROWSER_GLOBAL_NAMES, CompatRow, GENERATED_ROWS};
use crate::protocol::{Range, RuleMessage};
use crate::rule::{Listener, Rule, RuleContext, trim_node_range};

const MESSAGE_ID: &str = "notSupported";
const INVALID_OPTIONS_ID: &str = "invalidOptions";

struct Target {
    version: String,
    added: [i32; 3],
}

struct Config {
    chrome: Target,
    polyfills: FxHashSet<String>,
    lint_all_es_apis: bool,
    ignore_conditional: bool,
}

pub struct Compat {
    config: Result<Config, String>,
}

impl Compat {
    pub fn new(options: &Value) -> Self {
        Self { config: parse_config(options) }
    }
}

impl Rule for Compat {
    fn initialize(&mut self, context: &mut RuleContext<'_>) {
        let cfg = match &self.config {
            Ok(cfg) => cfg,
            Err(err) => {
                context.report_range(
                    Range { pos: 0, end: 0 },
                    RuleMessage {
                        id: INVALID_OPTIONS_ID.into(),
                        description: format!("compat: invalid options: {err}"),
                        help: String::new(),
                    },
                );
                return;
            }
        };
        let rules = cached_rule_set(cfg);
        let mut checker = CompatChecker {
            source_file: context.source_file,
            cfg,
            rules: &rules,
            identifiers: FxHashSet::default(),
            errors: Vec::new(),
        };
        checker.check_file(context.source_file.as_node(), context);
    }

    fn listens_to(&self, _listener: Listener) -> bool {
        false
    }

    fn visit(&mut self, _listener: Listener, _node: P<Node>, _context: &mut RuleContext<'_>) {}
}

fn parse_config(options: &Value) -> Result<Config, String> {
    let empty = tsrs_core::json::JsonMap::default();
    let map = match options {
        Value::Null => &empty,
        Value::Object(map) => map,
        _ => return Err("options must be an object".into()),
    };

    let Some(Value::Object(targets)) = map.get("targets") else {
        return Err(
            r#"targets must be {"chrome": <version>}; no other browser is supported"#.into(),
        );
    };
    let Some(version) = targets.get("chrome") else {
        return Err(
            r#"targets must be {"chrome": <version>}; no other browser is supported"#.into(),
        );
    };
    if targets.len() != 1 {
        return Err(
            r#"targets must be {"chrome": <version>}; no other browser is supported"#.into(),
        );
    }
    let text = chrome_version_text(version)?;
    let Some(parsed) = coerce(&text) else {
        return Err(format!("chrome target {text:?} is not a version"));
    };

    let mut polyfills = FxHashSet::default();
    let mut es_all = false;
    if let Some(raw_polyfills) = map.get("polyfills") {
        match raw_polyfills {
            Value::Null => {}
            Value::Array(items) => {
                for item in items {
                    let Value::String(name) = item else {
                        return Err("polyfills entries must be strings".into());
                    };
                    if name == "es:all" {
                        es_all = true;
                    }
                    polyfills.insert(name.clone());
                }
            }
            _ => return Err("polyfills must be an array of strings".into()),
        }
    }

    let ignore_conditional = match map.get("ignoreConditionalChecks") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        _ => return Err("ignoreConditionalChecks must be a boolean".into()),
    };

    let mut lint_all = !es_all;
    if let Some(raw_lint_all) = map.get("lintAllEsApis") {
        match raw_lint_all {
            Value::Bool(true) => lint_all = true,
            Value::Null | Value::Bool(false) => {}
            _ => return Err("lintAllEsApis must be a boolean".into()),
        }
    }

    Ok(Config {
        chrome: Target { version: text, added: parsed },
        polyfills,
        lint_all_es_apis: lint_all,
        ignore_conditional,
    })
}

fn parse_float_prefix_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"^\s*[+-]?(\d+\.?\d*|\.\d+)([eE][+-]?\d+)?").expect("parse_float_prefix regex")
    })
}

fn version_pattern_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(\d+)(?:\.(\d+))?(?:\.(\d+))?").expect("version pattern regex"))
}

fn chrome_version_text(version: &Value) -> Result<String, String> {
    let number: f64 = match version {
        Value::Integer(n) => *n as f64,
        Value::Number(n) => *n,
        Value::String(v) => {
            let Some(m) = parse_float_prefix_re().find(v) else {
                return Err(format!("chrome target {v:?} is not a version"));
            };
            m.as_str()
                .trim()
                .parse::<f64>()
                .map_err(|_| format!("chrome target {v:?} is not a version"))?
        }
        other => return Err(format!("chrome target must be a version, got {other:?}")),
    };
    if number.is_nan() || number.is_infinite() {
        return Err(format!("chrome target {version:?} is not a version"));
    }
    let normalized = if number == 0.0 { 0.0 } else { number };
    Ok(format_float_go_f(normalized))
}

/// Formats a finite `f64` like Go's `strconv.FormatFloat(n, 'f', -1, 64)`.
fn format_float_go_f(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() < 1e15 {
        format!("{}", n as i64)
    } else {
        format!("{n}")
    }
}

fn coerce(s: &str) -> Option<[i32; 3]> {
    let caps = version_pattern_re().captures(s)?;
    let mut v = [0i32; 3];
    for (i, slot) in v.iter_mut().enumerate() {
        if let Some(m) = caps.get(i + 1) {
            *slot = m.as_str().parse::<i32>().ok()?;
        }
    }
    Some(v)
}

const fn at_least(current: [i32; 3], added: [i32; 3]) -> bool {
    if current[0] != added[0] {
        return current[0] > added[0];
    }
    if current[1] != added[1] {
        return current[1] > added[1];
    }
    current[2] >= added[2]
}

struct OrderedMap {
    keys: Vec<String>,
    rows: FxHashMap<String, &'static CompatRow>,
}

impl OrderedMap {
    fn new() -> Self {
        Self { keys: Vec::new(), rows: FxHashMap::default() }
    }

    fn set_if_absent(&mut self, key: String, row: &'static CompatRow) {
        if self.rows.contains_key(&key) {
            return;
        }
        self.rows.insert(key.clone(), row);
        self.keys.push(key);
    }

    fn get(&self, key: &str) -> Option<&'static CompatRow> {
        self.rows.get(key).copied()
    }

    fn find_casing(&self, object: &str, property: &str) -> Option<&'static CompatRow> {
        for key in &self.keys {
            let Some(dot) = key.find('.') else {
                continue;
            };
            if key[..dot].eq_ignore_ascii_case(object) && &key[dot + 1..] == property {
                return self.rows.get(key).copied();
            }
        }
        None
    }
}

struct RuleSet {
    call: OrderedMap,
    new_expression: OrderedMap,
    expression_statement: OrderedMap,
    member: OrderedMap,
    literal: OrderedMap,
}

fn fails(r: &CompatRow, t: &Target) -> bool {
    if let Some(caniuse) = r.caniuse {
        return caniuse.contains(&t.version.as_str());
    }
    r.never || !at_least(t.added, r.added)
}

fn build_rule_set(cfg: &Config) -> RuleSet {
    let mut calls = Vec::new();
    let mut news = Vec::new();
    let mut members = Vec::new();
    let mut literals = Vec::new();

    for r in GENERATED_ROWS {
        if r.es && !cfg.lint_all_es_apis {
            continue;
        }
        if !fails(r, &cfg.chrome) {
            continue;
        }
        match r.typ {
            "Call" => calls.push(r),
            "New" => news.push(r),
            "Member" => members.push(r),
            "Literal" => literals.push(r),
            _ => {}
        }
    }

    let mut call = OrderedMap::new();
    for &r in &calls {
        call.set_if_absent(r.object.to_owned(), r);
    }

    let mut new_expression = OrderedMap::new();
    for &r in &news {
        new_expression.set_if_absent(r.object.to_owned(), r);
    }

    let mut expression_statement = OrderedMap::new();
    for &r in members.iter().chain(calls.iter()) {
        expression_statement.set_if_absent(r.object.to_owned(), r);
    }

    let mut member = OrderedMap::new();
    for &r in members.iter().chain(calls.iter()).chain(news.iter()) {
        let key = if r.property.is_empty() {
            r.object.to_owned()
        } else {
            format!("{}.{}", r.object, r.property)
        };
        member.set_if_absent(r.id.to_owned(), r);
        member.set_if_absent(key, r);
    }

    let mut literal = OrderedMap::new();
    for &r in &literals {
        for &syntax in r.syntaxes {
            literal.set_if_absent(syntax.to_owned(), r);
        }
    }

    RuleSet { call, new_expression, expression_statement, member, literal }
}

#[derive(Clone, Eq, PartialEq, Hash)]
struct CacheKey {
    version: String,
    lint_all: bool,
}

fn rule_set_cache() -> &'static Mutex<FxHashMap<CacheKey, Arc<RuleSet>>> {
    static CACHE: OnceLock<Mutex<FxHashMap<CacheKey, Arc<RuleSet>>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(FxHashMap::default()))
}

fn cached_rule_set(cfg: &Config) -> Arc<RuleSet> {
    let key = CacheKey { version: cfg.chrome.version.clone(), lint_all: cfg.lint_all_es_apis };
    let mut cache = rule_set_cache().lock().expect("compat rule set cache");
    if let Some(set) = cache.get(&key) {
        return Arc::clone(set);
    }
    let set = Arc::new(build_rule_set(cfg));
    cache.insert(key, Arc::clone(&set));
    set
}

fn browser_global_set() -> &'static FxHashSet<&'static str> {
    static SET: OnceLock<FxHashSet<&'static str>> = OnceLock::new();
    SET.get_or_init(|| BROWSER_GLOBAL_NAMES.iter().copied().collect())
}

struct Pending {
    node: P<Node>,
    name: String,
    message: String,
}

struct CompatChecker<'a> {
    source_file: P<SourceFile>,
    cfg: &'a Config,
    rules: &'a RuleSet,
    identifiers: FxHashSet<&'static str>,
    errors: Vec<Pending>,
}

impl CompatChecker<'_> {
    fn handle(&mut self, node: P<Node>, r: &'static CompatRow, name: &str) {
        if !self.cfg.ignore_conditional && inside_if(node) {
            return;
        }
        self.record(node, r, name);
    }

    fn record(&mut self, node: P<Node>, r: &'static CompatRow, name: &str) {
        if self.cfg.polyfills.contains(r.id) || self.cfg.polyfills.contains(r.object) {
            return;
        }
        self.errors.push(Pending {
            node,
            name: name.to_owned(),
            message: format!("{} is not supported in Chrome {}", r.name, self.cfg.chrome.version),
        });
    }

    fn on_call(&mut self, node: P<Node>) {
        let name = ident_text(unparen(node.as_call_expression().expression));
        if name.is_empty() {
            return;
        }
        if let Some(r) = self.rules.call.get(name) {
            self.handle(node, r, name);
        }
    }

    fn on_new(&mut self, node: P<Node>) {
        let name = ident_text(unparen(node.as_new_expression().expression));
        if name.is_empty() {
            return;
        }
        if let Some(r) = self.rules.new_expression.get(name) {
            self.handle(node, r, name);
        }
    }

    fn on_expression_statement(&mut self, node: P<Node>) {
        let name = ident_text(unparen(node.as_expression_statement().expression));
        if name.is_empty() {
            return;
        }
        if let Some(r) = self.rules.expression_statement.get(name) {
            self.handle(node, r, name);
        }
    }

    fn on_member(&mut self, node: P<Node>) {
        let object = unparen(object_of(node));
        let object_name = ident_text(object);
        if object_name.is_empty() || object_name == "window" || object_name == "globalThis" {
            let mut chain = member_chain(node);
            if matches!(chain.first().copied(), Some("window" | "globalThis")) {
                chain.remove(0);
            }
            let joined = chain.join(".");
            if let Some(r) = self.rules.member.get(&joined) {
                self.handle(node, r, object_name);
            }
            return;
        }
        let property = member_property_name(node);
        if property.is_empty() {
            return;
        }
        let is_browser_global = browser_global_set().contains(object_name);
        let dotted = format!("{object_name}.{property}");
        let mut row = self
            .rules
            .member
            .get(&dotted)
            .or_else(|| self.rules.member.get(object_name));
        if row.is_none() && is_browser_global {
            row = self.rules.member.find_casing(object_name, property);
        }
        if let Some(r) = row
            && !is_browser_global
            && r.object != object_name
        {
            row = None;
        }
        if let Some(r) = row {
            self.handle(node, r, object_name);
        }
    }

    fn on_literal(&mut self, node: P<Node>) {
        let mut is_regexp = node.kind() == Kind::RegularExpressionLiteral;
        if !is_regexp
            && let Some(parent) = es_parent(node)
        {
            is_regexp = match parent.kind() {
                Kind::CallExpression => {
                    ident_text(unparen(parent.as_call_expression().expression)) == "RegExp"
                }
                Kind::NewExpression => {
                    ident_text(unparen(parent.as_new_expression().expression)) == "RegExp"
                }
                _ => false,
            };
        }
        if !is_regexp {
            return;
        }
        let text = self.source_text(node);
        for syntax in &self.rules.literal.keys {
            if text.contains(syntax.as_str()) {
                if let Some(r) = self.rules.literal.get(syntax) {
                    self.record(node, r, "Literal");
                }
                return;
            }
        }
    }

    fn check_file(&mut self, root: P<Node>, context: &mut RuleContext<'_>) {
        walk(root, &mut |node| {
            if node.kind() == Kind::Identifier && identifier_declares(node) {
                self.identifiers.insert(node.text());
            }
        });
        walk(root, &mut |node| match node.kind() {
            Kind::CallExpression => self.on_call(node),
            Kind::NewExpression => self.on_new(node),
            Kind::ExpressionStatement => self.on_expression_statement(node),
            Kind::PropertyAccessExpression | Kind::ElementAccessExpression => self.on_member(node),
            Kind::StringLiteral | Kind::RegularExpressionLiteral => self.on_literal(node),
            _ => {}
        });
        for err in &self.errors {
            if !err.name.is_empty() && self.identifiers.contains(err.name.as_str()) {
                continue;
            }
            context.report_node(
                err.node,
                RuleMessage {
                    id: MESSAGE_ID.into(),
                    description: err.message.clone(),
                    help: String::new(),
                },
            );
        }
    }

    fn source_text(&self, node: P<Node>) -> &'static str {
        let range = trim_node_range(self.source_file, node);
        &self.source_file.text()[range.pos as usize..range.end as usize]
    }
}

fn walk(node: P<Node>, visit: &mut impl FnMut(P<Node>)) {
    visit(node);
    node.for_each_child(&mut |child| {
        walk(child, visit);
        false
    });
}

fn identifier_declares(id: P<Node>) -> bool {
    let Some(parent) = es_parent(id) else {
        return false;
    };
    match parent.kind() {
        Kind::PropertyAssignment
        | Kind::ClassDeclaration
        | Kind::ImportClause
        | Kind::ImportSpecifier => true,
        Kind::ShorthandPropertyAssignment => {
            let sp = parent.as_shorthand_property_assignment();
            sp.name() == id || sp.object_assignment_initializer().is_none()
        }
        Kind::ComputedPropertyName => {
            let Some(owner) = parent.parent() else {
                return false;
            };
            match owner.kind() {
                Kind::PropertyAssignment | Kind::BindingElement => true,
                Kind::MethodDeclaration | Kind::GetAccessor | Kind::SetAccessor => {
                    owner.parent().is_some_and(|p| p.kind() == Kind::ObjectLiteralExpression)
                }
                _ => false,
            }
        }
        Kind::BindingElement => {
            let be = parent.as_binding_element();
            if parent.parent().is_none_or(|p| p.kind() != Kind::ObjectBindingPattern)
                || be.dot_dot_dot_token().is_some()
            {
                return false;
            }
            if be.property_name() == Some(id) {
                return true;
            }
            if be.initializer() == Some(id) {
                return false;
            }
            be.property_name().is_none() || be.initializer().is_none()
        }
        Kind::Parameter => {
            let p = parent.as_parameter_declaration();
            let Some(fn_node) = parent.parent() else {
                return false;
            };
            p.dot_dot_dot_token().is_none()
                && p.initializer().is_none()
                && p.name() == id
                && fn_node.kind() == Kind::FunctionDeclaration
                && fn_node.body().is_some()
        }
        Kind::FunctionDeclaration => parent.body().is_some(),
        Kind::ExpressionWithTypeArguments => {
            let Some(heritage) = parent.parent() else {
                return false;
            };
            heritage.kind() == Kind::HeritageClause
                && heritage.as_heritage_clause().token == Kind::ExtendsKeyword
                && heritage.parent().is_some_and(|p| p.kind() == Kind::ClassDeclaration)
        }
        Kind::VariableDeclaration => {
            parent.parent().is_none_or(|p| p.kind() != Kind::CatchClause)
        }
        Kind::MethodDeclaration | Kind::GetAccessor | Kind::SetAccessor => {
            parent.parent().is_some_and(|p| p.kind() == Kind::ObjectLiteralExpression)
        }
        _ => false,
    }
}

fn inside_if(node: P<Node>) -> bool {
    let mut parent = node.parent();
    while let Some(p) = parent {
        if p.kind() == Kind::IfStatement {
            return true;
        }
        parent = p.parent();
    }
    false
}

fn unparen(mut node: P<Node>) -> P<Node> {
    while node.kind() == Kind::ParenthesizedExpression {
        node = node.as_parenthesized_expression().expression();
    }
    node
}

fn es_parent(node: P<Node>) -> Option<P<Node>> {
    let mut p = node.parent();
    while let Some(curr) = p {
        if curr.kind() != Kind::ParenthesizedExpression {
            return Some(curr);
        }
        p = curr.parent();
    }
    None
}

fn ident_text(node: P<Node>) -> &'static str {
    if node.kind() == Kind::Identifier { node.text() } else { "" }
}

fn object_of(node: P<Node>) -> P<Node> {
    if node.kind() == Kind::PropertyAccessExpression {
        node.as_property_access_expression().expression
    } else {
        node.as_element_access_expression().expression
    }
}

fn member_property_name(node: P<Node>) -> &'static str {
    if node.kind() == Kind::PropertyAccessExpression {
        ident_text(node.as_property_access_expression().name())
    } else {
        ident_text(unparen(node.as_element_access_expression().argument_expression))
    }
}

fn member_chain(node: P<Node>) -> Vec<&'static str> {
    let object = unparen(object_of(node));
    let mut chain = match object.kind() {
        Kind::CallExpression => node_chain(unparen(object.as_call_expression().expression)),
        Kind::NewExpression => node_chain(unparen(object.as_new_expression().expression)),
        Kind::ArrayLiteralExpression => vec!["Array"],
        Kind::StringLiteral => vec!["String"],
        _ => node_chain(object),
    };
    chain.push(member_property_name(node));
    chain
}

fn node_chain(node: P<Node>) -> Vec<&'static str> {
    if matches!(node.kind(), Kind::PropertyAccessExpression | Kind::ElementAccessExpression) {
        member_chain(node)
    } else {
        vec![ident_text(node)]
    }
}
