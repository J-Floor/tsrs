//! The merged lint scope of every J-OS package: the repo-relative files to lint and the rule groups that apply to them.
//!
//! A package's `lint-typed.config.ts` is TypeScript that runs (it imports constants and JSON), so a small loader
//! imports each one and hands the runner a scope document on stdin:
//!
//! ```json
//! { "version": 1,
//!   "base_rules": {...}, "test_files": ["**/*.test.*", ...], "test_rules": {...},
//!   "packages": [{ "config": "apps/web/lint-typed.config.ts", "scope": <its lintScope export> }],
//!   "oxlint": ["<bun>", "<oxlint launcher>"] }
//! ```
//!
//! Packages come in the order their config paths sort. Everything else happens here: the shape check, the file scan,
//! the global and package ignores, the shared base and test groups, and the required-file check.

use std::path::Path;

use tsrs_api_transport::strictjson::{self, DecodeError};
use tsrs_core::json::{JsonMap, Value};

use super::collate::sort_locale;
use super::glob;

const DOCUMENT_VERSION: f64 = 1.0;
const LINT_SCOPE_EXPORT: &str = "lintScope";
/// Ignored for every package: declaration files and generated configs.
const GLOBAL_IGNORES: &[&str] = &["**/*.d.ts", "**/vite.config.ts"];

/// One rule's setting: `"off"`, another level, or the level with its options (`["error", options]`).
pub type RuleValue = Value;

/// Rules that apply to the files its globs match, after the groups before it.
#[derive(Clone, Debug)]
pub struct RuleGroup {
    pub files: Vec<String>,
    pub ignores: Vec<String>,
    pub rules: Vec<(String, RuleValue)>,
}

/// What to lint and the rules that apply, merged over every package.
#[derive(Debug, Default)]
pub struct Scope {
    pub files: Vec<String>,
    pub groups: Vec<RuleGroup>,
}

/// The loader's document.
pub struct Document {
    base_rules: Vec<(String, RuleValue)>,
    test_files: Vec<String>,
    test_rules: Vec<(String, RuleValue)>,
    packages: Vec<(String, Value)>,
    pub oxlint: Option<Vec<String>>,
}

pub fn parse_document(text: &str) -> Result<Document, String> {
    let value = strictjson::decode(text.as_bytes())
        .map_err(|(DecodeError::Invalid(error) | DecodeError::OutOfRange(error))| {
            format!("the scope document is not JSON: {error}")
        })?
        .value;
    let Value::Object(object) = value else {
        return Err("the scope document must be an object".into());
    };
    if object.get("version") != Some(&Value::Number(DOCUMENT_VERSION)) {
        return Err("the scope document must have version 1".into());
    }
    let packages = array_of(&object, "packages")?
        .iter()
        .map(|entry| {
            let Value::Object(entry) = entry else {
                return Err("each scope document package must be an object".to_owned());
            };
            let config = string_of(entry, "config")?;
            Ok((config, entry.get("scope").cloned().unwrap_or(Value::Null)))
        })
        .collect::<Result<Vec<_>, String>>()?;
    let oxlint = match object.get("oxlint") {
        None | Some(Value::Null) => None,
        Some(value) => Some(strings(value, "oxlint")?),
    };
    Ok(Document {
        base_rules: rules_of(object.get("base_rules"), "base_rules")?,
        test_files: strings(object.get("test_files").unwrap_or(&Value::Null), "test_files")?,
        test_rules: rules_of(object.get("test_rules"), "test_rules")?,
        packages,
        oxlint,
    })
}

fn array_of<'a>(object: &'a JsonMap, key: &str) -> Result<&'a [Value], String> {
    match object.get(key) {
        Some(Value::Array(items)) => Ok(items),
        _ => Err(format!("the scope document needs a {key} array")),
    }
}

fn string_of(object: &JsonMap, key: &str) -> Result<String, String> {
    match object.get(key) {
        Some(Value::String(text)) => Ok(text.clone()),
        _ => Err(format!("the scope document needs a {key} string")),
    }
}

fn strings(value: &Value, what: &str) -> Result<Vec<String>, String> {
    let Value::Array(items) = value else {
        return Err(format!("{what} must be a list of strings"));
    };
    items
        .iter()
        .map(|item| match item {
            Value::String(text) => Ok(text.clone()),
            _ => Err(format!("{what} must be a list of strings")),
        })
        .collect()
}

fn rules_of(value: Option<&Value>, what: &str) -> Result<Vec<(String, RuleValue)>, String> {
    match value {
        Some(Value::Object(rules)) => {
            Ok(rules.iter().map(|(name, value)| (name.to_owned(), value.clone())).collect())
        }
        _ => Err(format!("{what} must be an object of rules")),
    }
}

