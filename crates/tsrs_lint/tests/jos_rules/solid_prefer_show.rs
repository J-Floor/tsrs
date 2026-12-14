//! Port of `J-Floor/tsgolint`'s `internal/rules/solid_prefer_show/solid_prefer_show_test.go`.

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

fn invalid(code: &str, id: &'static str) -> InvalidCase {
    InvalidCase::new(code, "react.tsx", vec![ExpectedError::id(id)])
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
fn solid_prefer_show_matches_go_tests() {
    let fixture_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/minimal");
    let valid_cases = vec![
        valid(
            "function Component(props) {
      return <Show when={props.cond}>Content</Show>;
    }",
        ),
        valid(
            "function Component(props) {
      return <Show when={props.cond} fallback=\"Fallback\">Content</Show>;
    }",
        ),
    ];
    let invalid_cases = vec![
        invalid(
            "
      function Component(props) {
        return <div>{props.cond && <span>Content</span>}</div>;
      }",
            "preferShowAnd",
        ),
        invalid(
            "
      function Component(props) {
        return <>{props.cond && <span>Content</span>}</>;
      }",
            "preferShowAnd",
        ),
        invalid(
            "
      function Component(props) {
        return (
          <div>
            {props.cond ? (
              <span>Content</span> 
            ) : (
              <span>Fallback</span>
            )}
          </div>
        );
      }",
            "preferShowTernary",
        ),
        invalid(
            "
      function Component(props) {
        return (
          <For each={props.someList}>
            {(listItem) => listItem.cond && <span>Content</span>}
          </For>
        );
      }",
            "preferShowAnd",
        ),
        invalid(
            "
      function Component(props) {
        return (
          <For each={props.someList}>
            {(listItem) => (listItem.cond ? (
              <span>Content</span> 
            ) : (
              <span>Fallback</span>
            ))}
          </For>
        );
      }",
            "preferShowTernary",
        ),
    ];
    run_rule_tester(&fixture_dir, "solid-prefer-show", &valid_cases, &invalid_cases);
}

#[test]
fn solid_prefer_show_fixes_match_go_tests() {
    let fixture_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/minimal");
    let cwd = fixture_dir.to_string_lossy().replace('\\', "/");
    let base = cwd.trim_end_matches('/');

    let fix_cases: &[(&str, &str)] = &[
        (
            "
      function Component(props) {
        return <div>{props.cond && <span>Content</span>}</div>;
      }",
            "
      function Component(props) {
        return <div><Show when={props.cond}><span>Content</span></Show></div>;
      }",
        ),
        (
            "
      function Component(props) {
        return <>{props.cond && <span>Content</span>}</>;
      }",
            "
      function Component(props) {
        return <><Show when={props.cond}><span>Content</span></Show></>;
      }",
        ),
        (
            "
      function Component(props) {
        return (
          <div>
            {props.cond ? (
              <span>Content</span> 
            ) : (
              <span>Fallback</span>
            )}
          </div>
        );
      }",
            "
      function Component(props) {
        return (
          <div>
            <Show when={props.cond} fallback={<span>Fallback</span>}><span>Content</span></Show>
          </div>
        );
      }",
        ),
        (
            "
      function Component(props) {
        return (
          <For each={props.someList}>
            {(listItem) => listItem.cond && <span>Content</span>}
          </For>
        );
      }",
            "
      function Component(props) {
        return (
          <For each={props.someList}>
            {(listItem) => <Show when={listItem.cond}><span>Content</span></Show>}
          </For>
        );
      }",
        ),
        (
            "
      function Component(props) {
        return (
          <For each={props.someList}>
            {(listItem) => (listItem.cond ? (
              <span>Content</span> 
            ) : (
              <span>Fallback</span>
            ))}
          </For>
        );
      }",
            "
      function Component(props) {
        return (
          <For each={props.someList}>
            {(listItem) => (<Show when={listItem.cond} fallback={<span>Fallback</span>}><span>Content</span></Show>)}
          </For>
        );
      }",
        ),
    ];

    let mut configs = Vec::new();
    let mut overrides = OrderedMap::default();
    let mut expected: BTreeMap<String, (&str, &str)> = BTreeMap::new();
    for (idx, &(code, out)) in fix_cases.iter().enumerate() {
        let path = format!("{base}/__fix_{idx:04}.tsx");
        overrides.insert(path.clone(), code.to_owned());
        expected.insert(path.clone(), (code, out));
        configs.push(Config {
            file_paths: vec![path],
            rules: vec![ConfiguredRule { name: "solid-prefer-show".into(), options: Value::Null }],
        });
    }

    let payload = Payload {
        configs,
        source_overrides: overrides,
        report_syntactic: false,
        report_semantic: false,
    };
    let frames = headless::run_payload(payload, Options { fix: true, ..Options::default() }, cwd)
        .expect("engine run failed");

    let mut fixes_by_file: BTreeMap<String, Vec<(usize, usize, String)>> = BTreeMap::new();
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
    }

    for (path, (code, expected_out)) in expected {
        let fixes = fixes_by_file.get(&path).map_or(&[][..], Vec::as_slice);
        assert!(!fixes.is_empty(), "expected fixes for {path}:\n{code}");
        assert_eq!(apply_fixes(code, fixes), expected_out, "fix mismatch for {path}");
    }
}
