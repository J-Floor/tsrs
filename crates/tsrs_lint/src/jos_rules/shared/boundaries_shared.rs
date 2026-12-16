//! Port of `J-Floor/tsgolint`'s `internal/rules/boundaries_shared` package.
//!
//! Holds the checker-free core of the boundaries rules: option parsing, micromatch-style glob
//! matching with captures, element and file description, policy evaluation, and violation
//! messages matching `eslint-plugin-boundaries` (`@boundaries/policies`).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, OnceLock};

use regex::Regex;
use rustc_hash::FxHashMap;
use tsrs_core::json::{JsonMap, Value};

use super::thin_view_scope::{clean_path, is_abs_path, rel_path};

pub const ORIGIN_LOCAL: &str = "local";
pub const ORIGIN_EXTERNAL: &str = "external";
pub const ORIGIN_CORE: &str = "core";

const NO_RULE_MESSAGE: &str = "There is no policy allowing dependencies";
const MESSAGE_ISSUES_LINK: &str = "Not able to create a message for this violation. Please report this at: https://github.com/javierbrea/eslint-plugin-boundaries/issues";

#[derive(Clone, Debug, Default)]
pub struct Element {
    pub element_type: String,
    pub pattern: Vec<String>,
    pub capture: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct FileRule {
    pub category: String,
    pub pattern: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct ElementSelector {
    pub element_type: Vec<String>,
    pub captured: Option<BTreeMap<String, String>>,
    pub is_unknown: Option<bool>,
}

#[derive(Clone, Debug, Default)]
pub struct FileSelector {
    pub categories: Vec<String>,
    pub is_unknown: Option<bool>,
}

#[derive(Clone, Debug, Default)]
pub struct ModuleSelector {
    pub origin: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub struct Selector {
    pub element: Option<ElementSelector>,
    pub file: Option<FileSelector>,
    pub module: Option<ModuleSelector>,
}

#[derive(Clone, Debug, Default)]
pub struct Entry {
    pub to: Selector,
}

#[derive(Clone, Debug, Default)]
pub struct Policy {
    pub from: Vec<Selector>,
    pub allow: Vec<Entry>,
    pub disallow: Vec<Entry>,
    pub message: String,
}

#[derive(Clone, Debug, Default)]
pub struct Options {
    pub root: String,
    pub elements: Vec<Element>,
    pub files: Vec<FileRule>,
    pub ignore: Vec<String>,
    pub include: Vec<String>,
    pub check_unknown_locals: bool,
    pub default: String,
    pub policies: Vec<Policy>,
    pub message: String,
}

impl Options {
    pub fn parse(value: &Value, rule_name: &str) -> Result<Self, String> {
        let map = match value {
            Value::Null => return Ok(Self::default()),
            Value::Object(map) => map,
            _ => return Err(format!("{rule_name}: options must be an object")),
        };

        let root = parse_opt_string(map.get("root"), rule_name, "root")?;
        let elements = match map.get("elements") {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::Array(items)) => items
                .iter()
                .map(|item| parse_element(item, rule_name))
                .collect::<Result<Vec<_>, _>>()?,
            _ => return Err(format!("{rule_name}: elements must be an array")),
        };
        let files = match map.get("files") {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::Array(items)) => items
                .iter()
                .map(|item| parse_file_rule(item, rule_name))
                .collect::<Result<Vec<_>, _>>()?,
            _ => return Err(format!("{rule_name}: files must be an array")),
        };
        let ignore = parse_string_list(map.get("ignore"), rule_name, "ignore")?;
        let include = parse_string_list(map.get("include"), rule_name, "include")?;
        let check_unknown_locals =
            parse_opt_bool(map.get("checkUnknownLocals"), rule_name, "checkUnknownLocals")?
                .unwrap_or(false);
        let default = parse_opt_string(map.get("default"), rule_name, "default")?;
        let policies = match map.get("policies") {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::Array(items)) => items
                .iter()
                .map(|item| parse_policy(item, rule_name))
                .collect::<Result<Vec<_>, _>>()?,
            _ => return Err(format!("{rule_name}: policies must be an array")),
        };
        let message = parse_opt_string(map.get("message"), rule_name, "message")?;

        Ok(Self {
            root,
            elements,
            files,
            ignore,
            include,
            check_unknown_locals,
            default,
            policies,
            message,
        })
    }
}

fn parse_opt_string(value: Option<&Value>, rule_name: &str, field: &str) -> Result<String, String> {
    match value {
        None | Some(Value::Null) => Ok(String::new()),
        Some(Value::String(s)) => Ok(s.clone()),
        _ => Err(format!("{rule_name}: {field} must be a string")),
    }
}

