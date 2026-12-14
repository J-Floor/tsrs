//! Reusable in-process `RuleTester` harness for Sonar custom rules.
//!
//! Mirrors `tests/jos_rules/helpers.rs` and Go `tsgolint`'s `internal/rule_tester`.

#![expect(dead_code, reason = "shared test harness helpers used across sonar rule test files")]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use tsrs_core::collections::OrderedMap;
use tsrs_core::json::{self, Value};
use tsrs_lint::engine::Options;
use tsrs_lint::headless;
use tsrs_lint::payload::{Config, ConfiguredRule, Payload};
use tsrs_lint::protocol::MessageType;

pub fn minimal_fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/minimal")
}

#[derive(Clone, Debug)]
pub struct ExpectedError {
    pub message_id: &'static str,
    pub line: Option<usize>,
    pub column: Option<usize>,
    pub description: Option<&'static str>,
    pub suggestion_ids: Option<Vec<&'static str>>,
}

impl ExpectedError {
    pub fn id(message_id: &'static str) -> Self {
        Self { message_id, line: None, column: None, description: None, suggestion_ids: None }
    }

    pub fn at(message_id: &'static str, line: usize, column: usize) -> Self {
        Self {
            message_id,
            line: Some(line),
            column: Some(column),
            description: None,
            suggestion_ids: None,
        }
    }

    pub fn line(message_id: &'static str, line: usize) -> Self {
        Self {
            message_id,
            line: Some(line),
            column: None,
            description: None,
            suggestion_ids: None,
        }
    }

    pub fn with_suggestions(mut self, ids: Vec<&'static str>) -> Self {
        self.suggestion_ids = Some(ids);
        self
    }

    pub fn with_description(mut self, desc: &'static str) -> Self {
        self.description = Some(desc);
        self
    }
}

#[derive(Clone, Debug)]
pub struct ValidCase {
    pub code: String,
    pub file_name: String,
    pub options_json: Option<String>,
    pub preserve_filename: bool,
    pub extra_files: BTreeMap<String, String>,
}

impl ValidCase {
    pub fn new(code: impl Into<String>, file_name: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            file_name: file_name.into(),
            options_json: None,
            preserve_filename: false,
            extra_files: BTreeMap::new(),
        }
    }

    pub fn ts(code: impl Into<String>) -> Self {
        Self::new(code, "file.ts")
    }

    pub fn tsx(code: impl Into<String>) -> Self {
        Self::new(code, "file.tsx")
    }

    pub fn with_options(mut self, options_json: impl Into<String>) -> Self {
        self.options_json = Some(options_json.into());
        self
    }

    pub fn preserve_filename(mut self) -> Self {
        self.preserve_filename = true;
        self
    }

    pub fn with_extra_files(mut self, files: BTreeMap<String, String>) -> Self {
        self.extra_files = files;
        self
    }
}

#[derive(Clone, Debug)]
pub struct InvalidCase {
    pub code: String,
    pub file_name: String,
    pub options_json: Option<String>,
    pub preserve_filename: bool,
    pub extra_files: BTreeMap<String, String>,
    pub errors: Vec<ExpectedError>,
}

impl InvalidCase {
    pub fn new(
        code: impl Into<String>,
        file_name: impl Into<String>,
        errors: Vec<ExpectedError>,
    ) -> Self {
        Self {
            code: code.into(),
            file_name: file_name.into(),
            options_json: None,
            preserve_filename: false,
            extra_files: BTreeMap::new(),
            errors,
        }
    }

    pub fn ts(code: impl Into<String>, errors: Vec<ExpectedError>) -> Self {
        Self::new(code, "file.ts", errors)
    }

    pub fn tsx(code: impl Into<String>, errors: Vec<ExpectedError>) -> Self {
        Self::new(code, "file.tsx", errors)
    }

    pub fn with_options(mut self, options_json: impl Into<String>) -> Self {
        self.options_json = Some(options_json.into());
        self
    }

    pub fn preserve_filename(mut self) -> Self {
        self.preserve_filename = true;
        self
    }

    pub fn with_extra_files(mut self, files: BTreeMap<String, String>) -> Self {
        self.extra_files = files;
        self
    }
}

#[derive(Debug)]
struct ActualDiagnostic {
    message_id: String,
    description: String,
    line: usize,
    column: usize,
    suggestion_ids: Vec<String>,
}

fn parse_options(options_json: Option<&str>) -> Value {
    match options_json {
        None => Value::Null,
        Some(raw) => json::unmarshal(raw).expect("test options_json must be valid JSON"),
    }
}