/// Each glob with the package directory in front. The repo root is "".
fn under_package(directory: &str, globs: &[String]) -> Vec<String> {
    globs
        .iter()
        .map(|glob| if directory.is_empty() { glob.clone() } else { format!("{directory}/{glob}") })
        .collect()
}

/// Whether repo-relative `file` is ignored by the global or the given globs.
pub fn is_ignored(file: &str, ignores: &[String]) -> bool {
    GLOBAL_IGNORES.iter().any(|glob| glob::is_match(glob, file))
        || ignores.iter().any(|glob| glob::is_match(glob, file))
}

/// The directory of a repo-relative config path: the package it configures.
fn directory_of(path: &str) -> &str {
    path.rfind('/').map_or("", |slash| &path[..slash])
}

/// A package's `lintScope`, read the way `definePackage` declares it.
struct PackageConfig {
    files: Vec<String>,
    ignores: Vec<String>,
    required_files: Vec<String>,
    groups: Vec<RuleGroup>,
}

fn package_config(path: &str, value: &Value) -> Result<PackageConfig, String> {
    let shape_error = || format!("{path} must export {LINT_SCOPE_EXPORT} = definePackage({{...}})");
    let Value::Object(config) = value else {
        return Err(shape_error());
    };
    let Some(files @ Value::Array(_)) = config.get("files") else {
        return Err(shape_error());
    };
    let groups = match config.get("groups") {
        None => Vec::new(),
        Some(Value::Array(groups)) => groups
            .iter()
            .map(|group| {
                let Value::Object(group) = group else {
                    return Err(format!("{path}: each group must be an object"));
                };
                Ok(RuleGroup {
                    files: strings(group.get("files").unwrap_or(&Value::Null), "a group's files")?,
                    ignores: optional_strings(group.get("ignores"), "a group's ignores")?,
                    rules: rules_of(group.get("rules"), "a group's rules")?,
                })
            })
            .collect::<Result<_, _>>()?,
        Some(_) => return Err(shape_error()),
    };
    Ok(PackageConfig {
        files: strings(files, "files").map_err(|error| format!("{path}: {error}"))?,
        ignores: optional_strings(config.get("ignores"), "ignores")
            .map_err(|error| format!("{path}: {error}"))?,
        required_files: optional_strings(config.get("requiredFiles"), "requiredFiles")
            .map_err(|error| format!("{path}: {error}"))?,
        groups,
    })
}

fn optional_strings(value: Option<&Value>, what: &str) -> Result<Vec<String>, String> {
    match value {
        None => Ok(Vec::new()),
        Some(value) => strings(value, what),
    }
}

/// The merged scope of the document's packages under `root`. Fails when a config has the wrong shape, or when a file
/// a rule option names is gone.
pub fn load_scope(root: &Path, document: &Document) -> Result<Scope, String> {
    let mut scope = Scope::default();
    let mut required = Vec::new();
    for (path, value) in &document.packages {
        let config = package_config(path, value)?;
        let directory = directory_of(path);
        let ignores = under_package(directory, &config.ignores);
        for pattern in under_package(directory, &config.files) {
            for file in glob::scan(root, &pattern) {
                if !is_ignored(&file, &ignores) {
                    scope.files.push(file);
                }
            }
        }
        scope.groups.push(RuleGroup {
            files: under_package(directory, &config.files),
            ignores: Vec::new(),
            rules: document.base_rules.clone(),
        });
        scope.groups.push(RuleGroup {
            files: under_package(directory, &document.test_files),
            ignores: Vec::new(),
            rules: document.test_rules.clone(),
        });
        for group in config.groups {
            scope.groups.push(RuleGroup {
                files: under_package(directory, &group.files),
                ignores: under_package(directory, &group.ignores),
                rules: group.rules,
            });
        }
        required.extend(config.required_files);
    }
    if let Some(missing) = required.iter().find(|file| !root.join(file).exists()) {
        return Err(format!(
            "{missing} is named by a rule option but is gone: update the lint-typed.config.ts that names it"
        ));
    }
    let mut seen = rustc_hash::FxHashSet::default();
    scope.files.retain(|file| seen.insert(file.clone()));
    sort_locale(&mut scope.files);
    Ok(scope)
}

/// Every rule key that any group sets: the rules lint:typed runs, so the `oxlint-` directives naming them are its own.
pub fn typed_rule_names(groups: &[RuleGroup]) -> rustc_hash::FxHashSet<String> {
    groups.iter().flat_map(|group| group.rules.iter().map(|(name, _)| name.clone())).collect()
}