fn parse_opt_bool(
    value: Option<&Value>,
    rule_name: &str,
    field: &str,
) -> Result<Option<bool>, String> {
    match value {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(b)) => Ok(Some(*b)),
        _ => Err(format!("{rule_name}: {field} must be a boolean")),
    }
}

fn parse_string_list(
    value: Option<&Value>,
    rule_name: &str,
    field: &str,
) -> Result<Vec<String>, String> {
    match value {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::String(s)) => Ok(vec![s.clone()]),
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| match item {
                Value::String(s) => Ok(s.clone()),
                _ => Err(format!("{rule_name}: {field} entries must be strings")),
            })
            .collect(),
        _ => Err(format!("{rule_name}: {field} must be a string or an array of strings")),
    }
}

fn parse_string_vec(
    value: Option<&Value>,
    rule_name: &str,
    field: &str,
) -> Result<Vec<String>, String> {
    match value {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| match item {
                Value::String(s) => Ok(s.clone()),
                _ => Err(format!("{rule_name}: {field} entries must be strings")),
            })
            .collect(),
        _ => Err(format!("{rule_name}: {field} must be an array of strings")),
    }
}

fn expect_obj<'a>(value: &'a Value, rule_name: &str, ctx: &str) -> Result<&'a JsonMap, String> {
    match value {
        Value::Object(map) => Ok(map),
        _ => Err(format!("{rule_name}: {ctx} must be an object")),
    }
}

fn parse_element(value: &Value, rule_name: &str) -> Result<Element, String> {
    let map = expect_obj(value, rule_name, "element")?;
    Ok(Element {
        element_type: parse_opt_string(map.get("type"), rule_name, "element.type")?,
        pattern: parse_string_list(map.get("pattern"), rule_name, "element.pattern")?,
        capture: parse_string_vec(map.get("capture"), rule_name, "element.capture")?,
    })
}

fn parse_file_rule(value: &Value, rule_name: &str) -> Result<FileRule, String> {
    let map = expect_obj(value, rule_name, "file")?;
    Ok(FileRule {
        category: parse_opt_string(map.get("category"), rule_name, "file.category")?,
        pattern: parse_string_list(map.get("pattern"), rule_name, "file.pattern")?,
    })
}

fn parse_selector(value: &Value, rule_name: &str) -> Result<Selector, String> {
    let map = expect_obj(value, rule_name, "selector")?;
    let element = match map.get("element") {
        None | Some(Value::Null) => None,
        Some(raw) => {
            let emap = expect_obj(raw, rule_name, "selector.element")?;
            let captured = match emap.get("captured") {
                None | Some(Value::Null) => None,
                Some(Value::Object(cmap)) => {
                    let mut out = BTreeMap::new();
                    for (k, v) in cmap {
                        let Value::String(s) = v else {
                            return Err(format!(
                                "{rule_name}: selector.element.captured[{k:?}] must be a string"
                            ));
                        };
                        out.insert(k.to_owned(), s.clone());
                    }
                    Some(out)
                }
                _ => {
                    return Err(format!(
                        "{rule_name}: selector.element.captured must be an object"
                    ));
                }
            };
            Some(ElementSelector {
                element_type: parse_string_list(
                    emap.get("type"),
                    rule_name,
                    "selector.element.type",
                )?,
                captured,
                is_unknown: parse_opt_bool(
                    emap.get("isUnknown"),
                    rule_name,
                    "selector.element.isUnknown",
                )?,
            })
        }
    };
    let file = match map.get("file") {
        None | Some(Value::Null) => None,
        Some(raw) => {
            let fmap = expect_obj(raw, rule_name, "selector.file")?;
            Some(FileSelector {
                categories: parse_string_list(
                    fmap.get("categories"),
                    rule_name,
                    "selector.file.categories",
                )?,
                is_unknown: parse_opt_bool(
                    fmap.get("isUnknown"),
                    rule_name,
                    "selector.file.isUnknown",
                )?,
            })
        }
    };
    let module = match map.get("module") {
        None | Some(Value::Null) => None,
        Some(raw) => {
            let mmap = expect_obj(raw, rule_name, "selector.module")?;
            Some(ModuleSelector {
                origin: parse_string_list(mmap.get("origin"), rule_name, "selector.module.origin")?,
            })
        }
    };
    Ok(Selector { element, file, module })
}

fn parse_selector_list(value: Option<&Value>, rule_name: &str) -> Result<Vec<Selector>, String> {
    match value {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Object(_)) => Ok(vec![parse_selector(value.unwrap(), rule_name)?]),
        Some(Value::Array(items)) => items.iter().map(|i| parse_selector(i, rule_name)).collect(),
        _ => Err(format!("{rule_name}: from must be a selector or an array of selectors")),
    }
}

