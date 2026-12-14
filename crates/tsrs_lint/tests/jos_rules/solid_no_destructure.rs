//! Port of `J-Floor/tsgolint`'s `internal/rules/solid_no_destructure/solid_no_destructure_test.go`.

use std::collections::BTreeMap;
use std::path::Path;

use tsrs_core::collections::OrderedMap;
use tsrs_core::json::{self, Value};
use tsrs_lint::engine::Options;
use tsrs_lint::headless;
use tsrs_lint::payload::{Config, ConfiguredRule, Payload};
use tsrs_lint::protocol::MessageType;

use crate::helpers::{ExpectedError, InvalidCase, ValidCase, run_rule_tester};

const SOLID2: &str = r#"{"solidVersion":2}"#;

fn valid(code: &str) -> ValidCase {
    ValidCase::new(code, "react.tsx")
}

fn reported(code: &str, options: Option<&str>) -> InvalidCase {
    let case = InvalidCase::new(code, "react.tsx", vec![ExpectedError::id("noDestructure")]);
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
fn solid_no_destructure_matches_go_tests() {
    let fixture_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/minimal");
    let valid_cases = vec![
        valid("export const R = (...{ length }: number[]) => <div>{length}</div>;"),
        valid("let Component = props => <div />"),
        valid("let Component = (props) => <div />"),
        valid("let Component = (props) => { return <div />; }"),
        valid("let Component = (props) => (<div />)"),
        valid("let Component = props => null"),
        valid("let Component = (props) => <div a={props.a} />"),
        valid(
            "let Component = (props) => { 
      const [local, rest] = splitProps(props, ['a']);
      return <div a={local.a} b={rest.b} />;
    }",
        ),
        valid(
            "let Component = props => {
      const { a } = someFunction();
      return <div a={a} />
    }",
        ),
        valid("let NotAComponent = ({ a }, more, params) => <div a={a} />"),
        valid(
            "let Component = props => {
      let inner = ({ a, ...rest }) => a;
      let a = inner({ a: 5 });
      return <div a={a} />;
    }",
        ),
        valid(
            "
    let Component = props => {
      let { a } = props;
      return <div a={a} />;
    }",
        ),
        valid("let element = <div />"),
        valid(
            "let Component = (props) => <ul>{props.items.map(({ id, name }) => <li id={id}>{name}</li>)}</ul>;",
        ),
        valid("let rows = items.map(({ id }) => <tr id={id} />);"),
        valid(
            "let Component = (props) => <For each={props.items}>{({ id }) => <li id={id} />}</For>;",
        ),
        valid("let renderItem = ({ id, name }) => <li id={id}>{name}</li>;"),
        valid("function renderRow({ cells }) { return <tr>{cells}</tr>; }"),
        valid("let Component = (props: Props) => <div />;"),
    ];

    let invalid_cases = vec![
        // reported without an autofix when the fix can't be faithful (#261)
        reported("export const A = ({ user: { name } }) => <div>{name}</div>;", None),
        reported("export const A = ({ items: [first] }) => <div>{first}</div>;", None),
        reported(
            "export const Outer = (props) => {
  const Inner = ({ label }) => <div>{label}: {props.title}</div>;
  return <Inner label=\"hi\" />;
};",
            None,
        ),
        reported(
            "export const C = ({ a }) => {
  const props = { b: 1 };
  return <div>{a}{props.b}</div>;
};",
            None,
        ),
        reported(
            "export const C = ({ a }) => {
  const f = (props) => props.x + a;
  return <div>{f({ x: 1 })}</div>;
};",
            None,
        ),
        reported("export const D = ({ a, b = a }) => <div>{b}</div>;", None),
        reported("export const D = ({ a: x, b = x }) => <div>{b}</div>;", None),
        // fixable cases
        reported("export const P = ({ props }) => <div>{props}</div>;", None),
        reported("let Component = ({}) => <div />", None),
        reported("let Component = ({ a }) => <div a={a} />", None),
        reported("let Component = ({ a }) => (<div a={a} />)", None),
        reported("let Component = ({ a: A }) => <div a={A} />", None),
        reported("let Component = ({ 'a': A }) => <div a={A} />", None),
        reported("let Component = ({ ['a' + '']: a }) => <div a={a} />", None),
        reported("let Component = ({ ['a' + '']: a, b }) => <div a={a} b={b} />", None),
        reported("let Component = ({ a = 5 }) => <div a={a} />", None),
        reported("let Component = ({ a = 5 }) => (<div a={a} />)", None),
        reported("let Component = ({ a: A = 5 }) => <div a={A} />", None),
        reported("let Component = ({ 'a': A = 5 }) => <div a={A} />", None),
        reported("let Component = ({ ['a' + '']: a = 5 }) => <div a={a} />", None),
        reported(
            "let Component = ({ ['a' + '']: a = 5, b = 10, c }) => <div a={a} b={b} c={c} />",
            None,
        ),
        reported(
            "let Component = ({ a = 5 }) => { 
        return <div a={a} />; 
      }",
            None,
        ),
        reported(
            "let Component = ({ a = 5 }) => { 
        various();
        statements();
        return <div a={a} />; 
      }",
            None,
        ),
        reported("let Component = ({ ...rest }) => <div a={rest.a} />", None),
        reported("let Component = ({ a, ...rest }) => <div a={a} />", None),
        reported("let Component = ({ a, ...rest }) => (<div a={a} />)", None),
        reported("let Component = ({ a, ...other }) => <div a={a} />", None),
        reported("let Component = ({ a, ...rest }) => <div a={a} b={rest.b} />", None),
        reported("let Component = ({ a: A, ...rest }) => <div a={A} />", None),
        reported("let Component = ({ 'a': A, ...rest }) => <div a={A} />", None),
        reported("let Component = ({ ['a' + '']: A, ...rest }) => <div a={A} />", None),
        reported(
            "let Component = ({ ['a' + '']: A, ...rest }) => <div a={A} b={rest.b} />",
            None,
        ),
        reported(
            "let Component = ({ a = 5, ...rest }) => { 
        return <div a={a} b={rest.b} />; 
      }",
            None,
        ),
        reported("let Component = ({ a = 5, ...rest }) => (<div a={a} b={rest.b} />)", None),
        reported(
            "let Component = ({ ['a' + '']: A = 5, ...rest }) => <div a={A} b={rest.b} />",
            None,
        ),
        reported(
            "let Component = ({ prop1, prop2 }: Props) => <div p1={prop1} p2={prop2} />;",
            None,
        ),
        reported("let Component = Memoize(({ a }) => <div a={a} />);", None),
        // Solid 2.0
        reported(
            "export const Btn = ({ size = \"md\", ...rest }) => <button class={size} {...rest} />;",
            Some(SOLID2),
        ),
        reported(
            "export const Btn = ({ size = \"md\" }) => <button class={size} />;",
            Some(SOLID2),
        ),
        reported(
            "import { createSignal } from \"solid-js\";
export const Btn = ({ size, ...rest }) => <button class={size} {...rest} />;",
            Some(SOLID2),
        ),
        reported(
            "import { omit } from \"solid-js\";
export const Btn = ({ ...others }) => <button {...others} />;",
            Some(SOLID2),
        ),
        reported(
            "import \"./styles.css\";
export const Btn = ({ size = \"md\" }) => <button class={size} />;",
            Some(SOLID2),
        ),
        reported("export const Pre = ({ a }: {a:number}) => <div>{++a}</div>;", None),
        reported(
            "export const Neg = ({ show }: {show:boolean}) => <div>{!show && \"x\"}</div>;",
            None,
        ),
        reported("export const Neg2 = ({ a }: {a:number}) => <div>{-a}</div>;", None),
        InvalidCase::new(
            "export const T = ({ a }: any) => <div>{a}</div>;",
            "react.tsx",
            vec![ExpectedError::at("noDestructure", 1, 19)],
        ),
    ];

    run_rule_tester(&fixture_dir, "solid-no-destructure", &valid_cases, &invalid_cases);
}

