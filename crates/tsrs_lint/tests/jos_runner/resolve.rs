//! Port of J-OS `packages/lint-typed/src/payload.test.ts` and the `selectFiles` part of `files.test.ts`.

use tsrs_core::json::{self, Value};
use tsrs_lint::jos_runner::resolve::{payload_json, resolve_entries, select_files};
use tsrs_lint::jos_runner::scope::RuleGroup;

const ROOT: &str = "/repo";

fn group(files: &[&str], ignores: &[&str], rules: &str) -> RuleGroup {
    let Value::Object(rules) = json::unmarshal(rules).unwrap() else {
        panic!("rules must be an object")
    };
    RuleGroup {
        files: files.iter().map(|s| (*s).to_owned()).collect(),
        ignores: ignores.iter().map(|s| (*s).to_owned()).collect(),
        rules: rules.iter().map(|(name, value)| (name.to_owned(), value.clone())).collect(),
    }
}

fn files(names: &[&str]) -> Vec<String> {
    names.iter().map(|s| (*s).to_owned()).collect()
}

/// The payload's configs, as the JSON the J-OS runner sent.
fn configs(names: &[&str], groups: &[RuleGroup]) -> String {
    let payload = payload_json(&resolve_entries(&files(names), groups, ROOT));
    let start = payload.find("\"configs\":").unwrap() + "\"configs\":".len();
    let end = payload.find(",\"source_overrides\"").unwrap();
    payload[start..end].to_owned()
}

#[test]
fn absolute_paths_and_the_fixed_protocol_fields() {
    let groups = [group(&["apps/**/*.ts"], &[], r#"{"must-use-result":"error"}"#)];
    assert_eq!(
        payload_json(&resolve_entries(&files(&["apps/a.ts"]), &groups, ROOT)),
        r#"{"version":2,"configs":[{"file_paths":["/repo/apps/a.ts"],"rules":[{"name":"must-use-result"}]}],"source_overrides":null,"report_syntactic":false,"report_semantic":false}"#
    );
}

#[test]
fn a_later_group_overrides_options() {
    let groups = [
        group(&["src/**/*.ts"], &[], r#"{"must-use-result":["error",{"consumers":{}}]}"#),
        group(
            &["src/a.ts"],
            &[],
            r#"{"must-use-result":["error",{"consumers":{"src/b.ts":["x"]}}]}"#,
        ),
    ];
    assert_eq!(
        configs(&["src/a.ts", "src/c.ts"], &groups),
        r#"[{"file_paths":["/repo/src/a.ts"],"rules":[{"name":"must-use-result","options":{"consumers":{"src/b.ts":["x"]}}}]},{"file_paths":["/repo/src/c.ts"],"rules":[{"name":"must-use-result","options":{"consumers":{}}}]}]"#
    );
}

#[test]
fn a_bare_level_keeps_earlier_options() {
    let groups = [
        group(&["src/**/*.ts"], &[], r#"{"r":["error",{"x":1}]}"#),
        group(&["src/a.ts"], &[], r#"{"r":"error"}"#),
    ];
    assert_eq!(
        configs(&["src/a.ts"], &groups),
        r#"[{"file_paths":["/repo/src/a.ts"],"rules":[{"name":"r","options":{"x":1}}]}]"#
    );
}

#[test]
fn off_drops_a_rule_and_a_re_enable_moves_it_last() {
    let groups = [
        group(&["src/**/*.ts"], &[], r#"{"must-use-result":"error","no-ignored-return":"error"}"#),
        group(&["src/**/*.test.ts"], &[], r#"{"must-use-result":"off"}"#),
    ];
    assert_eq!(
        configs(&["src/x.test.ts"], &groups),
        r#"[{"file_paths":["/repo/src/x.test.ts"],"rules":[{"name":"no-ignored-return"}]}]"#
    );
    let again = [
        group(&["src/**/*.ts"], &[], r#"{"a":"error","b":"error"}"#),
        group(&["src/**/*.ts"], &[], r#"{"a":"off"}"#),
        group(&["src/**/*.ts"], &[], r#"{"a":"error"}"#),
    ];
    assert_eq!(
        configs(&["src/x.ts"], &again),
        r#"[{"file_paths":["/repo/src/x.ts"],"rules":[{"name":"b"},{"name":"a"}]}]"#
    );
}

#[test]
fn files_with_the_same_rules_share_an_entry() {
    let groups = [
        group(&["src/**/*.ts"], &[], r#"{"no-ignored-return":"error"}"#),
        group(&["src/b.ts"], &[], r#"{"other-rule":"error"}"#),
    ];
    assert_eq!(
        configs(&["src/z.ts", "src/a.ts", "src/b.ts"], &groups),
        r#"[{"file_paths":["/repo/src/a.ts","/repo/src/z.ts"],"rules":[{"name":"no-ignored-return"}]},{"file_paths":["/repo/src/b.ts"],"rules":[{"name":"no-ignored-return"},{"name":"other-rule"}]}]"#
    );
}

#[test]
fn omits_files_with_no_rules() {
    let groups = [group(&["src/**/*.ts"], &[], r#"{"must-use-result":"off"}"#)];
    assert_eq!(configs(&["src/a.ts"], &groups), "[]");
}

#[test]
fn keeps_every_file_it_is_given() {
    let groups = [group(&["src/**/*.ts"], &[], r#"{"must-use-result":"error"}"#)];
    assert_eq!(
        configs(&["src/a.d.ts"], &groups),
        r#"[{"file_paths":["/repo/src/a.d.ts"],"rules":[{"name":"must-use-result"}]}]"#
    );
}

#[test]
fn skips_files_a_group_ignores() {
    let groups = [group(&["src/**/*.ts"], &["src/**/*.test.ts"], r#"{"must-use-result":"error"}"#)];
    assert_eq!(configs(&["src/a.test.ts"], &groups), "[]");
}

const FILES: [&str; 3] = ["apps/web/src/a.ts", "apps/web/src/modules/b.ts", "apps/tv/src/c.ts"];

fn select(paths: &[&str], cwd: &str) -> Result<Vec<String>, String> {
    select_files(&files(&FILES), &files(paths), ROOT, cwd)
}

#[test]
fn select_with_no_paths_selects_every_file() {
    assert_eq!(select(&[], ROOT), Ok(files(&FILES)));
}

#[test]
fn select_a_directory() {
    assert_eq!(
        select(&["apps/web/src"], ROOT),
        Ok(files(&["apps/web/src/a.ts", "apps/web/src/modules/b.ts"]))
    );
}

#[test]
fn select_dot_slash_absolute_and_trailing_slash_alike() {
    let expected = Ok(files(&["apps/tv/src/c.ts"]));
    assert_eq!(select(&["./apps/tv/src"], ROOT), expected);
    assert_eq!(select(&["apps/tv/src/"], ROOT), expected);
    assert_eq!(select(&["/repo/apps/tv/src"], ROOT), expected);
}

#[test]
fn select_reads_paths_from_the_working_directory() {
    assert_eq!(select(&["./src"], "/repo/apps"), Err("./src".into()));
    assert_eq!(select(&["."], "/repo/apps/tv"), Ok(files(&["apps/tv/src/c.ts"])));
}

#[test]
fn select_names_a_path_that_selects_nothing() {
    assert_eq!(select(&["apps/web/src", "nope"], ROOT), Err("nope".into()));
    assert_eq!(select(&["../elsewhere"], ROOT), Err("../elsewhere".into()));
}