fn parse_entries(
    value: Option<&Value>,
    rule_name: &str,
    field: &str,
) -> Result<Vec<Entry>, String> {
    match value {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| {
                let map = expect_obj(item, rule_name, field)?;
                let to = match map.get("to") {
                    None | Some(Value::Null) => Selector::default(),
                    Some(raw) => parse_selector(raw, rule_name)?,
                };
                Ok(Entry { to })
            })
            .collect(),
        _ => Err(format!("{rule_name}: {field} must be an array")),
    }
}

fn parse_policy(value: &Value, rule_name: &str) -> Result<Policy, String> {
    let map = expect_obj(value, rule_name, "policy")?;
    Ok(Policy {
        from: parse_selector_list(map.get("from"), rule_name)?,
        allow: parse_entries(map.get("allow"), rule_name, "policy.allow")?,
        disallow: parse_entries(map.get("disallow"), rule_name, "policy.disallow")?,
        message: parse_opt_string(map.get("message"), rule_name, "policy.message")?,
    })
}

// --- glob -------------------------------------------------------------------

#[derive(Clone, Debug)]
struct Wildcard {
    group: usize,
    capture: bool,
    segment: bool,
    globstar: bool,
}

#[derive(Debug)]
struct Glob {
    re: Regex,
    wildcards: Vec<Wildcard>,
}

struct GlobBuilder {
    out: String,
    wildcards: Vec<Wildcard>,
}

impl GlobBuilder {
    fn group(&mut self, expression: &str, capture: bool, segment: bool, globstar: bool) {
        self.wildcards.push(Wildcard {
            group: self.wildcards.len() + 1,
            capture,
            segment,
            globstar,
        });
        self.out.push('(');
        self.out.push_str(expression);
        self.out.push(')');
    }

    fn translate(&mut self, pattern: &str, mut segment: bool) -> Result<(), String> {
        let chars: Vec<char> = pattern.chars().collect();
        let mut i = 0usize;
        while i < chars.len() {
            match chars[i] {
                '*' => {
                    if i + 1 < chars.len() && chars[i + 1] == '*' {
                        i += 1;
                        if i + 1 < chars.len() && chars[i + 1] == '/' {
                            i += 1;
                            self.group("(?:[^/]*/)*", true, segment, true);
                            segment = true;
                            i += 1;
                            continue;
                        }
                        self.group(".*", true, segment, true);
                    } else {
                        self.group("[^/]*", true, segment, false);
                    }
                    segment = false;
                }
                '?' => {
                    self.group("[^/]", false, segment, false);
                    segment = false;
                }
                '/' => {
                    self.out.push('/');
                    segment = true;
                }
                '{' => {
                    let mut end = None;
                    for (j, &ch) in chars.iter().enumerate().skip(i + 1) {
                        if ch == '}' {
                            end = Some(j);
                            break;
                        }
                        if ch == '{' {
                            return Err(format!(
                                "glob {pattern:?}: nested braces are not supported"
                            ));
                        }
                    }
                    let Some(end) = end else {
                        return Err(format!("glob {pattern:?}: unclosed brace"));
                    };
                    let inside: String = chars[i + 1..end].iter().collect();
                    self.out.push_str("(?:");
                    for (index, alternative) in inside.split(',').enumerate() {
                        if index > 0 {
                            self.out.push('|');
                        }
                        self.translate(alternative, segment)?;
                    }
                    self.out.push(')');
                    i = end;
                    segment = false;
                }
                ch => {
                    let mut buf = [0u8; 4];
                    self.out.push_str(&regex::escape(ch.encode_utf8(&mut buf)));
                    segment = false;
                }
            }
            i += 1;
        }
        Ok(())
    }
}

fn glob_cache() -> &'static Mutex<FxHashMap<String, Arc<Glob>>> {
    static CACHE: OnceLock<Mutex<FxHashMap<String, Arc<Glob>>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(FxHashMap::default()))
}

fn compile_glob(pattern: &str) -> Result<Arc<Glob>, String> {
    let cached = glob_cache().lock().expect("boundaries glob cache").get(pattern).cloned();
    if let Some(cached) = cached {
        return Ok(cached);
    }
    let mut builder = GlobBuilder { out: String::new(), wildcards: Vec::new() };
    builder.translate(pattern, true)?;
    let re = Regex::new(&format!("^{}$", builder.out))
        .map_err(|err| format!("glob {pattern:?}: {err}"))?;
    let compiled = Arc::new(Glob { re, wildcards: builder.wildcards });
    glob_cache()
        .lock()
        .expect("boundaries glob cache")
        .insert(pattern.to_owned(), Arc::clone(&compiled));
    Ok(compiled)
}

