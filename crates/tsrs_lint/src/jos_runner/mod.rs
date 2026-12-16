//! The J-OS lint runner: `tsrs-lint jos <command>` reads a scope document on stdin (scope.rs) and runs the typed rules
//! in-process, or runs oxlint, printing findings as `path:line:col  rule  message`.
//!
//! - `jos lint --root <repo> [--format text|json] [path ...]`: the typed rules on the scope's files under the paths
//!   (relative to the current directory; none selects what lies under it), each finding a disable comment does not
//!   cover, and every directive problem. Exit 0 clean, 1 findings, 2 tool error or bad usage.
//! - `jos oxlint --root <repo> [oxlint args ...]`: oxlint (the document's `oxlint` command) in the current directory,
//!   without the unused-directive reports of comments that name only typed rules. Same exits.
//! - `jos resolve --root <repo> [file ...]`: the scope's files, the typed rule names and the payload the repo-relative
//!   files get, as JSON.

pub mod collate;
pub mod directives;
pub mod findings;
pub mod glob;
pub mod jsjson;
pub mod oxlint;
pub mod paths;
pub mod position;
pub mod resolve;
pub mod scope;

use std::fmt::Write as _;
use std::io::{Read, Write};
use std::path::Path;
use std::time::Instant;

use rustc_hash::FxHashMap;

use self::findings::{
    Finding, findings_from, findings_json, format_finding, run_payload, sort_findings,
};
use self::scope::{Document, Scope, load_scope, parse_document, typed_rule_names};

pub const CLEAN_EXIT: i32 = 0;
pub const FINDINGS_EXIT: i32 = 1;
pub const TOOL_ERROR_EXIT: i32 = 2;
/// How much of a failing tool's stderr (or stdout) an error message quotes.
pub const STDERR_TAIL_CHARS: usize = 2000;
const FORMAT_FLAG: &str = "--format";
const CURRENT_DIRECTORY: &str = ".";

/// The output format of `jos lint`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Text,
    Json,
}

/// Reads `--format text|json` before the paths; anything else is a path.
pub fn parse_arguments(args: &[String]) -> Result<(Format, Vec<String>), String> {
    if args.first().map(String::as_str) != Some(FORMAT_FLAG) {
        return Ok((Format::Text, args.to_vec()));
    }
    let format = match args.get(1).map(String::as_str) {
        Some("text") => Format::Text,
        Some("json") => Format::Json,
        _ => return Err(format!("{FORMAT_FLAG} must be text or json")),
    };
    Ok((format, args[2..].to_vec()))
}

/// Streams a command writes to, so a test can capture them.
pub struct Io<'a> {
    pub stdin: &'a mut dyn Read,
    pub stdout: &'a mut dyn Write,
    pub stderr: &'a mut dyn Write,
}

/// `tsrs-lint jos <command> ...` with `args` after `jos`. Returns the exit status.
pub fn main(args: &[String], cwd: &str, io: &mut Io<'_>) -> i32 {
    let (command, rest) = match args.split_first() {
        Some((command, rest)) => (command.as_str(), rest),
        None => ("", &[][..]),
    };
    let prefix = if command == "oxlint" { "oxlint" } else { "lint:typed" };
    let (root, rest) = match rest {
        [flag, root, rest @ ..] if flag == "--root" => (paths::resolve(cwd, root), rest),
        _ => {
            let _ = writeln!(
                io.stderr,
                "{prefix}: usage: tsrs-lint jos lint|oxlint|resolve --root <repo> ..."
            );
            return TOOL_ERROR_EXIT;
        }
    };
    let outcome = match command {
        "lint" => lint_command(&root, cwd, rest, io),
        "oxlint" => oxlint_command(&root, cwd, rest, io),
        "resolve" => resolve_command(&root, rest, io),
        _ => Err(format!("unknown command {command:?}: use lint, oxlint or resolve")),
    };
    match outcome {
        Ok(code) => code,
        Err(message) => {
            let _ = writeln!(io.stderr, "{prefix}: {message}");
            TOOL_ERROR_EXIT
        }
    }
}

fn read_document(io: &mut Io<'_>) -> Result<Document, String> {
    let mut text = String::new();
    io.stdin
        .read_to_string(&mut text)
        .map_err(|error| format!("could not read the scope document: {error}"))?;
    parse_document(&text)
}

fn read_scope(root: &str, io: &mut Io<'_>) -> Result<(Document, Scope), String> {
    let document = read_document(io)?;
    let scope = load_scope(Path::new(root), &document)?;
    Ok((document, scope))
}

