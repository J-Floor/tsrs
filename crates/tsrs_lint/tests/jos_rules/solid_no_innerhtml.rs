//! Port of `J-Floor/tsgolint`'s `internal/rules/solid_no_innerhtml/solid_no_innerhtml_test.go`.

use std::collections::BTreeMap;
use std::path::Path;

use tsrs_core::collections::OrderedMap;
use tsrs_core::json::Value;
use tsrs_lint::engine::Options;
use tsrs_lint::headless;
use tsrs_lint::payload::{Config, ConfiguredRule, Payload};
use tsrs_lint::protocol::MessageType;

use crate::helpers::{ExpectedError, InvalidCase, ValidCase, run_rule_tester};

fn valid(code: &str) -> ValidCase {
    ValidCase::new(code, "react.tsx")
}

fn invalid(code: &str, options: Option<&str>, id: &'static str) -> InvalidCase {
    let case = InvalidCase::new(code, "react.tsx", vec![ExpectedError::id(id)]);
    match options {
        Some(opts) => case.with_options(opts),
        None => case,
    }
}

fn apply_fixes(source: &str, fixes: &[(usize, usize, String)]) -> String {
    let mut sorted = fixes.to_vec();
    sorted.sort_by_key(|&(pos, end, _)| (pos, end));
    let mut out = String::new();
    let mut cursor = 0usize;
    for (pos, end, text) in sorted {
        assert!(cursor <= pos && pos <= end && end <= source.len(), "invalid fix range");
        out.push_str(&source[cursor..pos]);
        out.push_str(&text);
        cursor = end;
    }
    out.push_str(&source[cursor..]);
    out
}

fn json_usize(v: &Value) -> usize {
    match v {
        Value::Integer(n) => *n as usize,
        Value::Number(n) => *n as usize,
        other => panic!("expected numeric range bound, got {other:?}"),
    }
}

