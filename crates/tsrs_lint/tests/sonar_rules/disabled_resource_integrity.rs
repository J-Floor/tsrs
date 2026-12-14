use std::path::PathBuf;

use crate::helpers::{ExpectedError, InvalidCase, ValidCase, run_rule_tester};

struct TempFixtureDir(PathBuf);

impl TempFixtureDir {
    fn new(name: &str, tsconfig: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("tsrs_lint_sonar_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp fixture dir");
        std::fs::write(dir.join("tsconfig.json"), tsconfig).expect("write tsconfig.json");
        Self(dir)
    }
}

impl Drop for TempFixtureDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const DOM_TSCONFIG: &str = r#"{
  "compilerOptions": {
    "jsx": "preserve",
    "target": "esnext",
    "module": "commonjs",
    "moduleDetection": "force",
    "strict": true,
    "esModuleInterop": true,
    "lib": ["es2015", "es2017", "esnext", "DOM"],
    "experimentalDecorators": true,
    "skipLibCheck": true,
    "skipDefaultLibCheck": true,
    "types": []
  },
  "include": ["**/*.ts", "**/*.tsx"]
}"#;

#[test]
fn test_disabled_resource_integrity() {
    let dir = TempFixtureDir::new("disabled_resource_integrity", DOM_TSCONFIG);
    run_rule_tester(
        &dir.0,
        "disabled-resource-integrity",
        &[
            ValidCase::ts(
                r#"
      var script = document.createElement("script");
      script.src = "https://cdn.jsdelivr.net/npm/jquery@3.7.1/dist/jquery.min.js";
      script.integrity = "sha256-CSXorXvZcTkaix6Yvo6HppcZGetbYMGWSFlBw8HfCJo=";
      script.crossOrigin = "anonymous";
      document.head.appendChild(script);
            "#,
            ),
            ValidCase::ts(
                r#"
      var script = document.createElement("script");
      script.src = getSource();
      script.crossOrigin = "anonymous";
      document.head.appendChild(script);
            "#,
            ),
            ValidCase::ts(
                r#"
      var script = document.createElement("script");
      script.src = "https://cdn.jsdelivr.net/npm/jquery@3.7.1/dist/jquery.min.js";
      if (x) {
        script.src = getSource();
      }
      script.crossOrigin = "anonymous";
      document.head.appendChild(script);
            "#,
            ),
            ValidCase::ts(
                r#"
      var script = document.other("script");
      script.src = "https://cdn.jsdelivr.net/npm/jquery@3.7.1/dist/jquery.min.js";
      if (x) {
        script.src = getSource();
      }
      script.crossOrigin = "anonymous";
      document.head.appendChild(script);
            "#,
            ),
            ValidCase::ts(
                r#"
      var script = other.createElement("script");
      script.src = "https://cdn.jsdelivr.net/npm/jquery@3.7.1/dist/jquery.min.js";
      if (x) {
        script.src = getSource();
      }
      script.crossOrigin = "anonymous";
      document.head.appendChild(script);
            "#,
            ),
            ValidCase::ts(
                r#"
      var script = getScript();
      script.src = getSource();
      var [a, b] = getArray();
      script.crossOrigin = "anonymous";
      document.head.appendChild(script);
            "#,
            ),
            ValidCase::ts(
                r#"
      var script = document.createElement("script");
      script.src = "https://cdn.jsdelivr.net/npm/jquery@3.7.1/dist/jquery.min.js";
      var other = script.src;
      script.integrity = "sha256-CSXorXvZcTkaix6Yvo6HppcZGetbYMGWSFlBw8HfCJo=";
      script.crossOrigin = "anonymous";
      document.head.appendChild(script);
            "#,
            ),
            ValidCase::ts(
                r#"
      var script = document.createElement("other");
      script.src = "https://cdn.jsdelivr.net/npm/jquery@3.7.1/dist/jquery.min.js";
      script.crossOrigin = "anonymous";
      document.head.appendChild(script);
            "#,
            ),
            ValidCase::ts(
                r#"
      function load(crossOrigin: any) {
        var script = document.createElement("script");
        script.src = "https://cdn.jsdelivr.net/npm/jquery@3.7.1/dist/jquery.min.js";
        script.integrity = "sha256-CSXorXvZcTkaix6Yvo6HppcZGetbYMGWSFlBw8HfCJo=";
        script.crossOrigin = crossOrigin;
        document.head.appendChild(script);
      }
            "#,
            ),
            ValidCase::ts(
                r#"
      var script = document.createElement("script");
      script.src = "https://cdn.jsdelivr.net/npm/jquery@3.7.1/dist/jquery.min.js";
      script.integrity = "sha256-CSXorXvZcTkaix6Yvo6HppcZGetbYMGWSFlBw8HfCJo=";
      script.crossOrigin = "use-credentials";
      script.crossOrigin = "anonymous";
      document.head.appendChild(script);
            "#,
            ),
            ValidCase::ts(
                r#"
        if (cond) {
          var script = document.createElement( "script" );
          script.src = "https://cdn.jsdelivr.net/npm/jquery@3.7.1/dist/jquery.min.js";
        }
            "#,
            ),
            ValidCase::ts(
                r#"
      var script = document.createElement("script");
      script.src = "https://code.jquery.com/jquery-3.4.1.min.js";
      document.head.appendChild(script);
            "#,
            ),
            ValidCase::ts(
                r#"
      var script = document.createElement("script");
      script.src = "https://www.googletagmanager.com/gtag/js?id=UA-XXXXX-X";
      document.head.appendChild(script);
            "#,
            ),
            ValidCase::ts(
                r#"
      var script = document.createElement("script");
      script.src = "https://js.stripe.com/v3/stripe.js";
      document.head.appendChild(script);
            "#,
            ),
            ValidCase::ts(
                r#"
      var script = document.createElement("script");
      script.src = "https://cdn.example.com/latest/script.js";
      document.head.appendChild(script);
            "#,
            ),
            ValidCase::ts(
                r#"
      var script = document.createElement("script");
      script.src = "https://cdn.example.com/script-1.2.3.min.js";
      document.head.appendChild(script);
            "#,
            ),
        ],
        &[
            InvalidCase::ts(
                r#"
      var script = document.createElement("script");
      script.src = "https://cdnjs.cloudflare.com/ajax/libs/jquery/3.4.1/jquery.min.js";
      script.crossOrigin = "anonymous";
      document.head.appendChild(script);
            "#,
                vec![
                    ExpectedError::at("missingIntegrity", 2, 11).with_description(
                        "Add an integrity attribute to this element to enforce integrity checks.",
                    ),
                ],
            ),
            InvalidCase::ts(
                r#"
      var script = document.createElement("script");
      script.src = "//cdnjs.cloudflare.com/ajax/libs/jquery/3.4.1/jquery.min.js";
      script.crossOrigin = "anonymous";
      document.head.appendChild(script);
            "#,
                vec![ExpectedError::id("missingIntegrity")],
            ),
            InvalidCase::ts(
                r#"
      var script = document.createElement("script");
      script.src = "https://cdn.jsdelivr.net/npm/jquery@3.7.1/dist/jquery.min.js";
      document.head.appendChild(script);
            "#,
                vec![ExpectedError::id("missingBoth").with_description(
                    r#"Add integrity and crossorigin="anonymous" attributes to this element to enforce integrity checks."#,
                )],
            ),
            InvalidCase::ts(
                r#"
      var script = document.createElement("script");
      script.src = "https://cdn.jsdelivr.net/npm/jquery@3.7.1/dist/jquery.min.js";
      script.integrity = "sha256-CSXorXvZcTkaix6Yvo6HppcZGetbYMGWSFlBw8HfCJo=";
      document.head.appendChild(script);
            "#,
                vec![ExpectedError::line("missingCrossOrigin", 2).with_description(
                    r#"Add a crossorigin="anonymous" attribute to this element to enforce integrity checks."#,
                )],
            ),
            InvalidCase::ts(
                r#"
      var script = document.createElement("script");
      script.src = "https://cdn.jsdelivr.net/npm/jquery@3.7.1/dist/jquery.min.js";
      script.integrity = "sha256-CSXorXvZcTkaix6Yvo6HppcZGetbYMGWSFlBw8HfCJo=";
      script.crossOrigin = "use-credentials";
      document.head.appendChild(script);
            "#,
                vec![ExpectedError::id("missingCrossOrigin")],
            ),
            InvalidCase::ts(
                r#"
      var script = document.createElement("script");
      script.src = "https://cdn.jsdelivr.net/npm/jquery@3.7.1/dist/jquery.min.js";
      script.integrity = "sha256-CSXorXvZcTkaix6Yvo6HppcZGetbYMGWSFlBw8HfCJo=";
      script.crossOrigin = "anonymous";
      script.crossOrigin = "use-credentials";
      document.head.appendChild(script);
            "#,
                vec![ExpectedError::id("missingCrossOrigin")],
            ),
            InvalidCase::ts(
                r#"
      var script = document.createElement("script");
      script.src = "https://cdn.jsdelivr.net/npm/bootstrap@5/dist/js/bootstrap.min.js";
      document.head.appendChild(script);
            "#,
                vec![ExpectedError::id("missingBoth")],
            ),
            InvalidCase::ts(
                r#"
      var script = document.createElement("script");
      script.src = "https://example.com/libs/v5.3.0/script.min.js";
      document.head.appendChild(script);
            "#,
                vec![ExpectedError::id("missingBoth")],
            ),
            InvalidCase::ts(
                r#"
      var script = document.createElement("script");
      script.src = "https://cdn.example.com/1.2.3";
      document.head.appendChild(script);
            "#,
                vec![ExpectedError::id("missingBoth")],
            ),
            InvalidCase::ts(
                r#"
      var script = document.createElement("script");
      script.src = "https://cdn.jsdelivr.net/npm/bootstrap@5.3.0";
      document.head.appendChild(script);
            "#,
                vec![ExpectedError::id("missingBoth")],
            ),
            InvalidCase::ts(
                r#"
      var script = document.createElement("script");
      script.src = "https://cdn.jsdelivr.net/npm/react@19.0.0-rc.1/umd/react.production.min.js";
      document.head.appendChild(script);
            "#,
                vec![ExpectedError::id("missingBoth")],
            ),
            InvalidCase::ts(
                r#"
      var script = document.createElement("script");
      script.src = "https://example.com/libs/3.7.1-beta.3/script.min.js";
      document.head.appendChild(script);
            "#,
                vec![ExpectedError::id("missingBoth")],
            ),
            InvalidCase::ts(
                r#"
      var script = document.createElement("script");
      script.src = "https://cdn.example.com/1.2/script.js";
      document.head.appendChild(script);
            "#,
                vec![ExpectedError::id("missingBoth")],
            ),
            InvalidCase::ts(
                r#"
      var script = document.createElement("script");
      script.src = "https://cdn.jsdelivr.net/npm/bootstrap@5.3/dist/js/bootstrap.min.js";
      document.head.appendChild(script);
            "#,
                vec![ExpectedError::id("missingBoth")],
            ),
        ],
    );
}
