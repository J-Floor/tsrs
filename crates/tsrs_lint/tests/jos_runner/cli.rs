//! `tsrs-lint jos` end to end on a fixture repository (J-OS `cli.test.ts`, and the runner's exits and reports).

use tsrs_lint::jos_runner::{Format, Io, main, parse_arguments};

use crate::scope::{Repo, document};

#[test]
fn parse_arguments_reads_the_format_before_the_paths() {
    let args = |list: &[&str]| list.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
    assert_eq!(
        parse_arguments(&args(&["apps/tv/src"])),
        Ok((Format::Text, args(&["apps/tv/src"])))
    );
    assert_eq!(
        parse_arguments(&args(&["--format", "json", "a.ts"])),
        Ok((Format::Json, args(&["a.ts"])))
    );
    assert_eq!(
        parse_arguments(&args(&["--format", "xml"])),
        Err("--format must be text or json".into())
    );
}

/// Runs `jos <args>` from `cwd` with the document on stdin, on a thread with a stack large enough for checking.
fn run(args: &[&str], cwd: &str, stdin: &str) -> (i32, String, String) {
    let args: Vec<String> = args.iter().map(|s| (*s).to_owned()).collect();
    let cwd = cwd.to_owned();
    let stdin = stdin.to_owned();
    std::thread::Builder::new()
        .stack_size(256 << 20)
        .spawn(move || {
            let (mut out, mut err) = (Vec::new(), Vec::new());
            let code = main(
                &args,
                &cwd,
                &mut Io { stdin: &mut stdin.as_bytes(), stdout: &mut out, stderr: &mut err },
            );
            (code, String::from_utf8(out).unwrap(), String::from_utf8(err).unwrap())
        })
        .unwrap()
        .join()
        .unwrap()
}

const NO_THROW: &str = "Don't throw. Wrap a throwing call with Result.fromThrowable or ResultAsync.fromPromise, return err(...) for an expected failure, or call invariant(...) from @j-os/result for a bug.";

const TSCONFIG: &str = r#"{"compilerOptions":{"strict":true,"noEmit":true,"target":"ES2022","module":"ESNext","moduleResolution":"Bundler"},"include":["src"]}"#;

fn repo(name: &str) -> (Repo, String) {
    let repo = Repo::new(
        name,
        &[
            ("apps/a/tsconfig.json", TSCONFIG),
            ("apps/a/src/bad.ts", "export function f(): void {\n\tthrow new Error(\"é\");\n}\n"),
            (
                "apps/a/src/ok.ts",
                "// oxlint-disable-next-line no-throw -- covered\nexport const g = (): never => { throw new Error(\"x\"); };\n",
            ),
            (
                "apps/a/src/unused.ts",
                "/* oxlint-disable no-try -- nothing here */\nexport const h = 1;\n",
            ),
            ("apps/a/src/x.test.ts", "export function t(): void {\n\tthrow new Error(\"x\");\n}\n"),
        ],
    );
    let doc =
        document(r#"[{"config":"apps/a/lint-typed.config.ts","scope":{"files":["src/**/*.ts"]}}]"#);
    (repo, doc)
}

#[test]
fn lints_reports_and_exits_one_on_findings() {
    let (repo, doc) = repo("lint");
    let root = repo.root().to_string_lossy().into_owned();
    let (code, out, err) = run(&["lint", "--root", &root, "--format", "json"], &root, &doc);
    assert_eq!((code, err.as_str()), (1, ""));
    assert_eq!(
        out,
        format!(
            "[{{\"file\":\"apps/a/src/bad.ts\",\"line\":2,\"column\":2,\"rule\":\"no-throw\",\"message\":\"{NO_THROW}\"}},\
{{\"file\":\"apps/a/src/unused.ts\",\"line\":1,\"column\":1,\"rule\":\"unused-disable-directive\",\"message\":\"oxlint-disable no-try suppresses nothing; remove it\"}}]\n"
        )
    );
    let (code, out, _) = run(&["lint", "--root", &root], &format!("{root}/apps/a/src"), &doc);
    assert_eq!(code, 1);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines[0], format!("apps/a/src/bad.ts:2:2  no-throw  {NO_THROW}"));
    assert_eq!(&lines[2..4], ["  no-throw: 1", "  unused-disable-directive: 1"]);
    assert!(
        lines[4].starts_with("2 finding(s) in 2 file(s); 4 file(s) checked in "),
        "{}",
        lines[4]
    );
}

#[test]
fn exits_zero_when_clean_and_two_on_tool_errors() {
    let (repo, doc) = repo("exits");
    let root = repo.root().to_string_lossy().into_owned();
    let (code, out, _) = run(
        &["lint", "--root", &root, "--format", "json", "src/x.test.ts"],
        &format!("{root}/apps/a"),
        &doc,
    );
    assert_eq!((code, out.as_str()), (0, "[]\n"));
    let (code, _, err) = run(&["lint", "--root", &root, "nope"], &root, &doc);
    assert_eq!((code, err.as_str()), (2, "lint:typed: no linted files under nope\n"));
    let (code, _, err) = run(&["lint", "--root", &root, "--format", "xml"], &root, &doc);
    assert_eq!((code, err.as_str()), (2, "lint:typed: --format must be text or json\n"));
    let bad_rule = doc.replace("\"no-try\":\"error\"", "\"no-such-rule\":\"error\"");
    let (code, _, err) = run(&["lint", "--root", &root], &root, &bad_rule);
    assert_eq!(code, 2);
    assert!(err.starts_with("lint:typed: tsrs-lint reported an error: "), "{err}");
    let (code, _, err) = run(&["oxlint", "--root", &root, "src"], &root, &doc);
    assert_eq!((code, err.as_str()), (2, "oxlint: the scope document names no oxlint command\n"));
    let (code, _, _) = run(&["lint"], &root, &doc);
    assert_eq!(code, 2);
}

#[test]
fn resolve_prints_the_files_typed_rules_and_payload() {
    let (repo, doc) = repo("resolve");
    let root = repo.root().to_string_lossy().into_owned();
    let (code, out, _) = run(&["resolve", "--root", &root, "apps/a/src/x.test.ts"], &root, &doc);
    assert_eq!(code, 0);
    assert_eq!(
        out,
        format!(
            "{{\"files\":[\"apps/a/src/bad.ts\",\"apps/a/src/ok.ts\",\"apps/a/src/unused.ts\",\"apps/a/src/x.test.ts\"],\"typed\":[\"no-throw\",\"no-try\"],\"payload\":{{\"version\":2,\"configs\":[{{\"file_paths\":[\"{root}/apps/a/src/x.test.ts\"],\"rules\":[{{\"name\":\"no-try\"}}]}}],\"source_overrides\":null,\"report_syntactic\":false,\"report_semantic\":false}}}}\n"
        )
    );
}