#[test]
#[expect(
    clippy::literal_string_with_formatting_args,
    reason = "TypeScript type literal fixture strings contain `{a:number}`"
)]
fn solid_no_destructure_fixes_and_ranges_match_go_tests() {
    let fixture_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/minimal");
    let cwd = fixture_dir.to_string_lossy().replace('\\', "/");
    let base = cwd.trim_end_matches('/');

    let cases: &[(&str, Option<&str>, Option<&str>)] = &[
        // unfixable cases must emit no fixes
        ("export const A = ({ user: { name } }) => <div>{name}</div>;", None, None),
        ("export const A = ({ items: [first] }) => <div>{first}</div>;", None, None),
        (
            "export const Outer = (props) => {
  const Inner = ({ label }) => <div>{label}: {props.title}</div>;
  return <Inner label=\"hi\" />;
};",
            None,
            None,
        ),
        (
            "export const C = ({ a }) => {
  const props = { b: 1 };
  return <div>{a}{props.b}</div>;
};",
            None,
            None,
        ),
        (
            "export const C = ({ a }) => {
  const f = (props) => props.x + a;
  return <div>{f({ x: 1 })}</div>;
};",
            None,
            None,
        ),
        ("export const D = ({ a, b = a }) => <div>{b}</div>;", None, None),
        ("export const D = ({ a: x, b = x }) => <div>{b}</div>;", None, None),
        // fixable cases
        (
            "export const P = ({ props }) => <div>{props}</div>;",
            None,
            Some("export const P = (props) => <div>{props.props}</div>;"),
        ),
        ("let Component = ({}) => <div />", None, Some("let Component = (props) => <div />")),
        (
            "let Component = ({ a }) => <div a={a} />",
            None,
            Some("let Component = (props) => <div a={props.a} />"),
        ),
        (
            "let Component = ({ a }) => (<div a={a} />)",
            None,
            Some("let Component = (props) => (<div a={props.a} />)"),
        ),
        (
            "let Component = ({ a: A }) => <div a={A} />",
            None,
            Some("let Component = (props) => <div a={props.a} />"),
        ),
        (
            "let Component = ({ 'a': A }) => <div a={A} />",
            None,
            Some("let Component = (props) => <div a={props['a']} />"),
        ),
        (
            "let Component = ({ ['a' + '']: a }) => <div a={a} />",
            None,
            Some("let Component = (props) => <div a={props['a' + '']} />"),
        ),
        (
            "let Component = ({ ['a' + '']: a, b }) => <div a={a} b={b} />",
            None,
            Some("let Component = (props) => <div a={props['a' + '']} b={props.b} />"),
        ),
        (
            "let Component = ({ a = 5 }) => <div a={a} />",
            None,
            Some(
                "import { mergeProps } from \"solid-js\";
let Component = (_props) => {
  const props = mergeProps({ a: 5 }, _props);
  return (<div a={props.a} />);
}",
            ),
        ),
        (
            "let Component = ({ a = 5 }) => (<div a={a} />)",
            None,
            Some(
                "import { mergeProps } from \"solid-js\";
let Component = (_props) => {
  const props = mergeProps({ a: 5 }, _props);
  return (<div a={props.a} />);
}",
            ),
        ),
        (
            "let Component = ({ a: A = 5 }) => <div a={A} />",
            None,
            Some(
                "import { mergeProps } from \"solid-js\";
let Component = (_props) => {
  const props = mergeProps({ a: 5 }, _props);
  return (<div a={props.a} />);
}",
            ),
        ),
        (
            "let Component = ({ 'a': A = 5 }) => <div a={A} />",
            None,
            Some(
                "import { mergeProps } from \"solid-js\";
let Component = (_props) => {
  const props = mergeProps({ 'a': 5 }, _props);
  return (<div a={props['a']} />);
}",
            ),
        ),
        (
            "let Component = ({ ['a' + '']: a = 5 }) => <div a={a} />",
            None,
            Some(
                "import { mergeProps } from \"solid-js\";
let Component = (_props) => {
  const props = mergeProps({ ['a' + '']: 5 }, _props);
  return (<div a={props['a' + '']} />);
}",
            ),
        ),
        (
            "let Component = ({ ['a' + '']: a = 5, b = 10, c }) => <div a={a} b={b} c={c} />",
            None,
            Some(
                "import { mergeProps } from \"solid-js\";
let Component = (_props) => {
  const props = mergeProps({ ['a' + '']: 5, b: 10 }, _props);
  return (<div a={props['a' + '']} b={props.b} c={props.c} />);
}",
            ),
        ),
        (
            "let Component = ({ a = 5 }) => { 
        return <div a={a} />; 
      }",
            None,
            Some(
                "import { mergeProps } from \"solid-js\";
let Component = (_props) => { 
          const props = mergeProps({ a: 5 }, _props);
return <div a={props.a} />; 
      }",
            ),
        ),
        (
            "let Component = ({ a = 5 }) => { 
        various();
        statements();
        return <div a={a} />; 
      }",
            None,
            Some(
                "import { mergeProps } from \"solid-js\";
let Component = (_props) => { 
          const props = mergeProps({ a: 5 }, _props);
various();
        statements();
        return <div a={props.a} />; 
      }",
            ),
        ),
        (
            "let Component = ({ ...rest }) => <div a={rest.a} />",
            None,
            Some(
                "import { splitProps } from \"solid-js\";
let Component = (_props) => {
  const [props, rest] = splitProps(_props, []);
  return (<div a={rest.a} />);
}",
            ),
        ),
        (
            "let Component = ({ a, ...rest }) => <div a={a} />",
            None,
            Some(
                "import { splitProps } from \"solid-js\";
let Component = (_props) => {
  const [props, rest] = splitProps(_props, [\"a\"]);
  return (<div a={props.a} />);
}",
            ),
        ),
        (
            "let Component = ({ a, ...rest }) => (<div a={a} />)",
            None,
            Some(
                "import { splitProps } from \"solid-js\";
let Component = (_props) => {
  const [props, rest] = splitProps(_props, [\"a\"]);
  return (<div a={props.a} />);
}",
            ),
        ),
        (
            "let Component = ({ a, ...other }) => <div a={a} />",
            None,
            Some(
                "import { splitProps } from \"solid-js\";
let Component = (_props) => {
  const [props, other] = splitProps(_props, [\"a\"]);
  return (<div a={props.a} />);
}",
            ),
        ),
        (
            "let Component = ({ a, ...rest }) => <div a={a} b={rest.b} />",
            None,
            Some(
                "import { splitProps } from \"solid-js\";
let Component = (_props) => {
  const [props, rest] = splitProps(_props, [\"a\"]);
  return (<div a={props.a} b={rest.b} />);
}",
            ),
        ),
        (
            "let Component = ({ a: A, ...rest }) => <div a={A} />",
            None,
            Some(
                "import { splitProps } from \"solid-js\";
let Component = (_props) => {
  const [props, rest] = splitProps(_props, [\"a\"]);
  return (<div a={props.a} />);
}",
            ),
        ),
        (
            "let Component = ({ 'a': A, ...rest }) => <div a={A} />",
            None,
            Some(
                "import { splitProps } from \"solid-js\";
let Component = (_props) => {
  const [props, rest] = splitProps(_props, ['a']);
  return (<div a={props['a']} />);
}",
            ),
        ),
        (
            "let Component = ({ ['a' + '']: A, ...rest }) => <div a={A} />",
            None,
            Some(
                "import { splitProps } from \"solid-js\";
let Component = (_props) => {
  const [props, rest] = splitProps(_props, ['a' + '']);
  return (<div a={props['a' + '']} />);
}",
            ),
        ),
        (
            "let Component = ({ ['a' + '']: A, ...rest }) => <div a={A} b={rest.b} />",
            None,
            Some(
                "import { splitProps } from \"solid-js\";
let Component = (_props) => {
  const [props, rest] = splitProps(_props, ['a' + '']);
  return (<div a={props['a' + '']} b={rest.b} />);
}",
            ),
        ),
        (
            "let Component = ({ a = 5, ...rest }) => { 
        return <div a={a} b={rest.b} />; 
      }",
            None,
            Some(
                "import { mergeProps, splitProps } from \"solid-js\";
let Component = (_props) => { 
          const [props, rest] = splitProps(mergeProps({ a: 5 }, _props), [\"a\"]);
return <div a={props.a} b={rest.b} />; 
      }",
            ),
        ),
        (
            "let Component = ({ a = 5, ...rest }) => (<div a={a} b={rest.b} />)",
            None,
            Some(
                "import { mergeProps, splitProps } from \"solid-js\";
let Component = (_props) => {
  const [props, rest] = splitProps(mergeProps({ a: 5 }, _props), [\"a\"]);
  return (<div a={props.a} b={rest.b} />);
}",
            ),
        ),
        (
            "let Component = ({ ['a' + '']: A = 5, ...rest }) => <div a={A} b={rest.b} />",
            None,
            Some(
                "import { mergeProps, splitProps } from \"solid-js\";
let Component = (_props) => {
  const [props, rest] = splitProps(mergeProps({ ['a' + '']: 5 }, _props), ['a' + '']);
  return (<div a={props['a' + '']} b={rest.b} />);
}",
            ),
        ),
        (
            "let Component = ({ prop1, prop2 }: Props) => <div p1={prop1} p2={prop2} />;",
            None,
            Some("let Component = (props: Props) => <div p1={props.prop1} p2={props.prop2} />;"),
        ),
        (
            "let Component = Memoize(({ a }) => <div a={a} />);",
            None,
            Some("let Component = Memoize((props) => <div a={props.a} />);"),
        ),
        // Solid 2.0
        (
            "export const Btn = ({ size = \"md\", ...rest }) => <button class={size} {...rest} />;",
            Some(SOLID2),
            Some(
                "import { merge, omit } from \"solid-js\";
export const Btn = (_props) => {
  const props = merge({ size: \"md\" }, _props);
  const rest = omit(props, \"size\");
  return (<button class={props.size} {...rest} />);
};",
            ),
        ),
        (
            "export const Btn = ({ size = \"md\" }) => <button class={size} />;",
            Some(SOLID2),
            Some(
                "import { merge } from \"solid-js\";
export const Btn = (_props) => {
  const props = merge({ size: \"md\" }, _props);
  return (<button class={props.size} />);
};",
            ),
        ),
        (
            "import { createSignal } from \"solid-js\";
export const Btn = ({ size, ...rest }) => <button class={size} {...rest} />;",
            Some(SOLID2),
            Some(
                "import { createSignal, omit } from \"solid-js\";
export const Btn = (props) => {
  const rest = omit(props, \"size\");
  return (<button class={props.size} {...rest} />);
};",
            ),
        ),
        (
            "import { omit } from \"solid-js\";
export const Btn = ({ ...others }) => <button {...others} />;",
            Some(SOLID2),
            Some(
                "import { omit } from \"solid-js\";
export const Btn = (props) => {
  const others = omit(props);
  return (<button {...others} />);
};",
            ),
        ),
        (
            "import \"./styles.css\";
export const Btn = ({ size = \"md\" }) => <button class={size} />;",
            Some(SOLID2),
            Some(
                "import \"./styles.css\";
import { merge } from \"solid-js\";
export const Btn = (_props) => {
  const props = merge({ size: \"md\" }, _props);
  return (<button class={props.size} />);
};",
            ),
        ),
        (
            "export const Pre = ({ a }: {a:number}) => <div>{++a}</div>;",
            None,
            Some("export const Pre = (props: {a:number}) => <div>{++a}</div>;"),
        ),
        (
            "export const Neg = ({ show }: {show:boolean}) => <div>{!show && \"x\"}</div>;",
            None,
            Some("export const Neg = (props: {show:boolean}) => <div>{!props.show && \"x\"}</div>;"),
        ),
        (
            "export const Neg2 = ({ a }: {a:number}) => <div>{-a}</div>;",
            None,
            Some("export const Neg2 = (props: {a:number}) => <div>{-props.a}</div>;"),
        ),
        (
            "export const T = ({ a }: any) => <div>{a}</div>;",
            None,
            Some("export const T = (props: any) => <div>{props.a}</div>;"),
        ),
    ];

    let mut configs = Vec::new();
    let mut overrides = OrderedMap::default();
    let mut expected: BTreeMap<String, (&str, Option<&str>)> = BTreeMap::new();
    let mut typed_range_path = String::new();
    for (idx, &(code, opts, expected_out)) in cases.iter().enumerate() {
        let path = format!("{base}/__fix_{idx:04}.tsx");
        if code == "export const T = ({ a }: any) => <div>{a}</div>;" {
            typed_range_path.clone_from(&path);
        }
        overrides.insert(path.clone(), code.to_owned());
        expected.insert(path.clone(), (code, expected_out));
        let options = match opts {
            None => Value::Null,
            Some(raw) => json::unmarshal(raw).expect("valid options"),
        };
        configs.push(Config {
            file_paths: vec![path],
            rules: vec![ConfiguredRule { name: "solid-no-destructure".into(), options }],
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
    let mut ranges_by_file: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    for (msg_type, body) in frames {
        if msg_type != MessageType::Diagnostic {
            continue;
        }
        let Value::Object(obj) = body else { panic!("expected object") };
        let Value::String(path) = &obj["file_path"] else { panic!("missing file_path") };
        let Value::Object(diag_range) = &obj["range"] else { panic!("missing range") };
        ranges_by_file.insert(
            path.clone(),
            (json_usize(&diag_range["pos"]), json_usize(&diag_range["end"])),
        );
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
        match expected_out {
            None => assert!(fixes.is_empty(), "expected no fixes for {path}:\n{code}"),
            Some(out) => {
                assert!(!fixes.is_empty(), "expected fixes for {path}:\n{code}");
                assert_eq!(apply_fixes(code, fixes), out, "fix mismatch for {path}");
            }
        }
    }

    // Verify EndColumn for `export const T = ({ a }: any) => <div>{a}</div>;`
    // `{ a }: any` starts at col 19 (offset 18) and ends at col 29 (offset 28).
    assert_eq!(ranges_by_file.get(&typed_range_path), Some(&(18, 28)));
}