fn line_and_utf16_column(source: &str, byte_offset: usize) -> (usize, usize) {
    let clamped = byte_offset.min(source.len());
    let prefix = &source[..clamped];
    let mut line = 1usize;
    let mut last_line_start = 0usize;
    for (idx, ch) in prefix.char_indices() {
        if ch == '\n' {
            line += 1;
            last_line_start = idx + 1;
        }
    }
    let col_utf16: usize = prefix[last_line_start..].chars().map(char::len_utf16).sum();
    (line, col_utf16 + 1)
}

fn decode_diagnostics_by_file(
    frames: Vec<(MessageType, Value)>,
    sources: &BTreeMap<String, String>,
) -> BTreeMap<String, Vec<ActualDiagnostic>> {
    let mut by_file: BTreeMap<String, Vec<ActualDiagnostic>> = BTreeMap::new();
    for (frame_type, value) in frames {
        match frame_type {
            MessageType::Error => panic!("tsrs_lint returned error frame: {value:?}"),
            MessageType::Timing => {}
            MessageType::Diagnostic => {
                let Value::Object(obj) = value else {
                    panic!("diagnostic frame is not an object");
                };
                assert!(
                    matches!(obj.get("kind"), Some(Value::Integer(0) | Value::Number(0.0))),
                    "unexpected internal/tsconfig diagnostic frame: {obj:?}"
                );
                let Some(Value::String(file_path)) = obj.get("file_path") else {
                    panic!("diagnostic missing file_path: {obj:?}");
                };
                let Some(Value::Object(msg)) = obj.get("message") else {
                    panic!("diagnostic missing message: {obj:?}");
                };
                let Some(Value::String(id)) = msg.get("id") else {
                    panic!("diagnostic missing message.id: {obj:?}");
                };
                let Some(Value::String(description)) = msg.get("description") else {
                    panic!("diagnostic missing message.description: {obj:?}");
                };
                let pos = match obj.get("range") {
                    Some(Value::Object(range)) => match range.get("pos") {
                        Some(Value::Integer(n)) => *n as usize,
                        Some(Value::Number(n)) => *n as usize,
                        other => panic!("unexpected range.pos: {other:?}"),
                    },
                    other => panic!("diagnostic missing range: {other:?}"),
                };
                let suggestion_ids = match obj.get("suggestions") {
                    Some(Value::Array(arr)) => arr
                        .iter()
                        .filter_map(|s| {
                            if let Value::Object(sobj) = s
                                && let Some(Value::Object(smsg)) = sobj.get("message")
                                && let Some(Value::String(sid)) = smsg.get("id")
                            {
                                Some(sid.clone())
                            } else {
                                None
                            }
                        })
                        .collect(),
                    _ => Vec::new(),
                };
                let source = sources.get(file_path).map_or("", String::as_str);
                let (line, column) = line_and_utf16_column(source, pos);
                by_file.entry(file_path.clone()).or_default().push(ActualDiagnostic {
                    message_id: id.clone(),
                    description: description.clone(),
                    line,
                    column,
                    suggestion_ids,
                });
            }
        }
    }
    by_file
}

fn make_virtual_path(fixture_dir: &Path, file_name: &str, index: usize, preserve: bool) -> String {
    let base = fixture_dir.to_string_lossy().replace('\\', "/");
    let base = base.trim_end_matches('/');
    if preserve {
        return format!("{base}/{file_name}");
    }
    let ext = Path::new(file_name)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("ts");
    format!("{base}/__case_{index:04}.{ext}")
}