impl Glob {
    fn match_captures(&self, value: &str) -> Option<Vec<String>> {
        let caps = self.re.captures(value)?;
        let mut captures = Vec::new();
        for w in &self.wildcards {
            let Some(m) = caps.get(w.group) else {
                if w.capture {
                    captures.push(String::new());
                }
                continue;
            };
            let start = m.start();
            let end = m.end();
            if w.segment && start < value.len() && value.as_bytes()[start] == b'.' {
                return None;
            }
            if w.globstar && value[start..end].contains("/.") {
                return None;
            }
            if w.capture {
                captures.push(value[start..end].to_owned());
            }
        }
        Some(captures)
    }

    fn matches(&self, value: &str) -> bool {
        self.match_captures(value).is_some()
    }
}

fn match_value(pattern: &str, value: &str) -> bool {
    if value.is_empty() || pattern.is_empty() {
        return false;
    }
    let (negated, pat) = match pattern.strip_prefix('!') {
        Some(rest) => (true, rest),
        None => (false, pattern),
    };
    let Ok(compiled) = compile_glob(pat) else {
        return false;
    };
    compiled.matches(value) != negated
}

// --- matcher ----------------------------------------------------------------

#[derive(Clone, Debug, Default)]
pub struct ElementDesc {
    pub element_type: String,
    pub captured: BTreeMap<String, String>,
    pub is_unknown: bool,
    pub capture_names: Vec<String>,
    pub path: String,
}

#[derive(Clone, Debug, Default)]
pub struct FileDesc {
    pub categories: Vec<String>,
    pub is_unknown: bool,
    pub is_ignored: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Entity {
    pub element: ElementDesc,
    pub file: FileDesc,
    pub origin: String,
    pub source: String,
    pub specifier: String,
}

pub fn unknown_target(origin: &str, specifier: &str) -> Entity {
    Entity {
        origin: origin.to_owned(),
        specifier: specifier.to_owned(),
        element: ElementDesc { is_unknown: true, ..Default::default() },
        file: FileDesc { is_unknown: true, ..Default::default() },
        source: String::new(),
    }
}

#[derive(Clone, Debug, Default)]
pub struct Verdict {
    pub checked: bool,
    pub allowed: bool,
    pub message: String,
}

struct CompiledElement {
    element: Element,
    folder: Arc<Glob>,
    base: Arc<Glob>,
}

struct CompiledFile {
    file: FileRule,
    res: Vec<Arc<Glob>>,
}

pub struct Matcher {
    options: Options,
    root: String,
    elements: Vec<CompiledElement>,
    files: Vec<CompiledFile>,
    ignore: Vec<Arc<Glob>>,
    include: Vec<Arc<Glob>>,
}

impl Matcher {
    pub fn compile(options: Options) -> Result<Self, String> {
        if options.root.is_empty() {
            return Err("the root option is required: set it to the absolute path of the project root the patterns are relative to".into());
        }
        if !is_abs_path(&options.root) {
            return Err(format!(
                "the root option must be an absolute path, got {:?}",
                options.root
            ));
        }
        let root = clean_path(&options.root);
        let mut elements = Vec::with_capacity(options.elements.len());
        for element in &options.elements {
            if element.pattern.is_empty() {
                return Err(format!("element {:?} has no pattern", element.element_type));
            }
            if element.pattern.len() > 1 {
                return Err(format!(
                    "element {:?}: only one pattern is supported",
                    element.element_type
                ));
            }
            let pattern = &element.pattern[0];
            let folder = compile_glob(&format!("{pattern}/**/*"))?;
            let base = compile_glob(pattern)?;
            elements.push(CompiledElement { element: element.clone(), folder, base });
        }
        let mut files = Vec::with_capacity(options.files.len());
        for file in &options.files {
            let mut res = Vec::with_capacity(file.pattern.len());
            for pattern in &file.pattern {
                res.push(compile_glob(pattern)?);
            }
            files.push(CompiledFile { file: file.clone(), res });
        }
        let mut ignore = Vec::with_capacity(options.ignore.len());
        for pattern in &options.ignore {
            ignore.push(compile_glob(pattern)?);
        }
        let mut include = Vec::with_capacity(options.include.len());
        for pattern in &options.include {
            include.push(compile_glob(pattern)?);
        }
        match options.default.as_str() {
            "" | "disallow" | "allow" => {}
            other => {
                return Err(format!("default must be \"allow\" or \"disallow\", got {other:?}"));
            }
        }
        Ok(Self { options, root, elements, files, ignore, include })
    }

