//! The scope document and the merged scope (J-OS `config.ts`, whose behaviour `scope.test.ts` pinned on the repo).

use std::path::{Path, PathBuf};

use tsrs_lint::jos_runner::scope::{load_scope, parse_document, typed_rule_names};

/// A fixture repository with the given files, removed when dropped.
pub struct Repo(pub PathBuf);

impl Repo {
    pub fn new(name: &str, files: &[(&str, &str)]) -> Self {
        let root = std::env::temp_dir().join(format!("jos-runner-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for (path, text) in files {
            let file = root.join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        }
        Self(root)
    }

    pub fn root(&self) -> &Path {
        &self.0
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn document(packages: &str) -> String {
    format!(
        r#"{{"version":1,"base_rules":{{"no-throw":"error","no-try":"error"}},"test_files":["**/*.test.*"],"test_rules":{{"no-throw":"off"}},"packages":{packages}}}"#
    )
}

#[test]
fn merges_files_and_groups_in_config_order() {
    let repo = Repo::new(
        "merge",
        &[
            ("apps/a/src/x.ts", ""),
            ("apps/a/src/x.test.ts", ""),
            ("apps/a/src/gen/g.ts", ""),
            ("apps/a/src/t.d.ts", ""),
            ("apps/a/src/.h/y.ts", ""),
            ("apps/b/index.js", ""),
        ],
    );
    let doc = parse_document(&document(
        r#"[{"config":"apps/a/lint-typed.config.ts","scope":{"files":["src/**/*.ts"],"ignores":["src/gen/**"],"groups":[{"files":["src/**/*.ts"],"ignores":["**/*.test.ts"],"rules":{"compat":["error",{"targets":{"chrome":76}}]}}]}},
            {"config":"apps/b/lint-typed.config.ts","scope":{"files":["index.js"]}}]"#,
    ))
    .unwrap();
    let scope = load_scope(repo.root(), &doc).unwrap();
    assert_eq!(scope.files, ["apps/a/src/x.test.ts", "apps/a/src/x.ts", "apps/b/index.js"]);
    let globs: Vec<Vec<String>> = scope.groups.iter().map(|g| g.files.clone()).collect();
    assert_eq!(
        globs,
        [
            vec!["apps/a/src/**/*.ts"],
            vec!["apps/a/**/*.test.*"],
            vec!["apps/a/src/**/*.ts"],
            vec!["apps/b/index.js"],
            vec!["apps/b/**/*.test.*"]
        ]
        .map(|g| g.into_iter().map(String::from).collect::<Vec<_>>())
    );
    assert_eq!(scope.groups[2].ignores, ["apps/a/**/*.test.ts"]);
    let typed = typed_rule_names(&scope.groups);
    assert!(typed.contains("compat") && typed.contains("no-try") && !typed.contains("no-console"));
}

#[test]
fn refuses_a_config_in_the_wrong_shape() {
    let repo = Repo::new("shape", &[]);
    for scope in ["null", r#"{"files":"src"}"#, r#"{"files":[],"groups":{}}"#] {
        let doc = parse_document(&document(&format!(
            r#"[{{"config":"apps/a/lint-typed.config.ts","scope":{scope}}}]"#
        )))
        .unwrap();
        assert_eq!(
            load_scope(repo.root(), &doc).unwrap_err(),
            "apps/a/lint-typed.config.ts must export lintScope = definePackage({...})"
        );
    }
}

#[test]
fn fails_when_a_required_file_is_gone() {
    let repo = Repo::new("required", &[("apps/a/convex/lib/result.ts", "")]);
    let doc = |required: &str| {
        parse_document(&document(&format!(
            r#"[{{"config":"apps/a/lint-typed.config.ts","scope":{{"files":[],"requiredFiles":["{required}"]}}}}]"#
        )))
        .unwrap()
    };
    assert!(load_scope(repo.root(), &doc("apps/a/convex/lib/result.ts")).is_ok());
    assert_eq!(
        load_scope(repo.root(), &doc("apps/a/gone.ts")).unwrap_err(),
        "apps/a/gone.ts is named by a rule option but is gone: update the lint-typed.config.ts that names it"
    );
}

#[test]
fn refuses_a_document_of_another_version() {
    assert!(parse_document(r#"{"version":2,"packages":[]}"#).is_err());
    assert!(parse_document("not json").is_err());
}
