//! Which files a run lints, and which rules run on each.
//!
//! The command-line selection, then the rule groups resolved the way `ESLint` resolves them, into the headless payload
//! the engine runs.

use tsrs_core::collections::OrderedMap;
use tsrs_core::json::Value;

use super::collate::{locale_compare, sort_locale};
use super::scope::{RuleGroup, RuleValue};
use super::{glob, jsjson, paths};
use crate::payload::{Config, ConfiguredRule, Payload};

const OFF: &str = "off";

/// The files the command-line paths select, from the scope's repo-relative `files`.
///
/// No path selects every file. Each path is read relative to `cwd`, so `./x`, an absolute path and a trailing slash
/// mean the same. A path that selects no file is an error naming it as typed.
pub fn select_files(
    files: &[String],
    given: &[String],
    root: &str,
    cwd: &str,
) -> Result<Vec<String>, String> {
    if given.is_empty() {
        return Ok(files.to_vec());
    }
    let mut selected = Vec::new();
    let mut seen = rustc_hash::FxHashSet::default();
    for path in given {
        let prefix = paths::relative(root, &paths::resolve(cwd, path));
        let matches: Vec<&String> = files
            .iter()
            .filter(|file| {
                prefix.is_empty()
                    || **file == prefix
                    || file.strip_prefix(prefix.as_str()).is_some_and(|rest| rest.starts_with('/'))
            })
            .collect();
        if matches.is_empty() {
            return Err(path.clone());
        }
        for file in matches {
            if seen.insert(file.clone()) {
                selected.push(file.clone());
            }
        }
    }
    sort_locale(&mut selected);
    Ok(selected)
}

fn matches_group(file: &str, group: &RuleGroup) -> bool {
    !group.ignores.iter().any(|pattern| glob::is_match(pattern, file))
        && group.files.iter().any(|pattern| glob::is_match(pattern, file))
}

/// The rules that apply to a file the `matched` groups match, with their options, after every group in order:
/// `"off"` drops a rule, a bare level keeps the options an earlier group set, and a level with options replaces them.
fn rules_of_groups(groups: &[RuleGroup], matched: &[bool]) -> Vec<(String, Option<Value>)> {
    let mut enabled: OrderedMap<String, Option<Value>> = OrderedMap::default();
    for (group, _) in groups.iter().zip(matched).filter(|(_, matched)| **matched) {
        for (rule, value) in &group.rules {
            apply_rule(&mut enabled, rule, value);
        }
    }
    enabled.into_iter().collect()
}

fn apply_rule(enabled: &mut OrderedMap<String, Option<Value>>, rule: &str, value: &RuleValue) {
    match value {
        Value::String(level) if level == OFF => {
            enabled.shift_remove(rule);
        }
        Value::String(_) => {
            if !enabled.contains_key(rule) {
                enabled.insert(rule.to_owned(), None);
            }
        }
        Value::Array(items) => {
            let options = items.get(1).cloned();
            if enabled.contains_key(rule) {
                enabled[rule] = options;
            } else {
                enabled.insert(rule.to_owned(), options);
            }
        }
        // `value[1]` of any other value is undefined: the rule runs without options.
        _ => {
            if enabled.contains_key(rule) {
                enabled[rule] = None;
            } else {
                enabled.insert(rule.to_owned(), None);
            }
        }
    }
}

/// A rule list's identity: the rules sorted by name, as JSON.
fn rules_key(rules: &[(String, Option<Value>)]) -> String {
    let mut sorted: Vec<&(String, Option<Value>)> = rules.iter().collect();
    sorted.sort_by(|left, right| locale_compare(&left.0, &right.0));
    let mut key = String::new();
    for (name, options) in sorted {
        jsjson::write_string(&mut key, name);
        key.push(':');
        if let Some(options) = options {
            jsjson::write_value(&mut key, options);
        }
        key.push(',');
    }
    key
}

/// One payload config: the absolute files that share a rule list, and the rules with the options each was given.
pub struct Entry {
    pub file_paths: Vec<String>,
    pub rules: Vec<(String, Option<Value>)>,
}

/// The payload configs for `files` (repo-relative) under `groups`, with file paths made absolute under `root`. Files
/// with the same rule list share an entry, and a file with no rules is left out.
pub fn resolve_entries(files: &[String], groups: &[RuleGroup], root: &str) -> Vec<Entry> {
    let mut sorted = files.to_vec();
    sort_locale(&mut sorted);
    // A file's rules depend only on which groups match it, so each distinct set of groups is resolved once.
    let mut by_groups: rustc_hash::FxHashMap<Vec<bool>, Option<String>> =
        rustc_hash::FxHashMap::default();
    let mut by_rules: OrderedMap<String, Entry> = OrderedMap::default();
    for file in sorted {
        let matched: Vec<bool> = groups.iter().map(|group| matches_group(&file, group)).collect();
        let key = by_groups
            .entry(matched)
            .or_insert_with_key(|matched| {
                let rules = rules_of_groups(groups, matched);
                if rules.is_empty() {
                    return None;
                }
                let key = rules_key(&rules);
                by_rules
                    .entry(key.clone())
                    .or_insert_with(|| Entry { file_paths: Vec::new(), rules });
                Some(key)
            })
            .clone();
        if let Some(key) = key {
            by_rules[&key].file_paths.push(paths::join(root, &file));
        }
    }
    by_rules.into_values().collect()
}

/// The headless payload the engine runs for the entries.
pub fn payload_of(entries: &[Entry]) -> Payload {
    let configs = entries
        .iter()
        .map(|entry| Config {
            file_paths: entry.file_paths.clone(),
            rules: entry
                .rules
                .iter()
                .map(|(name, options)| ConfiguredRule {
                    name: name.clone(),
                    options: options.clone().unwrap_or(Value::Null),
                })
                .collect(),
        })
        .collect();
    Payload { configs, ..Payload::default() }
}

/// The payload as `JSON.stringify` wrote it for `tsrs-lint headless` (version 2), for a test or a tool.
pub fn payload_json(entries: &[Entry]) -> String {
    let mut out = String::from("{\"version\":2,\"configs\":[");
    for (index, entry) in entries.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push_str("{\"file_paths\":[");
        for (i, path) in entry.file_paths.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            jsjson::write_string(&mut out, path);
        }
        out.push_str("],\"rules\":[");
        for (i, (name, options)) in entry.rules.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            out.push_str("{\"name\":");
            jsjson::write_string(&mut out, name);
            if let Some(options) = options {
                out.push_str(",\"options\":");
                jsjson::write_value(&mut out, options);
            }
            out.push('}');
        }
        out.push_str("]}");
    }
    out.push_str(
        "],\"source_overrides\":null,\"report_syntactic\":false,\"report_semantic\":false}",
    );
    out
}