    pub fn rel_path(&self, file_name: &str) -> String {
        rel_path(&self.root, &clean_path(file_name))
    }

    pub fn is_ignored(&self, rel_path: &str) -> bool {
        if !self.include.is_empty() && !any_match(&self.include, rel_path) {
            return true;
        }
        any_match(&self.ignore, rel_path)
    }

    pub fn describe_file(&self, rel_path: &str) -> Entity {
        if self.is_ignored(rel_path) {
            return Entity {
                origin: ORIGIN_LOCAL.into(),
                file: FileDesc { categories: Vec::new(), is_unknown: true, is_ignored: true },
                element: ElementDesc { is_unknown: true, ..Default::default() },
                source: String::new(),
                specifier: String::new(),
            };
        }
        Entity {
            origin: ORIGIN_LOCAL.into(),
            element: self.describe_element(rel_path),
            file: self.describe_file_categories(rel_path),
            source: String::new(),
            specifier: String::new(),
        }
    }

    fn describe_element(&self, rel_path: &str) -> ElementDesc {
        let segments: Vec<&str> = rel_path.split('/').collect();
        for start in (0..segments.len()).rev() {
            let suffix = segments[start..].join("/");
            for compiled in &self.elements {
                let Some(values) = compiled.folder.match_captures(&suffix) else {
                    continue;
                };
                return ElementDesc {
                    element_type: compiled.element.element_type.clone(),
                    captured: captured_values(&compiled.element.capture, &values),
                    is_unknown: false,
                    capture_names: compiled.element.capture.clone(),
                    path: element_path(compiled, &segments, start),
                };
            }
        }
        ElementDesc { is_unknown: true, ..Default::default() }
    }

    fn describe_file_categories(&self, rel_path: &str) -> FileDesc {
        let mut categories = Vec::new();
        for compiled in &self.files {
            if any_match(&compiled.res, rel_path) {
                categories.push(compiled.file.category.clone());
            }
        }
        let is_unknown = categories.is_empty();
        FileDesc { categories, is_unknown, is_ignored: false }
    }

    pub fn check(&self, from: &Entity, to: &Entity) -> Verdict {
        if from.file.is_ignored || (from.file.is_unknown && from.element.is_unknown) {
            return Verdict::default();
        }
        let local = to.origin == ORIGIN_LOCAL;
        if local && to.file.is_ignored {
            return Verdict::default();
        }
        if !local {
            return Verdict::default();
        }
        if to.file.is_unknown && to.element.is_unknown && !self.options.check_unknown_locals {
            return Verdict::default();
        }
        if !from.element.is_unknown
            && !to.element.is_unknown
            && from.element.path == to.element.path
        {
            return Verdict::default();
        }
        let result = self.evaluate(from, to);
        if result.allowed {
            return Verdict { checked: true, allowed: true, message: String::new() };
        }
        Verdict { checked: true, allowed: false, message: self.message(&result, from, to) }
    }

    fn evaluate<'a>(&'a self, from: &Entity, to: &Entity) -> Decision<'a> {
        let mut result = Decision { allowed: false, policy_index: None, from: None, to: None };
        let mut decided = false;
        for (index, policy) in self.options.policies.iter().enumerate() {
            let from_selector = match matching_from(policy, from, to) {
                FromMatch::NoMatch => continue,
                FromMatch::AnySource => None,
                FromMatch::Matched(sel) => Some(sel),
            };
            if let Some(entry) = matching_entry(&policy.disallow, from, to) {
                result = Decision {
                    allowed: false,
                    policy_index: Some(index),
                    from: from_selector,
                    to: Some(entry),
                };
                decided = true;
                continue;
            }
            if let Some(entry) = matching_entry(&policy.allow, from, to) {
                result = Decision {
                    allowed: true,
                    policy_index: Some(index),
                    from: from_selector,
                    to: Some(entry),
                };
                decided = true;
            }
        }
        if !decided {
            result.allowed = self.options.default == "allow";
        }
        result
    }

    fn message(&self, result: &Decision<'_>, from: &Entity, to: &Entity) -> String {
        if let Some(idx) = result.policy_index
            && !self.options.policies[idx].message.is_empty()
        {
            return self.options.policies[idx].message.clone();
        }
        if !self.options.message.is_empty() {
            return self.options.message.clone();
        }
        match result.policy_index {
            None => no_policy_message(from, to),
            Some(idx) => matched_policy_message(result, idx, from, to),
        }
    }
}

fn any_match(res: &[Arc<Glob>], value: &str) -> bool {
    res.iter().any(|re| re.matches(value))
}

