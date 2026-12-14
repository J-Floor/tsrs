//! Verifies `J-Floor/tsgolint` headless CLI compatibility and end-to-end execution of custom rules
//! through `tsrs-lint headless`.

use std::io::Write;
use std::process::{Command, Stdio};

use tsrs_core::json::{self, Value};
use tsrs_lint::headless;
use tsrs_lint::protocol::{self, MessageType};

fn run_binary_headless(payload: &Value, flags: &[&str]) -> (i32, Vec<(MessageType, Value)>, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_tsrs-lint"))
        .arg("headless")
        .args(flags)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn tsrs-lint");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(json::marshal(payload).unwrap().as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    let code = output.status.code().unwrap();
    let frames = headless::decode_frames(&output.stdout).expect("valid headless frames");
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    (code, frames, stderr)
}

#[test]
fn headless_runs_custom_jos_rules_and_go_style_flags() {
    let file = "/virtual/jos_headless_smoke.ts";
    let payload = protocol::object([
        ("version", Value::Integer(2)),
        (
            "configs",
            Value::Array(vec![protocol::object([
                ("file_paths", Value::Array(vec![Value::String(file.into())])),
                (
                    "rules",
                    Value::Array(vec![
                        protocol::object([("name", Value::String("no-throw".into()))]),
                        protocol::object([("name", Value::String("no-try".into()))]),
                    ]),
                ),
            ])]),
        ),
        (
            "source_overrides",
            protocol::object([(
                file,
                Value::String("try { throw new Error('boom'); } catch {}\n".into()),
            )]),
        ),
    ]);

    let (code, frames, stderr) = run_binary_headless(
        &payload,
        &["-debug=timings", "-fix=false", "-fix-suggestions=false", "-trace=/dev/null"],
    );
    assert_eq!(code, 0, "stderr: {stderr}");

    let mut rules_seen = Vec::new();
    let mut saw_timing = false;
    for (msg_type, body) in frames {
        match msg_type {
            MessageType::Diagnostic => {
                let Value::Object(obj) = body else { panic!() };
                assert!(
                    matches!(obj.get("kind"), Some(Value::Integer(0) | Value::Number(0.0))),
                    "expected kind 0, got {:?}",
                    obj.get("kind")
                );
                let Value::String(rule) = &obj["rule"] else { panic!() };
                rules_seen.push(rule.clone());
            }
            MessageType::Timing => {
                saw_timing = true;
            }
            MessageType::Error => panic!("unexpected error frame: {body:?}"),
        }
    }
    rules_seen.sort();
    assert_eq!(rules_seen, vec!["no-throw", "no-try"]);
    assert!(saw_timing, "expected timing frame when -debug=timings is set");
}

#[test]
fn headless_rejects_unknown_debug_option() {
    let payload = protocol::object([("version", Value::Integer(2))]);
    let (code, frames, stderr) = run_binary_headless(&payload, &["--debug=bogus"]);
    assert_eq!(code, 1);
    assert_eq!(frames, []);
    assert!(stderr.contains("unknown debug option"), "stderr: {stderr}");
}