#[test]
fn solid_no_innerhtml_matches_go_tests() {
    let fixture_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/minimal");
    let valid_cases = vec![
        valid("let el = <div prop1 prop2={2}>Hello world!</div>"),
        valid("let el = <Box prop1 prop2={2}>Hello world!</Box>"),
        valid("let el = <div prop1 prop2={2} innerHTML=\"<p>Hello</p><p>world!</p>\" />"),
        valid("let el = <div prop1 prop2={2} innerHTML={\"<p>Hello</p>\" + \"<p>world!</p>\"} />"),
        valid("let el = <div prop1 prop2={2} innerHTML=\"<p>Hello</p><p>world!</p>\"></div>"),
        valid("let el = <div innerHTML=\"&lt;p&gt;Hello&lt;/p&gt;\" />"),
        valid("let el = <div innerHTML={\"<p>x</p>\" as string} />"),
    ];
    let invalid_cases = vec![
        invalid(
            "let el = <div prop1 prop2={2} innerHTML=\"<p>Hello</><p>world!</p>\" />",
            Some(r#"{"allowStatic":false}"#),
            "dangerous",
        ),
        invalid(
            "let el = <div innerHTML={\"<p>Hello</p><p>world!</p>\"} />",
            Some(r#"{"allowStatic":false}"#),
            "dangerous",
        ),
        invalid(
            "let el = <div prop1 prop2={2} innerHTML={\"<p>Hello</p>\" + \"<p>world!</p>\"} />",
            Some(r#"{"allowStatic":false}"#),
            "dangerous",
        ),
        invalid("let el = <div prop1 prop2={2} innerHTML={Math.random()} />", None, "dangerous"),
        invalid("let el = <div prop1 prop2={2} innerHTML=\"Hello world!\" />", None, "notHtml"),
        invalid(
            "
        let el = (
          <div prop1 prop2={2} innerHTML=\"<p>Hello</p><p>world!</p>\">
            <p>Child element content</p>
          </div>
        );
      ",
            None,
            "conflict",
        ),
        invalid(
            "
        let el = (
          <div prop1 prop2={2} innerHTML=\"<p>Hello</p><p>world!</p>\">
            <p>Child element content 1</p>
            <p>Child element context 2</p>
          </div>
        );
      ",
            None,
            "conflict",
        ),
        invalid(
            "
        let el = (
          <div prop1 prop2={2} innerHTML=\"<p>Hello</p><p>world!</p>\">
            {\"Child text content\"}
          </div>
        );
      ",
            None,
            "conflict",
        ),
        invalid(
            "
        let el = (
          <div prop1 prop2={2} innerHTML=\"<p>Hello</p><p>world!</p>\">
            {identifier}
          </div>
        );
      ",
            None,
            "conflict",
        ),
        invalid(
            "let el = <div dangerouslySetInnerHTML={{ __html: \"<p>Hello</p><p>world!</p>\" }} />",
            None,
            "dangerouslySetInnerHTML",
        ),
        invalid(
            "let el = <div dangerouslySetInnerHTML={{ __html: (html) }} />",
            None,
            "dangerouslySetInnerHTML",
        ),
        invalid("let el = <div innerHTML={1 + 2} />", None, "notHtml"),
        invalid("let el = <div dangerouslySetInnerHTML={foo} />", None, "dangerouslySetInnerHTML"),
        invalid("let el = <div dangerouslySetInnerHTML={{}} />", None, "dangerouslySetInnerHTML"),
    ];
    run_rule_tester(&fixture_dir, "solid-no-innerhtml", &valid_cases, &invalid_cases);
}

#[test]
fn solid_no_innerhtml_fixes_and_suggestions_match_go_tests() {
    let fixture_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/minimal");
    let cwd = fixture_dir.to_string_lossy().replace('\\', "/");
    let base = cwd.trim_end_matches('/');

    let fix_cases: &[(&str, Option<&str>)] = &[
        (
            "let el = <div dangerouslySetInnerHTML={{ __html: \"<p>Hello</p><p>world!</p>\" }} />",
            Some("let el = <div innerHTML={\"<p>Hello</p><p>world!</p>\"} />"),
        ),
        (
            "let el = <div dangerouslySetInnerHTML={{ __html: (html) }} />",
            Some("let el = <div innerHTML={html} />"),
        ),
        ("let el = <div dangerouslySetInnerHTML={foo} />", None),
        ("let el = <div dangerouslySetInnerHTML={{}} />", None),
    ];

    let suggestion_cases: &[(&str, &str, &str)] = &[
        (
            "let el = <div prop1 prop2={2} innerHTML=\"Hello world!\" />",
            "useInnerText",
            "let el = <div prop1 prop2={2} innerText=\"Hello world!\" />",
        ),
        (
            "let el = <div innerHTML={1 + 2} />",
            "useInnerText",
            "let el = <div innerText={1 + 2} />",
        ),
    ];

    let mut configs = Vec::new();
    let mut overrides = OrderedMap::default();
    let mut expected_fixes: BTreeMap<String, (&str, Option<&str>)> = BTreeMap::new();
    let mut expected_suggestions: BTreeMap<String, (&str, &str, &str)> = BTreeMap::new();

    for (idx, &(code, out)) in fix_cases.iter().enumerate() {
        let path = format!("{base}/__fix_{idx:04}.tsx");
        overrides.insert(path.clone(), code.to_owned());
        expected_fixes.insert(path.clone(), (code, out));
        configs.push(Config {
            file_paths: vec![path],
            rules: vec![ConfiguredRule { name: "solid-no-innerhtml".into(), options: Value::Null }],
        });
    }

    for (idx, &(code, msg_id, out)) in suggestion_cases.iter().enumerate() {
        let path = format!("{base}/__sugg_{idx:04}.tsx");
        overrides.insert(path.clone(), code.to_owned());
        expected_suggestions.insert(path.clone(), (code, msg_id, out));
        configs.push(Config {
            file_paths: vec![path],
            rules: vec![ConfiguredRule { name: "solid-no-innerhtml".into(), options: Value::Null }],
        });
    }

    let payload = Payload {
        configs,
        source_overrides: overrides,
        report_syntactic: false,
        report_semantic: false,
    };
    let frames = headless::run_payload(
        payload,
        Options { fix: true, fix_suggestions: true, ..Options::default() },
        cwd,
    )
    .expect("engine run failed");

    let mut fixes_by_file: BTreeMap<String, Vec<(usize, usize, String)>> = BTreeMap::new();
    let mut suggestions_by_file: BTreeMap<String, Vec<(String, Vec<(usize, usize, String)>)>> =
        BTreeMap::new();

    for (msg_type, body) in frames {
        if msg_type != MessageType::Diagnostic {
            continue;
        }
        let Value::Object(obj) = body else { panic!("expected object") };
        let Value::String(path) = &obj["file_path"] else { panic!("missing file_path") };
        if let Some(Value::Array(arr)) = obj.get("fixes") {
            let entry = fixes_by_file.entry(path.clone()).or_default();
            for item in arr {
                let Value::Object(fix_obj) = item else { panic!("expected fix object") };
                let Value::String(text) = &fix_obj["text"] else { panic!("missing fix text") };
                let Value::Object(range) = &fix_obj["range"] else { panic!("missing fix range") };
                entry.push((json_usize(&range["pos"]), json_usize(&range["end"]), text.clone()));
            }
        }
        if let Some(Value::Array(arr)) = obj.get("suggestions") {
            let entry = suggestions_by_file.entry(path.clone()).or_default();
            for item in arr {
                let Value::Object(sugg_obj) = item else { panic!("expected suggestion object") };
                let Value::Object(msg) = &sugg_obj["message"] else { panic!("missing message") };
                let Value::String(id) = &msg["id"] else { panic!("missing suggestion id") };
                let mut sugg_fixes = Vec::new();
                if let Some(Value::Array(f_arr)) = sugg_obj.get("fixes") {
                    for f in f_arr {
                        let Value::Object(fix_obj) = f else { panic!("expected fix object") };
                        let Value::String(text) = &fix_obj["text"] else { panic!("missing text") };
                        let Value::Object(range) = &fix_obj["range"] else {
                            panic!("missing range")
                        };
                        sugg_fixes.push((
                            json_usize(&range["pos"]),
                            json_usize(&range["end"]),
                            text.clone(),
                        ));
                    }
                }
                entry.push((id.clone(), sugg_fixes));
            }
        }
    }

    for (path, (code, expected_out)) in expected_fixes {
        let fixes = fixes_by_file.get(&path).map_or(&[][..], Vec::as_slice);
        match expected_out {
            None => assert!(fixes.is_empty(), "expected no fixes for {path}:\n{code}"),
            Some(out) => {
                assert!(!fixes.is_empty(), "expected fixes for {path}:\n{code}");
                assert_eq!(apply_fixes(code, fixes), out, "fix mismatch for {path}");
            }
        }
    }

    for (path, (code, exp_id, exp_out)) in expected_suggestions {
        let suggestions = suggestions_by_file.get(&path).map_or(&[][..], Vec::as_slice);
        assert_eq!(suggestions.len(), 1, "expected 1 suggestion for {path}");
        assert_eq!(suggestions[0].0, exp_id);
        assert_eq!(apply_fixes(code, &suggestions[0].1), exp_out);
    }
}
