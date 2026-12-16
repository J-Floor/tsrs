//! Port of J-OS `packages/lint-typed/src/oxlint.test.ts` (the parts that need no oxlint install: its JSON output is
//! given here as oxlint 1.97 prints it).

use tsrs_core::json;
use tsrs_lint::jos_runner::directives::TypedRules;
use tsrs_lint::jos_runner::oxlint::{OxlintRun, findings_from_output, findings_from_run};

fn typed() -> TypedRules {
    std::iter::once("must-use-result".to_owned()).collect()
}

fn fixture(name: &str, source: &str) -> String {
    let directory = std::env::temp_dir().join(format!("jos-oxlint-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    std::fs::write(directory.join("a.ts"), source).unwrap();
    directory.to_string_lossy().into_owned()
}

fn unused_at(offset: usize, length: usize) -> String {
    format!(
        r#"{{"message":"Unused oxlint-disable directive (no problems were reported).","severity":"error","filename":"a.ts","labels":[{{"span":{{"offset":{offset},"length":{length},"line":1,"column":1}}}}]}}"#
    )
}

fn rules(cwd: &str, diagnostics: &[String]) -> Vec<String> {
    let output =
        json::unmarshal(&format!(r#"{{"diagnostics":[{}]}}"#, diagnostics.join(","))).unwrap();
    findings_from_output(&output, cwd, cwd, &typed()).unwrap().into_iter().map(|f| f.rule).collect()
}

#[test]
fn drops_an_unused_directive_naming_only_typed_rules() {
    let source = "// oxlint-disable-next-line must-use-result -- r\nexport const a = 1;\n";
    let cwd = fixture("typed", source);
    assert_eq!(rules(&cwd, &[unused_at(0, source.find('\n').unwrap())]), Vec::<String>::new());
}

#[test]
fn keeps_an_unused_directive_naming_an_oxlint_rule() {
    let source = "// oxlint-disable-next-line no-debugger -- r\nexport const b = 2;\n";
    let cwd = fixture("oxlint", source);
    assert_eq!(
        rules(&cwd, &[unused_at(0, source.find('\n').unwrap())]),
        ["unused-disable-directive"]
    );
}

#[test]
fn keeps_a_mixed_unused_directive() {
    let source =
        "// oxlint-disable-next-line no-console, must-use-result -- r\nexport const f = 7;\n";
    let cwd = fixture("mixed", source);
    assert_eq!(
        rules(&cwd, &[unused_at(0, source.find('\n').unwrap())]),
        ["unused-disable-directive"]
    );
}

#[test]
fn reads_the_directive_by_byte_offsets_after_non_ascii_text() {
    let source = "export const s = \"héllo→\";\n// oxlint-disable-next-line must-use-result -- r\nexport const t = 5;\n";
    let cwd = fixture("bytes", source);
    let start = source.find("//").unwrap();
    let length = source[start..].find('\n').unwrap();
    assert_eq!(rules(&cwd, &[unused_at(start, length)]), Vec::<String>::new());
}

#[test]
fn reads_the_rule_an_unused_report_names() {
    let message = |rule: &str| {
        format!(
            r#"{{"message":"Unused oxlint-disable directive (no problems were reported from {rule}).","filename":"a.ts","labels":[]}}"#
        )
    };
    let cwd = fixture("from", "");
    assert_eq!(rules(&cwd, &[message("must-use-result")]), Vec::<String>::new());
    assert_eq!(rules(&cwd, &[message("no-debugger")]), ["unused-disable-directive"]);
}

#[test]
fn keeps_a_real_diagnostic_with_its_rule() {
    let cwd = fixture("real", "debugger;\n");
    let real = r#"{"message":"`debugger` statement is not allowed","code":"eslint(no-debugger)","severity":"error","filename":"a.ts","labels":[{"span":{"offset":0,"length":9,"line":1,"column":1}}]}"#;
    let output = json::unmarshal(&format!(r#"{{"diagnostics":[{real}]}}"#)).unwrap();
    let found = findings_from_output(&output, &cwd, &cwd, &typed()).unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(
        (found[0].file.as_str(), found[0].line, found[0].column, found[0].rule.as_str()),
        ("a.ts", 1, 1, "no-debugger")
    );
}

#[test]
fn prints_an_unknown_shape_and_keeps_it() {
    let cwd = fixture("odd", "");
    let output = json::unmarshal(r#"{"diagnostics":[{"message":"something odd","severity":"error","filename":"a.ts","labels":[]}]}"#).unwrap();
    let found = findings_from_output(&output, &cwd, &cwd, &typed()).unwrap();
    assert_eq!(
        (found[0].rule.as_str(), found[0].message.as_str(), found[0].line),
        ("unknown", "something odd", 0)
    );
}

#[test]
fn fails_without_a_diagnostics_array() {
    let output = json::unmarshal(r#""not json output""#).unwrap();
    assert!(findings_from_output(&output, ".", ".", &typed()).is_err());
}

fn run(exit_code: i32, stdout: &str, stderr: &str) -> OxlintRun {
    OxlintRun { exit_code, stdout: stdout.into(), stderr: stderr.into() }
}

#[test]
fn exit_codes() {
    assert!(
        findings_from_run(
            &run(1, r#"{"diagnostics":[]}"#, "something went wrong"),
            ".",
            ".",
            &typed()
        )
        .is_err()
    );
    assert_eq!(
        findings_from_run(&run(0, r#"{"diagnostics":[]}"#, ""), ".", ".", &typed()),
        Ok(vec![])
    );
    assert_eq!(
        findings_from_run(&run(2, "", "error: unknown flag"), ".", ".", &typed()),
        Err("oxlint exited 2: error: unknown flag".into())
    );
    assert_eq!(
        findings_from_run(&run(0, "garbage", ""), ".", ".", &typed()),
        Err("oxlint output is not JSON: garbage".into())
    );
}
