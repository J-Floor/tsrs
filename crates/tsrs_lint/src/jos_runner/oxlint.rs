//! Runs oxlint and prints each finding as `path:line:col  rule  message`, as lint:typed does.
//!
//! oxlint cannot run the
//! typed rules, so an `oxlint-disable` comment that names only typed rules looks unused to it. Those unused-directive
//! reports are dropped here, because lint:typed is what reads those comments. Every other report stays.

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::OnceLock;

use regex::Regex;
use tsrs_core::json::{self, JsonMap, Value};

use super::directives::{Owner, TypedRules, UNUSED_RULE, owner_of, rules_of};
use super::findings::Finding;
use super::{STDERR_TAIL_CHARS, paths};

const OXLINT_FLAGS: &[&str] =
    &["-f", "json", "--deny-warnings", "--report-unused-disable-directives"];
const UNKNOWN_RULE: &str = "unknown";

fn regex(cell: &'static OnceLock<Regex>, pattern: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pattern).expect("a valid pattern"))
}

fn unused_pattern() -> &'static Regex {
    static CELL: OnceLock<Regex> = OnceLock::new();
    regex(&CELL, r"^Unused oxlint-(?:disable|enable) directive(?-u:\b)")
}

fn unused_from_rule() -> &'static Regex {
    static CELL: OnceLock<Regex> = OnceLock::new();
    regex(&CELL, r"(?-u:\b)from (\S+)\)\.$")
}

fn directive_keyword() -> &'static Regex {
    static CELL: OnceLock<Regex> = OnceLock::new();
    regex(&CELL, r"oxlint-(?:disable|enable)(?:-next-line|-line)?")
}

fn block_comment_end() -> &'static Regex {
    static CELL: OnceLock<Regex> = OnceLock::new();
    regex(&CELL, r"\*/\s*$")
}

fn code_rule() -> &'static Regex {
    static CELL: OnceLock<Regex> = OnceLock::new();
    regex(&CELL, r"\(([^()]*)\)$")
}

/// What one oxlint run printed and how it exited.
pub struct OxlintRun {
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
}

/// Runs `command` (oxlint's launcher) with `args` and the JSON flags in `cwd`. stdout goes to a file, not a pipe: the
/// JS launcher is cut off at 64 KiB when its stdout is a pipe.
pub fn run_oxlint(command: &[String], args: &[String], cwd: &str) -> Result<OxlintRun, String> {
    let (program, launcher) = command.split_first().ok_or("no oxlint command to run")?;
    let stdout_file = temporary_file()?;
    let stdout = std::fs::File::create(&stdout_file).map_err(|error| error.to_string())?;
    let output = Command::new(program)
        .args(launcher)
        .args(args)
        .args(OXLINT_FLAGS)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(stdout)
        .stderr(Stdio::piped())
        .output();
    let written = std::fs::read(&stdout_file);
    let _ = std::fs::remove_file(&stdout_file);
    let output = output.map_err(|error| format!("could not run {program}: {error}"))?;
    let stdout = written.map_err(|error| error.to_string())?;
    Ok(OxlintRun {
        exit_code: output.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    })
}

fn temporary_file() -> Result<PathBuf, String> {
    let directory = std::env::temp_dir();
    for attempt in 0..100u32 {
        let path = directory.join(format!("oxlint-run-{}-{attempt}", std::process::id()));
        if std::fs::OpenOptions::new().write(true).create_new(true).open(&path).is_ok() {
            return Ok(path);
        }
    }
    Err(format!("could not create a temporary file in {}", directory.display()))
}

/// The last `STDERR_TAIL_CHARS` characters of a failing run's stderr, or of its stdout when stderr is empty.
fn tail(run: &OxlintRun) -> String {
    let text = if run.stderr.is_empty() { &run.stdout } else { &run.stderr };
    let skip = text.chars().count().saturating_sub(STDERR_TAIL_CHARS);
    text.chars().skip(skip).collect()
}

/// The findings from one oxlint run's exit code and output.
///
/// oxlint exits 1 when it reports findings (with `--deny-warnings`); any other non-zero exit, or a non-zero exit with
/// no diagnostics, means it did not lint.
pub fn findings_from_run(
    run: &OxlintRun,
    root: &str,
    cwd: &str,
    typed: &TypedRules,
) -> Result<Vec<Finding>, String> {
    if run.exit_code != 0 && run.exit_code != 1 {
        return Err(format!("oxlint exited {}: {}", run.exit_code, tail(run)));
    }
    let Ok(output) = json::unmarshal(&run.stdout) else {
        return Err(format!("oxlint output is not JSON: {}", tail(run)));
    };
    let diagnostics = match &output {
        Value::Object(fields) => match fields.get("diagnostics") {
            Some(Value::Array(items)) => items.len(),
            _ => 0,
        },
        _ => 0,
    };
    if run.exit_code != 0 && diagnostics == 0 {
        return Err(format!("oxlint exited {} with no diagnostics: {}", run.exit_code, tail(run)));
    }
    findings_from_output(&output, root, cwd, typed)
}

