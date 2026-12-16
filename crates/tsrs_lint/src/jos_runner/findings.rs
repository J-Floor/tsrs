//! Runs the payload in-process and turns its diagnostics into the findings a run prints: each diagnostic a disable
//! comment does not cover, then each directive problem.

use std::fmt::Write;

use tsrs_core::collections::OrderedMap;
use tsrs_core::json::Value;

use super::collate::locale_compare;
use super::directives::{DisableIndex, TypedRules};
use super::position::Locator;
use super::{jsjson, paths};
use crate::engine;
use crate::payload::Payload;
use crate::protocol::{self, MessageType};

/// One line of the report: where, which rule, and what it says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub file: String,
    pub line: u32,
    pub column: u32,
    pub rule: String,
    pub message: String,
}

/// A diagnostic as the engine reports it. `pos` is a UTF-8 byte offset.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub file_path: String,
    pub rule: String,
    pub pos: u32,
    pub description: String,
}

/// The engine options a headless run takes from its environment.
pub fn engine_options() -> engine::Options {
    engine::Options {
        suppress_program_diagnostics: std::env::var(
            "OXLINT_TSGOLINT_DANGEROUSLY_SUPPRESS_PROGRAM_DIAGNOSTICS",
        )
        .is_ok_and(|value| value == "true"),
        run_external_code: std::env::var("TSRS_LINT_RUN_EXTERNAL_CODE")
            .is_ok_and(|value| value == "1"),
        ..Default::default()
    }
}

/// The diagnostics of the payload, run from `cwd` as `tsrs-lint headless` runs it, or the error that stopped it: an
/// error frame, or a diagnostic in an unknown shape.
pub fn run_payload(payload: &Payload, cwd: &str) -> Result<Vec<Diagnostic>, String> {
    let mut frames = Vec::new();
    if let Err(error) = engine::run(payload, engine_options(), cwd, &mut frames) {
        protocol::write_error(&mut frames, &format!("error running linter: {error}"))
            .map_err(|error| error.to_string())?;
    }
    diagnostics_from_frames(&frames)
}

/// The diagnostics in the engine's framed output, or the error that stopped it: frames that do not decode, an error
/// frame, or a diagnostic in an unknown shape.
pub fn diagnostics_from_frames(frames: &[u8]) -> Result<Vec<Diagnostic>, String> {
    let decoded = crate::headless::decode_frames(frames)
        .map_err(|error| format!("tsrs-lint output is not frames: {error}"))?;
    if let Some((_, body)) = decoded.iter().find(|(kind, _)| *kind == MessageType::Error) {
        return Err(format!("tsrs-lint reported an error: {}", jsjson::value(body)));
    }
    decoded
        .iter()
        .filter(|(kind, _)| *kind == MessageType::Diagnostic)
        .map(|(_, body)| {
            diagnostic_of(body)
                .ok_or_else(|| "tsrs-lint sent a diagnostic in an unknown shape".to_owned())
        })
        .collect()
}

fn diagnostic_of(body: &Value) -> Option<Diagnostic> {
    let Value::Object(fields) = body else {
        return None;
    };
    let Some(Value::String(file_path)) = fields.get("file_path") else {
        return None;
    };
    let Some(Value::String(rule)) = fields.get("rule") else {
        return None;
    };
    let Some(Value::Object(range)) = fields.get("range") else {
        return None;
    };
    let pos = match range.get("pos")? {
        Value::Integer(pos) => u32::try_from(*pos).ok()?,
        Value::Number(pos) => *pos as u32,
        _ => return None,
    };
    let Some(Value::Object(message)) = fields.get("message") else {
        return None;
    };
    let Some(Value::String(description)) = message.get("description") else {
        return None;
    };
    Some(Diagnostic {
        file_path: file_path.clone(),
        rule: rule.clone(),
        pos,
        description: description.clone(),
    })
}

/// The findings in one file (`file` is repo-relative, `path` absolute): its diagnostics a disable comment does not cover, then each
/// directive problem in its text.
pub fn file_findings(
    file: &str,
    path: &str,
    text: &str,
    diagnostics: &[&Diagnostic],
    typed: &TypedRules,
) -> Vec<Finding> {
    let locator = Locator::new(text);
    let mut disables = DisableIndex::new(path, text, &locator, typed);
    let mut findings = Vec::new();
    for diagnostic in diagnostics {
        let at = locator.at_byte(diagnostic.pos);
        if disables.is_disabled(at.line, at.column, &diagnostic.rule) {
            continue;
        }
        findings.push(Finding {
            file: file.to_owned(),
            line: at.line,
            column: at.column,
            rule: diagnostic.rule.clone(),
            message: diagnostic.description.split('\n').next().unwrap_or_default().to_owned(),
        });
    }
    for problem in disables.problems() {
        findings.push(Finding {
            file: file.to_owned(),
            line: problem.line,
            column: problem.column,
            rule: problem.rule,
            message: problem.message,
        });
    }
    findings
}

/// Every finding in `files` (repo-relative), and in each file the diagnostics name. Each file is read once.
pub fn findings_from(
    root: &str,
    diagnostics: &[Diagnostic],
    files: &[String],
    typed: &TypedRules,
) -> Result<Vec<Finding>, String> {
    let mut by_file: OrderedMap<String, Vec<&Diagnostic>> = OrderedMap::default();
    for diagnostic in diagnostics {
        by_file.entry(paths::relative(root, &diagnostic.file_path)).or_default().push(diagnostic);
    }
    let mut every: OrderedMap<&str, ()> = OrderedMap::default();
    for file in files.iter().map(String::as_str).chain(by_file.keys().map(String::as_str)) {
        every.insert(file, ());
    }
    let mut findings = Vec::new();
    for file in every.keys() {
        let path = paths::join(root, file);
        let text = std::fs::read(&path)
            .map_err(|error| format!("{error}: {path}"))
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())?;
        // Read as text, a leading byte order mark is not part of it (the engine drops it too).
        let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
        let diagnostics = by_file.get(*file).map_or(&[][..], Vec::as_slice);
        findings.extend(file_findings(file, &path, text, diagnostics, typed));
    }
    Ok(findings)
}

/// Findings sorted by file, then line, then column, stably.
pub fn sort_findings(findings: &mut [Finding]) {
    findings.sort_by(|left, right| {
        locale_compare(&left.file, &right.file)
            .then(left.line.cmp(&right.line))
            .then(left.column.cmp(&right.column))
    });
}

/// One finding as a report line: `path:line:column  rule  message`.
pub fn format_finding(finding: &Finding) -> String {
    format!(
        "{}:{}:{}  {}  {}",
        finding.file, finding.line, finding.column, finding.rule, finding.message
    )
}

/// The findings as one JSON array, as `JSON.stringify` writes it.
pub fn findings_json(findings: &[Finding]) -> String {
    let mut out = String::from("[");
    for (index, finding) in findings.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        out.push_str("{\"file\":");
        jsjson::write_string(&mut out, &finding.file);
        let _ = write!(out, ",\"line\":{},\"column\":{},\"rule\":", finding.line, finding.column);
        jsjson::write_string(&mut out, &finding.rule);
        out.push_str(",\"message\":");
        jsjson::write_string(&mut out, &finding.message);
        out.push('}');
    }
    out.push(']');
    out
}
