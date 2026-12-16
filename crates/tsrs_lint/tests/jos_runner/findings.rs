//! Port of J-OS `packages/lint-typed/src/findings.test.ts` and `frames.test.ts`.

use tsrs_lint::jos_runner::directives::TypedRules;
use tsrs_lint::jos_runner::findings::{
    Diagnostic, Finding, diagnostics_from_frames, file_findings, findings_json, sort_findings,
};

const FILE: &str = "apps/web/src/a.ts";
const PATH: &str = "/repo/apps/web/src/a.ts";

fn frame(kind: u8, json: &str) -> Vec<u8> {
    let mut out = (json.len() as u32).to_le_bytes().to_vec();
    out.push(kind);
    out.extend_from_slice(json.as_bytes());
    out
}

fn diagnostic_at(text: &str, marker: &str, rule: &str) -> Diagnostic {
    Diagnostic {
        file_path: PATH.into(),
        rule: rule.into(),
        pos: text.find(marker).unwrap() as u32,
        description: format!("{rule} says no\nsecond line"),
    }
}

fn typed() -> TypedRules {
    std::iter::once("must-use-result".to_owned()).collect()
}

#[test]
fn reads_each_diagnostic_frame_in_order() {
    let body = r#"{"kind":0,"message":{"id":"x","description":"d"},"file_path":"/repo/a.ts","range":{"pos":3,"end":4},"rule":"must-use-result"}"#;
    let frames = [frame(2, r#"{"ms":3}"#), frame(1, body)].concat();
    assert_eq!(
        diagnostics_from_frames(&frames),
        Ok(vec![Diagnostic {
            file_path: "/repo/a.ts".into(),
            rule: "must-use-result".into(),
            pos: 3,
            description: "d".into()
        }])
    );
}

#[test]
fn fails_on_an_error_frame_even_beside_diagnostics() {
    let body = r#"{"message":{"description":"d"},"file_path":"/a.ts","range":{"pos":0,"end":1},"rule":"x"}"#;
    let frames = [frame(1, body), frame(0, r#""could not load the program""#)].concat();
    assert_eq!(
        diagnostics_from_frames(&frames),
        Err(r#"tsrs-lint reported an error: "could not load the program""#.into())
    );
}

#[test]
fn fails_on_a_diagnostic_in_an_unknown_shape() {
    assert_eq!(
        diagnostics_from_frames(&frame(1, r#"{"rule":"x"}"#)),
        Err("tsrs-lint sent a diagnostic in an unknown shape".into())
    );
}

#[test]
fn fails_on_output_that_is_not_frames() {
    for bytes in [vec![9, 0, 0, 0, 7], vec![3, 0, 0], frame(7, "{}"), frame(1, "{not json")] {
        let error = diagnostics_from_frames(&bytes).unwrap_err();
        assert!(error.starts_with("tsrs-lint output is not frames"), "{error}");
    }
    let whole = frame(1, r#"{"rule":"a"}"#);
    assert!(diagnostics_from_frames(&whole[..whole.len() - 1]).is_err());
    assert_eq!(diagnostics_from_frames(&[]), Ok(vec![]));
}

#[test]
fn reports_a_diagnostic_at_its_line_and_column() {
    let text = "const a = 1;\nsave();";
    let diagnostic = diagnostic_at(text, "save", "must-use-result");
    assert_eq!(
        file_findings(FILE, PATH, text, &[&diagnostic], &typed()),
        vec![Finding {
            file: FILE.into(),
            line: 2,
            column: 1,
            rule: "must-use-result".into(),
            message: "must-use-result says no".into()
        }]
    );
}

#[test]
fn drops_a_covered_diagnostic() {
    let text = "// oxlint-disable-next-line must-use-result -- reason\nsave();";
    let diagnostic = diagnostic_at(text, "save", "must-use-result");
    assert_eq!(file_findings(FILE, PATH, text, &[&diagnostic], &typed()), vec![]);
}

#[test]
fn reports_unused_and_wrong_form_directives() {
    let unused = file_findings(
        FILE,
        PATH,
        "// oxlint-disable-next-line must-use-result -- reason\nsave();",
        &[],
        &typed(),
    );
    assert_eq!(
        unused.iter().map(|f| f.rule.as_str()).collect::<Vec<_>>(),
        ["unused-disable-directive"]
    );
    let form =
        file_findings(FILE, PATH, "// oxlint-disable must-use-result\nsave();", &[], &typed());
    assert_eq!(
        form.iter().map(|f| f.rule.as_str()).collect::<Vec<_>>(),
        ["invalid-disable-directive"]
    );
}

#[test]
fn counts_a_multibyte_character_as_one_column() {
    let text = "const label = 'é'; save();";
    let diagnostic = diagnostic_at(text, "save", "must-use-result");
    assert_eq!(file_findings(FILE, PATH, text, &[&diagnostic], &typed())[0].column, 20);
}

fn finding(file: &str, line: u32, column: u32) -> Finding {
    Finding { file: file.into(), line, column, rule: "r".into(), message: "m".into() }
}

#[test]
fn sorts_by_file_line_then_column() {
    let mut found = vec![
        finding("b.ts", 1, 1),
        finding("a.ts", 2, 1),
        finding("a.ts", 1, 5),
        finding("a.ts", 1, 2),
    ];
    sort_findings(&mut found);
    let order: Vec<String> =
        found.iter().map(|f| format!("{}:{}:{}", f.file, f.line, f.column)).collect();
    assert_eq!(order, ["a.ts:1:2", "a.ts:1:5", "a.ts:2:1", "b.ts:1:1"]);
}

#[test]
fn json_is_written_as_json_stringify_writes_it() {
    let found = [Finding {
        file: "a.ts".into(),
        line: 1,
        column: 2,
        rule: "r".into(),
        message: "say \"é\"\t\u{1}→".into(),
    }];
    assert_eq!(
        findings_json(&found),
        r#"[{"file":"a.ts","line":1,"column":2,"rule":"r","message":"say \"é\"\t\u0001→"}]"#
    );
}