/// The findings of one lint run, and how many files it checked.
struct Report {
    findings: Vec<Finding>,
    checked: usize,
}

fn lint(root: &str, cwd: &str, paths: &[String], scope: &Scope) -> Result<Report, String> {
    let given = if paths.is_empty() { vec![CURRENT_DIRECTORY.to_owned()] } else { paths.to_vec() };
    let files = resolve::select_files(&scope.files, &given, root, cwd)
        .map_err(|path| format!("no linted files under {path}"))?;
    let entries = resolve::resolve_entries(&files, &scope.groups, root);
    let checked = entries.iter().map(|entry| entry.file_paths.len()).sum();
    let diagnostics =
        if checked == 0 { Vec::new() } else { run_payload(&resolve::payload_of(&entries), root)? };
    let mut found = findings_from(root, &diagnostics, &files, &typed_rule_names(&scope.groups))?;
    sort_findings(&mut found);
    Ok(Report { findings: found, checked })
}

fn lint_command(root: &str, cwd: &str, args: &[String], io: &mut Io<'_>) -> Result<i32, String> {
    let started = Instant::now();
    let (format, paths) = parse_arguments(args)?;
    let (_, scope) = read_scope(root, io)?;
    let report = lint(root, cwd, &paths, &scope)?;
    let out = match format {
        Format::Json => format!("{}\n", findings_json(&report.findings)),
        Format::Text => text_report(&report, started.elapsed().as_secs_f64()),
    };
    io.stdout.write_all(out.as_bytes()).map_err(|error| error.to_string())?;
    Ok(if report.findings.is_empty() { CLEAN_EXIT } else { FINDINGS_EXIT })
}

fn text_report(report: &Report, seconds: f64) -> String {
    let mut out = String::new();
    for finding in &report.findings {
        out.push_str(&format_finding(finding));
        out.push('\n');
    }
    let mut per_rule: FxHashMap<&str, usize> = FxHashMap::default();
    let mut rules: Vec<String> = Vec::new();
    for finding in &report.findings {
        let count = per_rule.entry(&finding.rule).or_insert(0);
        if *count == 0 {
            rules.push(finding.rule.clone());
        }
        *count += 1;
    }
    collate::sort_locale(&mut rules);
    for rule in &rules {
        let _ = writeln!(out, "  {rule}: {}", per_rule[rule.as_str()]);
    }
    let files: rustc_hash::FxHashSet<&str> =
        report.findings.iter().map(|f| f.file.as_str()).collect();
    let _ = writeln!(
        out,
        "{} finding(s) in {} file(s); {} file(s) checked in {seconds:.1}s",
        report.findings.len(),
        files.len(),
        report.checked
    );
    out
}

fn oxlint_command(root: &str, cwd: &str, args: &[String], io: &mut Io<'_>) -> Result<i32, String> {
    let (document, scope) = read_scope(root, io)?;
    let command = document.oxlint.as_deref().ok_or("the scope document names no oxlint command")?;
    let run = oxlint::run_oxlint(command, args, cwd)?;
    let found = oxlint::findings_from_run(&run, root, cwd, &typed_rule_names(&scope.groups))?;
    let mut out = String::new();
    for finding in &found {
        out.push_str(&format_finding(finding));
        out.push('\n');
    }
    let _ = writeln!(out, "{} finding(s)", found.len());
    io.stdout.write_all(out.as_bytes()).map_err(|error| error.to_string())?;
    Ok(if found.is_empty() { CLEAN_EXIT } else { FINDINGS_EXIT })
}

fn resolve_command(root: &str, files: &[String], io: &mut Io<'_>) -> Result<i32, String> {
    let (_, scope) = read_scope(root, io)?;
    let mut out = String::from("{\"files\":[");
    for (index, file) in scope.files.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        jsjson::write_string(&mut out, file);
    }
    out.push_str("],\"typed\":[");
    let mut typed: Vec<String> = scope
        .groups
        .iter()
        .flat_map(|group| group.rules.iter().map(|(name, _)| name.clone()))
        .collect();
    collate::sort_locale(&mut typed);
    typed.dedup();
    for (index, name) in typed.iter().enumerate() {
        if index > 0 {
            out.push(',');
        }
        jsjson::write_string(&mut out, name);
    }
    out.push_str("],\"payload\":");
    out.push_str(&resolve::payload_json(&resolve::resolve_entries(files, &scope.groups, root)));
    out.push_str("}\n");
    io.stdout.write_all(out.as_bytes()).map_err(|error| error.to_string())?;
    Ok(CLEAN_EXIT)
}