fn element_path(compiled: &CompiledElement, segments: &[&str], start: usize) -> String {
    for end in (start + 1)..=segments.len() {
        let candidate = segments[start..end].join("/");
        if compiled.base.matches(&candidate) {
            return segments[..end].join("/");
        }
    }
    segments[start..].join("/")
}

fn captured_values(names: &[String], values: &[String]) -> BTreeMap<String, String> {
    let mut captured = BTreeMap::new();
    for (index, name) in names.iter().enumerate() {
        if let Some(value) = values.get(index) {
            captured.insert(name.clone(), value.clone());
        }
    }
    captured
}

pub fn origin_for(specifier: &str, resolved_in_node_modules: bool) -> &'static str {
    if is_builtin(specifier) {
        return ORIGIN_CORE;
    }
    if resolved_in_node_modules {
        return ORIGIN_EXTERNAL;
    }
    ORIGIN_LOCAL
}

fn external_specifier_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^\w").expect("external_specifier regex"))
}

fn scoped_package_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^@[^/]*/?[^/]+").expect("scoped_package regex"))
}

pub fn origin_unresolved(specifier: &str) -> &'static str {
    if is_builtin(specifier) {
        return ORIGIN_CORE;
    }
    if external_specifier_re().is_match(specifier) || scoped_package_re().is_match(specifier) {
        return ORIGIN_EXTERNAL;
    }
    ORIGIN_LOCAL
}

pub fn module_source(specifier: &str) -> String {
    if scoped_package_re().is_match(specifier) {
        let mut parts = specifier.splitn(3, '/');
        if let (Some(first), Some(second)) = (parts.next(), parts.next()) {
            return format!("{first}/{second}");
        }
    }
    specifier.split('/').next().unwrap_or(specifier).to_owned()
}

const NODE_BUILTINS: &[&str] = &[
    "_http_agent",
    "_http_client",
    "_http_common",
    "_http_incoming",
    "_http_outgoing",
    "_http_server",
    "_tls_common",
    "_tls_wrap",
    "assert",
    "assert/strict",
    "async_hooks",
    "buffer",
    "child_process",
    "cluster",
    "console",
    "constants",
    "crypto",
    "dgram",
    "diagnostics_channel",
    "dns",
    "dns/promises",
    "domain",
    "events",
    "fs",
    "fs/promises",
    "http",
    "http2",
    "https",
    "inspector",
    "inspector/promises",
    "module",
    "net",
    "os",
    "path",
    "path/posix",
    "path/win32",
    "perf_hooks",
    "process",
    "punycode",
    "querystring",
    "readline",
    "readline/promises",
    "repl",
    "stream",
    "stream/consumers",
    "stream/promises",
    "stream/web",
    "string_decoder",
    "sys",
    "timers",
    "timers/promises",
    "tls",
    "trace_events",
    "tty",
    "url",
    "util",
    "util/types",
    "v8",
    "vm",
    "wasi",
    "worker_threads",
    "zlib",
];

const NODE_SCHEME_BUILTINS: &[&str] = &["ffi", "sea", "sqlite", "test", "test/reporters"];

pub fn is_builtin(specifier: &str) -> bool {
    if let Some(name) = specifier.strip_prefix("node:") {
        return NODE_BUILTINS.binary_search(&name).is_ok()
            || NODE_SCHEME_BUILTINS.binary_search(&name).is_ok();
    }
    NODE_BUILTINS.binary_search(&specifier).is_ok()
}

// --- evaluate ---------------------------------------------------------------

fn template_pattern_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"\{\{\s*(from|to)\.element\.captured\.(\w+)\s*\}\}")
            .expect("template_pattern regex")
    })
}

fn render_template(pattern: &str, from: &Entity, to: &Entity) -> String {
    template_pattern_re()
        .replace_all(pattern, |caps: &regex::Captures<'_>| {
            let side = if &caps[1] == "to" { to } else { from };
            side.element.captured.get(&caps[2]).cloned().unwrap_or_default()
        })
        .into_owned()
}

fn contains_str(list: &[String], value: &str) -> bool {
    list.iter().any(|item| item == value)
}

fn any_of(wanted: &[String], have: &[String]) -> bool {
    have.iter().any(|value| contains_str(wanted, value))
}