/// The findings in oxlint's parsed JSON output, with the typed-only unused reports dropped.
pub fn findings_from_output(
    output: &Value,
    root: &str,
    cwd: &str,
    typed: &TypedRules,
) -> Result<Vec<Finding>, String> {
    let Value::Object(fields) = output else {
        return Err("oxlint output has no diagnostics array".into());
    };
    let Some(Value::Array(entries)) = fields.get("diagnostics") else {
        return Err("oxlint output has no diagnostics array".into());
    };
    let empty = JsonMap::default();
    let mut findings = Vec::new();
    for entry in entries {
        let diagnostic = match entry {
            Value::Object(diagnostic) => diagnostic,
            _ => &empty,
        };
        if !is_typed_only_unused(diagnostic, typed, cwd) {
            findings.push(finding_of(diagnostic, root, cwd));
        }
    }
    Ok(findings)
}

struct Span {
    offset: f64,
    length: f64,
    line: f64,
    column: f64,
}

/// The primary label's span: UTF-8 byte offsets, and the line and column.
fn span_of(diagnostic: &JsonMap) -> Option<Span> {
    let Some(Value::Array(labels)) = diagnostic.get("labels") else {
        return None;
    };
    let Some(Value::Object(label)) = labels.first() else {
        return None;
    };
    let Some(Value::Object(span)) = label.get("span") else {
        return None;
    };
    let number = |key: &str| match span.get(key) {
        Some(Value::Number(n)) => Some(*n),
        Some(Value::Integer(n)) => Some(*n as f64),
        _ => None,
    };
    Some(Span {
        offset: number("offset")?,
        length: number("length")?,
        line: number("line")?,
        column: number("column")?,
    })
}

fn message_of(diagnostic: &JsonMap) -> Option<&str> {
    match diagnostic.get("message") {
        Some(Value::String(message)) => Some(message),
        _ => None,
    }
}

/// True when the diagnostic is an unused-directive report whose directive names only typed rules. Anything it cannot
/// prove is kept.
fn is_typed_only_unused(diagnostic: &JsonMap, typed: &TypedRules, cwd: &str) -> bool {
    if diagnostic.get("code").is_some() {
        return false;
    }
    let Some(message) = message_of(diagnostic) else {
        return false;
    };
    if !unused_pattern().is_match(message) {
        return false;
    }
    if let Some(from_rule) = unused_from_rule().captures(message).and_then(|c| c.get(1)) {
        return typed.contains(from_rule.as_str());
    }
    directive_is_typed_only(diagnostic, typed, cwd)
}

/// True when the comment under the span is a directive naming only typed rules.
fn directive_is_typed_only(diagnostic: &JsonMap, typed: &TypedRules, cwd: &str) -> bool {
    let (Some(span), Some(Value::String(file))) = (span_of(diagnostic), diagnostic.get("filename"))
    else {
        return false;
    };
    let Ok(bytes) = std::fs::read(paths::resolve(cwd, file)) else {
        return false;
    };
    let start = (span.offset.max(0.0) as usize).min(bytes.len());
    let end = ((span.offset + span.length).max(0.0) as usize).clamp(start, bytes.len());
    let comment = String::from_utf8_lossy(&bytes[start..end]);
    let Some(keyword) = directive_keyword().find(&comment) else {
        return false;
    };
    let after = block_comment_end().replace(&comment[keyword.end()..], "");
    let names = rules_of(&after);
    !names.is_empty() && owner_of(&names, typed) == Owner::Typed
}

/// The rule a printed finding names: the code's rule, or a fixed name for an unused-directive report and for a
/// diagnostic with no code.
fn rule_of(diagnostic: &JsonMap) -> String {
    if let Some(Value::String(code)) = diagnostic.get("code") {
        return code_rule()
            .captures(code)
            .and_then(|c| c.get(1))
            .map_or_else(|| code.clone(), |rule| rule.as_str().to_owned());
    }
    match message_of(diagnostic) {
        Some(message) if unused_pattern().is_match(message) => UNUSED_RULE.into(),
        _ => UNKNOWN_RULE.into(),
    }
}

fn finding_of(diagnostic: &JsonMap, root: &str, cwd: &str) -> Finding {
    let span = span_of(diagnostic);
    let file = match diagnostic.get("filename") {
        Some(Value::String(file)) => paths::relative(root, &paths::resolve(cwd, file)),
        _ => "(unknown file)".into(),
    };
    Finding {
        file,
        line: span.as_ref().map_or(0, |span| span.line as u32),
        column: span.as_ref().map_or(0, |span| span.column as u32),
        rule: rule_of(diagnostic),
        message: message_of(diagnostic).unwrap_or("(no message)").to_owned(),
    }
}