pub fn run_rule_tester(
    fixture_dir: &Path,
    rule_name: &str,
    valid: &[ValidCase],
    invalid: &[InvalidCase],
) {
    let cwd = fixture_dir.to_string_lossy().replace('\\', "/");
    let opts = Options { fix: true, fix_suggestions: true, ..Default::default() };

    let mut batched_configs: Vec<Config> = Vec::new();
    let mut batched_overrides: OrderedMap<String, String> = OrderedMap::default();
    let mut batched_sources: BTreeMap<String, String> = BTreeMap::new();
    let mut expected_batched: BTreeMap<String, (String, Vec<ExpectedError>)> = BTreeMap::new();

    let mut isolated: Vec<(
        String,
        String,
        Option<String>,
        BTreeMap<String, String>,
        Vec<ExpectedError>,
    )> = Vec::new();

    let mut next_id = 0usize;
    for case in valid {
        if case.preserve_filename || !case.extra_files.is_empty() {
            let path = make_virtual_path(fixture_dir, &case.file_name, next_id, true);
            isolated.push((
                path,
                case.code.clone(),
                case.options_json.clone(),
                case.extra_files.clone(),
                Vec::new(),
            ));
        } else {
            let path = make_virtual_path(fixture_dir, &case.file_name, next_id, false);
            batched_overrides.insert(path.clone(), case.code.clone());
            batched_sources.insert(path.clone(), case.code.clone());
            expected_batched.insert(path.clone(), (case.code.clone(), Vec::new()));
            batched_configs.push(Config {
                file_paths: vec![path],
                rules: vec![ConfiguredRule {
                    name: rule_name.into(),
                    options: parse_options(case.options_json.as_deref()),
                }],
            });
        }
        next_id += 1;
    }

    for case in invalid {
        if case.preserve_filename || !case.extra_files.is_empty() {
            let path = make_virtual_path(fixture_dir, &case.file_name, next_id, true);
            isolated.push((
                path,
                case.code.clone(),
                case.options_json.clone(),
                case.extra_files.clone(),
                case.errors.clone(),
            ));
        } else {
            let path = make_virtual_path(fixture_dir, &case.file_name, next_id, false);
            batched_overrides.insert(path.clone(), case.code.clone());
            batched_sources.insert(path.clone(), case.code.clone());
            expected_batched.insert(path.clone(), (case.code.clone(), case.errors.clone()));
            batched_configs.push(Config {
                file_paths: vec![path],
                rules: vec![ConfiguredRule {
                    name: rule_name.into(),
                    options: parse_options(case.options_json.as_deref()),
                }],
            });
        }
        next_id += 1;
    }

    if !batched_configs.is_empty() {
        let payload = Payload {
            configs: batched_configs,
            source_overrides: batched_overrides,
            report_syntactic: false,
            report_semantic: false,
        };
        let frames = headless::run_payload(payload, opts, cwd.clone())
            .unwrap_or_else(|err| panic!("engine failed for rule {rule_name}: {err}"));
        let actual_by_file = decode_diagnostics_by_file(frames, &batched_sources);
        for (path, (code, expected)) in &expected_batched {
            let actual = actual_by_file.get(path).map_or(&[][..], Vec::as_slice);
            assert_case_diagnostics(rule_name, path, code, expected, actual);
        }
    }

    let base = cwd.trim_end_matches('/');
    for (path, code, options_json, extra_files, expected) in isolated {
        let mut overrides = OrderedMap::default();
        for (rel, content) in extra_files {
            overrides.insert(format!("{base}/{rel}"), content);
        }
        overrides.insert(path.clone(), code.clone());
        let mut sources = BTreeMap::new();
        sources.insert(path.clone(), code.clone());
        let payload = Payload {
            configs: vec![Config {
                file_paths: vec![path.clone()],
                rules: vec![ConfiguredRule {
                    name: rule_name.into(),
                    options: parse_options(options_json.as_deref()),
                }],
            }],
            source_overrides: overrides,
            report_syntactic: false,
            report_semantic: false,
        };
        let frames = headless::run_payload(payload, opts, cwd.clone())
            .unwrap_or_else(|err| panic!("engine failed for rule {rule_name} on {path}: {err}"));
        let actual_by_file = decode_diagnostics_by_file(frames, &sources);
        let actual = actual_by_file.get(&path).map_or(&[][..], Vec::as_slice);
        assert_case_diagnostics(rule_name, &path, &code, &expected, actual);
    }
}

fn assert_case_diagnostics(
    rule_name: &str,
    path: &str,
    code: &str,
    expected: &[ExpectedError],
    actual: &[ActualDiagnostic],
) {
    assert_eq!(
        actual.len(),
        expected.len(),
        "rule `{rule_name}` diagnostic count mismatch for `{path}`\ncode:\n{code}\nexpected: {expected:?}\nactual:   {actual:?}"
    );
    for (idx, (exp, act)) in expected.iter().zip(actual.iter()).enumerate() {
        assert_eq!(
            act.message_id, exp.message_id,
            "rule `{rule_name}` error #{idx} message_id mismatch for `{path}`\ncode:\n{code}\nactual description: {}",
            act.description
        );
        if let Some(exp_desc) = exp.description {
            assert_eq!(
                act.description, exp_desc,
                "rule `{rule_name}` error #{idx} description mismatch for `{path}`\ncode:\n{code}"
            );
        }
        if let Some(exp_line) = exp.line {
            assert_eq!(
                act.line, exp_line,
                "rule `{rule_name}` error #{idx} line mismatch for `{path}`\ncode:\n{code}"
            );
        }
        if let Some(exp_col) = exp.column {
            assert_eq!(
                act.column, exp_col,
                "rule `{rule_name}` error #{idx} column mismatch for `{path}`\ncode:\n{code}"
            );
        }
        if let Some(exp_sugg) = &exp.suggestion_ids {
            let actual_refs: Vec<&str> = act.suggestion_ids.iter().map(String::as_str).collect();
            assert_eq!(
                &actual_refs, exp_sugg,
                "rule `{rule_name}` error #{idx} suggestion_ids mismatch for `{path}`\ncode:\n{code}"
            );
        }
    }
}