fn match_selector(selector: &Selector, entity: &Entity, from: &Entity, to: &Entity) -> bool {
    if let Some(element) = &selector.element {
        if !element.element_type.is_empty()
            && !contains_str(&element.element_type, &entity.element.element_type)
        {
            return false;
        }
        if let Some(expected_unknown) = element.is_unknown
            && expected_unknown != entity.element.is_unknown
        {
            return false;
        }
        if let Some(captured) = &element.captured {
            for (name, pattern) in captured {
                let rendered = render_template(pattern, from, to);
                let actual = entity.element.captured.get(name).map_or("", String::as_str);
                if !match_value(&rendered, actual) {
                    return false;
                }
            }
        }
    }
    if let Some(file) = &selector.file {
        if !file.categories.is_empty() && !any_of(&file.categories, &entity.file.categories) {
            return false;
        }
        if let Some(expected_unknown) = file.is_unknown
            && expected_unknown != entity.file.is_unknown
        {
            return false;
        }
    }
    if let Some(module) = &selector.module
        && !module.origin.is_empty()
        && !contains_str(&module.origin, "*")
        && !contains_str(&module.origin, &entity.origin)
    {
        return false;
    }
    true
}

struct Decision<'a> {
    allowed: bool,
    policy_index: Option<usize>,
    from: Option<&'a Selector>,
    to: Option<&'a Selector>,
}

enum FromMatch<'a> {
    NoMatch,
    AnySource,
    Matched(&'a Selector),
}

fn matching_from<'a>(policy: &'a Policy, from: &Entity, to: &Entity) -> FromMatch<'a> {
    if policy.from.is_empty() {
        return FromMatch::AnySource;
    }
    policy
        .from
        .iter()
        .find(|sel| match_selector(sel, from, from, to))
        .map_or(FromMatch::NoMatch, FromMatch::Matched)
}

fn matching_entry<'a>(entries: &'a [Entry], from: &Entity, to: &Entity) -> Option<&'a Selector> {
    entries.iter().find(|entry| match_selector(&entry.to, to, from, to)).map(|entry| &entry.to)
}

// --- messages ---------------------------------------------------------------

fn quote(value: &str) -> String {
    format!("\"{value}\"")
}

fn join_with_commas_and_and(parts: &[String]) -> String {
    match parts {
        [] => String::new(),
        [only] => only.clone(),
        [first, second] => format!("{first} and {second}"),
        [init @ .., last] => format!("{} and {last}", init.join(", ")),
    }
}

fn capitalize(message: &str) -> String {
    if message.is_empty() {
        return String::new();
    }
    let mut out = String::with_capacity(message.len());
    out.push(message.as_bytes()[0].to_ascii_uppercase() as char);
    out.push_str(&message[1..]);
    out
}

fn no_policy_message(from: &Entity, to: &Entity) -> String {
    let from_description = no_policy_entity(from);
    let to_entity_description = no_policy_entity(to);
    let mut target_module = format!("module with origin {}", quote(&to.origin));
    if !to.source.is_empty() {
        target_module.push_str(" and module source ");
        target_module.push_str(&quote(&to.source));
    }
    let mut to_description = to_entity_description.clone();
    if to_description.is_empty() {
        to_description = format!("entities of {target_module}");
    }
    if !to_entity_description.is_empty() && to.origin == ORIGIN_EXTERNAL {
        to_description = format!("entities of {target_module} being {to_entity_description}");
    }
    let dependency_description = if to.source.is_empty() && !to.specifier.is_empty() {
        format!("source {}", quote(&to.specifier))
    } else {
        String::new()
    };
    no_rule_sentence(&from_description, &to_description, &dependency_description)
}

fn no_rule_sentence(from: &str, to: &str, dependency: &str) -> String {
    if !from.is_empty() && !to.is_empty() {
        format!("{NO_RULE_MESSAGE} from {from} to {to}")
    } else if !from.is_empty() && !dependency.is_empty() {
        format!("{NO_RULE_MESSAGE} from {from} with {dependency}")
    } else if !to.is_empty() && !dependency.is_empty() {
        format!("{NO_RULE_MESSAGE} to {to} with {dependency}")
    } else if !from.is_empty() {
        format!("{NO_RULE_MESSAGE} from {from}")
    } else if !to.is_empty() {
        format!("{NO_RULE_MESSAGE} to {to}")
    } else if !dependency.is_empty() {
        format!("{NO_RULE_MESSAGE} with {dependency}")
    } else {
        MESSAGE_ISSUES_LINK.into()
    }
}

fn no_policy_entity(entity: &Entity) -> String {
    let element_part = if entity.element.is_unknown {
        String::new()
    } else {
        let mut fragments = vec![format!("type {}", quote(&entity.element.element_type))];
        let mut captured = Vec::new();
        for name in &entity.element.capture_names {
            if let Some(value) = entity.element.captured.get(name) {
                captured.push(format!("{name}={}", quote(value)));
            }
        }
        if !captured.is_empty() {
            fragments.push(format!("captured values: {}", captured.join(", ")));
        }
        format!("elements of {}", join_with_commas_and_and(&fragments))
    };
    let file_part = if entity.file.categories.is_empty() {
        String::new()
    } else {
        format!("file of {}", categories_fragment(&entity.file.categories))
    };
    if !file_part.is_empty() && !element_part.is_empty() {
        format!("{file_part} belonging to {element_part}")
    } else if !file_part.is_empty() {
        file_part
    } else {
        element_part
    }
}

