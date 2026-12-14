//! Port of `J-Floor/tsgolint`'s `internal/rules/solid_components_return_once/solid_components_return_once_test.go`.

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
fn solid_components_return_once_matches_go_tests() {
    let fixture_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/minimal");
    let valid_cases = vec![
        valid(
            "function Component() {
      return <div />;
    }",
        ),
        valid(
            "function someFunc() {
      if (condition) {
        return 5;
      }
      return 10;
    }",
        ),
        valid(
            "function notAComponent() {
      if (condition) {
        return <div />;
      }
      return <div />;
    }",
        ),
        valid(
            "callback(() => {
      if (condition) {
        return <div />;
      }
      return <div />;
    });",
        ),
        valid(
            "function Component() {
      const renderContent = () => {
        if (false) return <></>;
        return <></>;
      }
      return <>{renderContent()}</>;
    }",
        ),
        valid(
            "function Component() {
      function renderContent() {
        if (false) return <></>;
        return <></>;
      }
      return <>{renderContent()}</>;
    }",
        ),
        valid(
            "function Component() {
      const renderContent = () => {
        const renderContentInner = () => {
          // ifs in render functions are fine no matter what nesting level this is
          if (false) return;
          return <></>;
        };
        return <>{renderContentInner()}</>;
      };
      return <></>;
    }",
        ),
        valid(
            "function Component() {
      return <>{hoisted()}</>;
      function hoisted() {
        return 'hoisted';
      }
    }",
        ),
        valid(
            "function Component() {
      return <></>;
      const hoisted = 'hoisted';
    }",
        ),
        valid(
            "function Component() {
      return <></>;
      class Hoisted {}
    }",
        ),
        valid(
            "function Foo(){ const h = { calc(){ if (x) return 1; return 2; } }; return <div>{h.calc()}</div>; }",
        ),
        valid("function Bar(){ return <div {...{ get x() { return 1 } }} />; }"),
    ];
    let invalid_cases = vec![
        // Early returns
        invalid(
            "function Component() {
        if (condition) {
          return <div />;
        };
        return <span />;
      }",
            "noEarlyReturn",
        ),
        invalid(
            "const Component = () => {
        if (condition) {
          return <div />;
        }
        return <span />;
      }",
            "noEarlyReturn",
        ),
        invalid(
            "const Component = () => {
        if (condition) {
          return <div />;
        }
        return <span />;
        function hoisted() {}
      }",
            "noEarlyReturn",
        ),
        // Balanced ternaries
        invalid(
            "function Component() {
  return Math.random() > 0.5 ? <div>Big!</div> : <div>Small!</div>;
}",
            "noConditionalReturn",
        ),
        invalid(
            "function Component() {
  return Math.random() > 0.5 ? <div>Big!</div> : \"Small!\";
}",
            "noConditionalReturn",
        ),
        // Ternaries with clear fallback
        invalid(
            "function Component() {
  return Math.random() > 0.5 ? (
    <div>
      Big!
      No, really big!
    </div>
  ) : <div>Small!</div>;
}",
            "noConditionalReturn",
        ),
        // Switch/Match
        invalid(
            "function Component(props) {
  return props.cond1 ? (
    <div>Condition 1</div>
  ) : Boolean(props.cond2) ? (
    <div>Not condition 1, but condition 2</div>
  ) : (
    <div>Neither condition 1 or 2</div>
  );
}",
            "noConditionalReturn",
        ),
        // Logical
        invalid(
            "function Component(props) {
  return !!props.cond && <div>Conditional</div>;
}",
            "noConditionalReturn",
        ),
        invalid(
            "function Component(props) {
  return props.primary || <div>{props.secondaryText}</div>;
}",
            "noConditionalReturn",
        ),
        // HOCs
        invalid(
            "HOC(() => {
        if (condition) {
          return <div />;
        }
        return <div />;
      });",
            "noEarlyReturn",
        ),
        InvalidCase::new(
            "const o = { Render() { if (x) return null; return <div/>; } };",
            "react.tsx",
            vec![ExpectedError::at("noEarlyReturn", 1, 31)],
        ),
        InvalidCase::new(
            "class K { render() { if (x) return null; return <div/> } }",
            "react.tsx",
            vec![ExpectedError::at("noEarlyReturn", 1, 29)],
        ),
        invalid(
            "function Component(cond: boolean) {\n  return cond ? (\n <a />\n ) : <b>\n x</b>;\n}",
            "noConditionalReturn",
        ),
    ];
    run_rule_tester(&fixture_dir, "solid-components-return-once", &valid_cases, &invalid_cases);
}

#[test]
fn solid_components_return_once_fixes_match_go_tests() {
    let fixture_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/minimal");
    let cwd = fixture_dir.to_string_lossy().replace('\\', "/");
    let base = cwd.trim_end_matches('/');

    let fix_cases: &[(&str, &str)] = &[
        (
            "function Component() {
  return Math.random() > 0.5 ? <div>Big!</div> : <div>Small!</div>;
}",
            "function Component() {
  return <>{Math.random() > 0.5 ? <div>Big!</div> : <div>Small!</div>}</>;
}",
        ),
        (
            "function Component() {
  return Math.random() > 0.5 ? <div>Big!</div> : \"Small!\";
}",
            "function Component() {
  return <>{Math.random() > 0.5 ? <div>Big!</div> : \"Small!\"}</>;
}",
        ),
        (
            "function Component() {
  return Math.random() > 0.5 ? (
    <div>
      Big!
      No, really big!
    </div>
  ) : <div>Small!</div>;
}",
            "function Component() {
  return <Show when={Math.random() > 0.5} fallback={<div>Small!</div>}><div>
      Big!
      No, really big!
    </div></Show>;
}",
        ),
        (
            "function Component(props) {
  return props.cond1 ? (
    <div>Condition 1</div>
  ) : Boolean(props.cond2) ? (
    <div>Not condition 1, but condition 2</div>
  ) : (
    <div>Neither condition 1 or 2</div>
  );
}",
            "function Component(props) {
  return <Switch fallback={<div>Neither condition 1 or 2</div>}>
<Match when={props.cond1}><div>Condition 1</div></Match>
<Match when={Boolean(props.cond2)}><div>Not condition 1, but condition 2</div></Match>
</Switch>;
}",
        ),
        (
            "function Component(props) {
  return !!props.cond && <div>Conditional</div>;
}",
            "function Component(props) {
  return <Show when={!!props.cond}><div>Conditional</div></Show>;
}",
        ),
        (
            "function Component(cond: boolean) {\n  return cond ? (\n <a />\n ) : <b>\n x</b>;\n}",
            "function Component(cond: boolean) {\n  return <>{cond ? (\n <a />\n ) : <b>\n x</b>}</>;\n}",
        ),
    ];

    let mut configs = Vec::new();
    let mut overrides = OrderedMap::default();
    let mut expected: BTreeMap<String, (&str, &str)> = BTreeMap::new();
    for (idx, &(code, output)) in fix_cases.iter().enumerate() {
        let path = format!("{base}/__fix_{idx:04}.tsx");
        overrides.insert(path.clone(), code.to_owned());
        expected.insert(path.clone(), (code, output));
        configs.push(Config {
            file_paths: vec![path],
            rules: vec![ConfiguredRule {
                name: "solid-components-return-once".into(),
                options: Value::Null,
            }],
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
