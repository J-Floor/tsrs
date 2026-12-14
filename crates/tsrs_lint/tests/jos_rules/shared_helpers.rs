//! Unit tests for `jos_rules::shared::{thin_view_scope, boundaries_shared}` ported from Go's
//! `scope_test.go` and `matcher_test.go`.

use tsrs_lint::jos_rules::shared::boundaries_shared::{
    self, Element, Entity, Matcher, Options, ORIGIN_CORE, ORIGIN_EXTERNAL, ORIGIN_LOCAL,
};
use tsrs_lint::jos_rules::shared::thin_view_scope::Scope;

#[test]
fn thin_view_scope_matches_any_globs() {
    let scope = Scope::new("/pkg").expect("valid absolute root");
    let cases: &[(&str, &[&str], bool)] = &[
        ("/pkg/src/a/b/c.tsx", &["src/**/*.{ts,tsx}"], true),
        ("/pkg/src/c.ts", &["src/**/*.{ts,tsx}"], true),
        ("/pkg/src/c.js", &["src/**/*.{ts,tsx}"], false),
        ("/pkg/convex/x/y.ts", &["convex/**"], true),
        ("/pkg/convex/x/y.ts", &["convex/*.ts"], false),
        ("/pkg/convex/a.ts", &["convex/?.ts"], true),
        ("/pkg/convex/.hidden/a.ts", &["convex/**/*.ts"], true),
        ("/other/src/a.ts", &["src/**"], false),
        ("/pkg/view/a.tsx", &["domain/**", "view/**"], true),
        ("/pkg/view/a.tsx", &[], false),
    ];
    for &(file, globs, want) in cases {
        let glob_vec: Vec<String> = globs.iter().map(|&g| g.to_owned()).collect();
        assert_eq!(
            scope.matches(file, &glob_vec),
            want,
            "matches({file:?}, {globs:?}) != {want}"
        );
    }
}

#[test]
fn thin_view_scope_requires_absolute_root() {
    assert!(Scope::new("").is_err());
    assert!(Scope::new("pkg").is_err());
}

#[test]
fn boundaries_shared_builtins_and_origins() {
    assert!(boundaries_shared::is_builtin("fs"));
    assert!(boundaries_shared::is_builtin("fs/promises"));
    assert!(boundaries_shared::is_builtin("node:test"));
    assert!(!boundaries_shared::is_builtin("test"));
    assert!(!boundaries_shared::is_builtin("events/x"));

    assert_eq!(boundaries_shared::origin_for("node:fs", false), ORIGIN_CORE);
    assert_eq!(boundaries_shared::origin_for("solid-js", true), ORIGIN_EXTERNAL);
    assert_eq!(boundaries_shared::origin_for("./a", false), ORIGIN_LOCAL);

    assert_eq!(boundaries_shared::origin_unresolved("node:sqlite"), ORIGIN_CORE);
    assert_eq!(boundaries_shared::origin_unresolved("@j-os/result"), ORIGIN_EXTERNAL);
    assert_eq!(boundaries_shared::origin_unresolved("./missing"), ORIGIN_LOCAL);

    assert_eq!(boundaries_shared::module_source("@scope/pkg/sub"), "@scope/pkg");
    assert_eq!(boundaries_shared::module_source("lodash/fp"), "lodash");
    assert_eq!(boundaries_shared::module_source("node:fs/promises"), "node:fs");
}

#[test]
fn boundaries_shared_element_captures_and_internal_skip() {
    let matcher = Matcher::compile(Options {
        root: "/proj".into(),
        elements: vec![
            Element {
                element_type: "module".into(),
                pattern: vec!["src/modules/*".into()],
                capture: vec!["name".into()],
            },
            Element {
                element_type: "shared".into(),
                pattern: vec!["src/shared".into()],
                capture: vec![],
            },
        ],
        include: vec!["src/**/*".into()],
        default: "disallow".into(),
        ..Default::default()
    })
    .expect("compile matcher");

    let from: Entity = matcher.describe_file("src/modules/foo/a.ts");
    let same_mod: Entity = matcher.describe_file("src/modules/foo/b.ts");
    let other_mod: Entity = matcher.describe_file("src/modules/bar/b.ts");
    assert_eq!(from.element.element_type, "module");
    assert_eq!(from.element.captured.get("name").map(String::as_str), Some("foo"));
    // Same element path -> skipped (not checked)
    assert!(!matcher.check(&from, &same_mod).checked);
    // Different module -> checked and disallowed
    let verdict = matcher.check(&from, &other_mod);
    assert!(verdict.checked && !verdict.allowed);
}