fn categories_fragment(categories: &[String]) -> String {
    let quoted: Vec<String> = categories.iter().map(|c| quote(c)).collect();
    let label = if categories.len() > 1 { "categories" } else { "category" };
    format!("{label} {}", quoted.join(", "))
}

fn matched_policy_message(
    result: &Decision<'_>,
    policy_index: usize,
    from: &Entity,
    to: &Entity,
) -> String {
    let from_part =
        result.from.map_or_else(String::new, |sel| selector_entity_message(from, sel, true));
    let to_part = result.to.map_or_else(String::new, |sel| {
        let part = selector_entity_message(to, sel, false);
        if part.is_empty() && sel.module.as_ref().is_some_and(|m| !m.origin.is_empty()) {
            format!("entities of module with origin {}", quote(&to.origin))
        } else {
            part
        }
    });
    format!(
        "{}. Denied by policy at index {policy_index}",
        capitalize(&selected_dependency_message(&to_part, &from_part))
    )
}

fn selected_dependency_message(to_part: &str, from_part: &str) -> String {
    if !to_part.is_empty() && !from_part.is_empty() {
        format!("Dependencies to {to_part} are not allowed in {from_part}")
    } else if !to_part.is_empty() {
        format!("Dependencies to {to_part} are not allowed")
    } else if !from_part.is_empty() {
        format!("Dependencies are not allowed in {from_part}")
    } else {
        MESSAGE_ISSUES_LINK.into()
    }
}

fn selector_entity_message(entity: &Entity, selector: &Selector, include_module: bool) -> String {
    let element_part = selector_element_message(&entity.element, selector.element.as_ref());
    let file_part = selector_file_message(&entity.file, selector.file.as_ref());
    let module_part = if include_module {
        selector_module_message(&entity.origin, selector.module.as_ref())
    } else {
        String::new()
    };
    let main_part = if !file_part.is_empty() && !element_part.is_empty() {
        format!("{file_part} belonging to {element_part}")
    } else if !file_part.is_empty() {
        file_part
    } else {
        element_part
    };
    if !main_part.is_empty() && !module_part.is_empty() {
        format!("{main_part} and {module_part}")
    } else if !main_part.is_empty() {
        main_part
    } else {
        module_part
    }
}

fn selector_element_message(element: &ElementDesc, selector: Option<&ElementSelector>) -> String {
    let Some(selector) = selector else {
        return String::new();
    };
    let mut fragments = Vec::new();
    if !selector.element_type.is_empty() {
        let value = if element.is_unknown { "null" } else { &element.element_type };
        fragments.push(format!("type {}", quote(value)));
    }
    if let Some(sel_captured) = &selector.captured {
        if element.is_unknown || element.captured.is_empty() {
            fragments.push(format!("captured {}", quote("null")));
        } else {
            let mut captured = Vec::new();
            for key in sel_captured.keys() {
                if let Some(value) = element.captured.get(key) {
                    captured.push(format!("{key}={}", quote(value)));
                }
            }
            if !captured.is_empty() {
                fragments.push(format!("captured values: {}", captured.join(", ")));
            }
        }
    }
    if selector.is_unknown.is_some() {
        fragments.push(format!(
            "isUnknown {}",
            quote(if element.is_unknown { "true" } else { "false" })
        ));
    }
    if fragments.is_empty() {
        return String::new();
    }
    format!("elements of {}", join_with_commas_and_and(&fragments))
}

fn selector_file_message(file: &FileDesc, selector: Option<&FileSelector>) -> String {
    let Some(selector) = selector else {
        return String::new();
    };
    let mut fragments = Vec::new();
    if !selector.categories.is_empty() {
        if file.categories.is_empty() {
            fragments.push(format!("category {}", quote("null")));
        } else {
            fragments.push(categories_fragment(&file.categories));
        }
    }
    if selector.is_unknown.is_some() {
        fragments
            .push(format!("isUnknown {}", quote(if file.is_unknown { "true" } else { "false" })));
    }
    if fragments.is_empty() {
        return String::new();
    }
    format!("file of {}", join_with_commas_and_and(&fragments))
}

fn selector_module_message(origin: &str, selector: Option<&ModuleSelector>) -> String {
    let Some(selector) = selector else {
        return String::new();
    };
    if selector.origin.is_empty() {
        return String::new();
    }
    format!("module with origin {}", quote(origin))
}
