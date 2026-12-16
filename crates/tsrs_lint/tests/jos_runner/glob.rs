//! `Bun.Glob` semantics (as Bun 1.4 printed them) and J-OS `files.test.ts` (`isIgnored`).

use tsrs_lint::jos_runner::glob::{is_match, scan};
use tsrs_lint::jos_runner::scope::is_ignored;

#[test]
fn matches_as_bun_glob_does() {
    for (pattern, path, expected) in [
        ("**/*.ts", ".hidden/a.ts", true),
        ("**/*.ts", "a/.hidden.ts", true),
        ("*.ts", ".x.ts", true),
        ("src/**/*.ts", "src/a.ts", true),
        ("src/**/*.ts", "src/x/y/a.ts", true),
        ("**/test-stubs/**", "test-stubs/a.ts", true),
        ("**/test-stubs/**", "a/test-stubs", false),
        ("**/test-stubs/**", "a/test-stubs/b/c.ts", true),
        ("**/*.test.*", "a.test.ts", true),
        ("**/*.test.*", "x/a.test.", true),
        ("convex/**", "convex", false),
        ("convex/**", "convex/a/b", true),
        ("{src,functions}/**/*.{ts,tsx}", "functions/a.tsx", true),
        ("a/*/b", "a//b", true),
        ("a/**/b", "a/b", true),
        ("**", "a/b", true),
        ("*", "a/b", false),
        ("a?c", "abc", true),
        ("a?c", "a/c", false),
        ("[ab].ts", "b.ts", true),
        ("[!ab].ts", "c.ts", true),
        ("**/vite.config.ts", "vite.config.ts", true),
        ("a/**", "a/", true),
        ("a\\*b", "a*b", true),
        ("*.ts", "./a.ts", false),
        ("{a,b{c,d}}/x", "bd/x", true),
        ("**/*", "a", true),
        ("a/**/", "a/b/", true),
        ("src/**/*.{ts,tsx}", "src/a.TS", false),
    ] {
        assert_eq!(is_match(pattern, path), expected, "{pattern} vs {path}");
    }
}

#[test]
fn ignores_declarations_vite_configs_and_package_globs() {
    assert!(is_ignored("apps/web/src/types.d.ts", &[]));
    assert!(is_ignored("packages/design-system/demo/vite.config.ts", &[]));
    let demo = ["packages/design-system/**/*.demo.tsx".to_owned()];
    assert!(is_ignored("packages/design-system/src/Button.demo.tsx", &demo));
    assert!(!is_ignored("packages/design-system/src/Button.tsx", &demo));
}

#[test]
fn scan_skips_hidden_entries_and_symbolic_links() {
    let root = std::env::temp_dir().join(format!("jos-glob-scan-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for dir in ["src/.h", "src/x", "real"] {
        std::fs::create_dir_all(root.join(dir)).unwrap();
    }
    for file in ["src/a.ts", "src/.b.ts", "src/.h/c.ts", "src/x/d.ts", "real/e.ts"] {
        std::fs::write(root.join(file), "").unwrap();
    }
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink("../real", root.join("src/link")).unwrap();
        std::os::unix::fs::symlink("../real/e.ts", root.join("src/f.ts")).unwrap();
    }
    let mut found = scan(&root, "src/**/*.ts");
    found.sort();
    assert_eq!(found, ["src/a.ts", "src/x/d.ts"]);
    let mut found = scan(&root, "{src,real}/**/*.ts");
    found.sort();
    assert_eq!(found, ["real/e.ts", "src/a.ts", "src/x/d.ts"]);
    std::fs::remove_dir_all(&root).unwrap();
}
