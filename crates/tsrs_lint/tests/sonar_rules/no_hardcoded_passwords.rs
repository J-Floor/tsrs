use std::path::PathBuf;

use tsrs_lint::sonar_rules::no_hardcoded_passwords::js_to_lower_case;

use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

const DEFAULT_OPTS: &str = r#"{"passwordWords":["password","pwd","passwd","passphrase"]}"#;
const REVIEW_PASSWORD_DESC: &str = "Review this potentially hard-coded password.";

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

const CHECK_JS_TSCONFIG: &str = r#"{
  "compilerOptions": {
    "jsx": "preserve",
    "target": "esnext",
    "module": "commonjs",
    "strict": true,
    "esModuleInterop": true,
    "lib": ["esnext"],
    "experimentalDecorators": true,
    "skipLibCheck": true,
    "skipDefaultLibCheck": true,
    "allowJs": true,
    "checkJs": true,
    "noEmit": true,
    "types": []
  },
  "include": ["**/*.ts", "**/*.tsx", "**/*.js"]
}"#;

fn valid(code: &str) -> ValidCase {
    ValidCase::ts(code).with_options(DEFAULT_OPTS)
}

fn invalid(code: &str) -> InvalidCase {
    InvalidCase::ts(code, vec![ExpectedError::id("reviewPassword")]).with_options(DEFAULT_OPTS)
}

#[test]
fn test_no_hardcoded_passwords() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "no-hardcoded-passwords",
        &[
            // Empty password
            valid(r#"let password = """#),
            // Low-entropy single dictionary words
            valid("const password = 'password';"),
            valid("const password = 'secret';"),
            valid("const password = 'admin';"),
            // Ultra-short dummy values (below minimum length)
            valid("const password = 'pw';"),
            valid("const password = 'old';"),
            valid("const password = 'new';"),
            valid("let password = 'foo';"),
            // Low-entropy test passwords
            valid("const password = 'testpass';"),
            // Strings with spaces are natural language, not credentials
            valid(r#"const PASSWORD_REQUIRED = "Password is required";"#),
            valid(
                r#"const PASSWORD_POLICY = "Password must be at least 8 characters and include an uppercase letter, a number, and a special character.";"#,
            ),
            valid(r#"const PASSWORDS_NO_MATCH = "Passwords do not match";"#),
            valid(r#"const CONFIRM_PASSWORD = "Confirm your password";"#),
            valid(
                "const PASSWORD_RESET_MSG = 'Password reset is not available through the platform. Please reset your password through your SSO provider.';",
            ),
            // i18n translations with spaces
            valid("const translations = { Password: 'Mot de passe' };"),
            valid("const translations = { 'Forgot password?': 'Mot de passe oublie ?' };"),
            valid("const translations = { 'New Password': 'Nouveau mot de passe' };"),
            // i18n single-word labels (low entropy)
            valid("const translations = { Password: 'Password' };"),
            // CSS / XPath selectors (contain brackets/quotes)
            valid(r#"const selectors = { password_Input: '[id="password"]' };"#),
            valid(r#"const selectors = { password_Input: '//input[@id="password"]' };"#),
            // URL path segments (contain slashes)
            valid(r#"const reset_password_url = "/api/auth/reset_password/";"#),
            valid("const apiEndpoints = { createpassword: '/v1/security/createpassword' };"),
            // Module path references (contain slashes)
            valid(
                "const moduleMap = { 'reset-password-dialog/index.ts': '@app/users/reset-password-dialog' };",
            ),
            // HTML input type = 'password'
            valid("let passwordType = 'password';"),
            // OAuth2 grant type
            valid("const oauthBody = { grant_type: 'password' };"),
            // Default operator with low-entropy fallback
            valid("let password; password = env.PASSWORD ?? 'default';"),
            // Ternary with low-entropy values
            valid("const password = isDev ? 'pass' : 'pass';"),
            valid("const password = `${env.PASSWORD}`;"),
            // URL with low-entropy password value
            valid(r#"let url = "https://example.com?password=foo";"#),
            // Excluded by shared secret patterns despite high entropy
            valid("const apiPassword = 'xK9cafebabevL5nQ8wR3';"),
            valid("const dbPassword = '${API_SECRET_TOKEN}';"),
            valid(
                "const configPassword = 'arn:aws:secretsmanager:us-east-1:123456789012:secret:MyAppSecret';",
            ),
            // Empty word list disables the variable-name check (`?? DEFAULT_NAMES` keeps []).
            ValidCase::ts("const password = 'xK9#mP2$vL5nQ8wR';")
                .with_options(r#"{"passwordWords":[]}"#),
            // Invalid escape in a template: cooked is null.
            valid(r"const password = `xK9#\unicode`;"),
            // ESTree AccessorProperty is not a PropertyDefinition.
            valid("class A { accessor password = 'xK9#mP2$vL5nQ8wR'; }"),
            // Lookahead word that does not match.
            ValidCase::ts(r#"let url = "https://example.com?password=hl2OAIXXZ60";"#)
                .with_options(r#"{"passwordWords":["pass(?=x)word"]}"#),
            // Backreference word that does not match.
            ValidCase::ts(r#"let url = "https://example.com?pasx=hl2OAIXXZ60";"#)
                .with_options(r#"{"passwordWords":["pa(s)\\1"]}"#),
            // Default options omitted
            ValidCase::ts("const password = 'password';"),
        ],
        &[
            // High-entropy random-looking strings
            InvalidCase::ts(
                "const dbPassword = 'xK9#mP2$vL5nQ8wR';",
                vec![
                    ExpectedError::line("reviewPassword", 1).with_description(REVIEW_PASSWORD_DESC),
                ],
            )
            .with_options(DEFAULT_OPTS),
            invalid("const apiPassword = 'a3f8G2kL9pQ5mN7x';"),
            invalid("const servicePassword = 'Jx!9kL#mP2vN5qW8';"),
            invalid("const servicePassword = `Jx!9kL#mP2vN5qW8`;"),
            // Case-insensitive detection
            invalid("const PASSWORD = 'xK9#mP2$vL5nQ8wR';"),
            invalid("const PASSword = 'xK9#mP2$vL5nQ8wR';"),
            // Different password word variations
            invalid("const passphrase = 'xK9#mP2$vL5nQ8wR';"),
            // Assignment expression
            invalid("let my_pwd; my_pwd = 'xK9#mP2$vL5nQ8wR';"),
            // Class property
            invalid(
                "
      export class Example {
        public testingPassword = 'xK9#mP2$vL5nQ8wR';
      }
      ",
            ),
            // Object property
            invalid("const config = { passwd: 'xK9#mP2$vL5nQ8wR' };"),
            // URL parameters with high-entropy password
            invalid(r#"let url = "https://example.com?password=hl2OAIXXZ60";"#),
            invalid(r#"let url = "https://example.com?PASSWORD=hl2OAIXXZ60";"#),
            invalid(r#"let url = "https://example.com?PASSword=hl2OAIXXZ60";"#),
            invalid("let url = `https://example.com?password=hl2OAIXXZ60`;"),
            // Custom password words
            InvalidCase::ts(
                "let secret = 'xK9#mP2$vL5nQ8wR';",
                vec![ExpectedError::id("reviewPassword")],
            )
            .with_options(r#"{"passwordWords":["secret"]}"#),
            InvalidCase::ts(
                "let secret = 'xK9#mP2$vL5nQ8wR';",
                vec![ExpectedError::id("reviewPassword")],
            )
            .with_options(r#"{"passwordWords":["SECRET"]}"#),
            InvalidCase::ts(
                r#"let url = "https://example.com?token=hl2OAIXXZ60";"#,
                vec![ExpectedError::id("reviewPassword")],
            )
            .with_options(r#"{"passwordWords":["token"]}"#),
            // Hex hash used as password
            invalid("const password_hash = '8fe2708bcf9c44c89ab44d0c70bf3d17';"),
            // Base64 encoded string as password
            invalid("const password_b64 = 'dGhpcyBpcyBhIHNlY3JldA==';"),
            // High-entropy in object literal
            invalid("const prodConfig = { password: 'Z8k#mP2$vL5nQ9wR3xJ7' };"),
            // UUID used as password
            invalid("const password_uuid = '7c4a8d09-ca37-4273-8ecb-312b7b4e2b19';"),
            // Default operator with high-entropy fallback
            invalid("let password; password = env.PASSWORD ?? 'xK9#mP2$vL5nQ8wR';"),
            // Ternary with high-entropy value
            invalid("const password = isDev ? 'xK9#mP2$vL5nQ8wR' : 'a3f8G2kL9pQ5mN7x';"),
            // Binding name spans its type annotation (typescript-estree).
            invalid("const x: Password = 'xK9#mP2$vL5nQ8wR';"),
            // Parenthesised initializer is reported without the parentheses.
            InvalidCase::ts(
                "const password = ('xK9#mP2$vL5nQ8wR');",
                vec![ExpectedError::at("reviewPassword", 1, 19)],
            )
            .with_options(DEFAULT_OPTS),
            // Logical assignment and computed key.
            invalid("let password; password ||= 'xK9#mP2$vL5nQ8wR';"),
            invalid("const o = { ['password']: 'xK9#mP2$vL5nQ8wR' };"),
            // ESLint array form of the options.
            InvalidCase::ts(
                "let secret = 'xK9#mP2$vL5nQ8wR';",
                vec![ExpectedError::id("reviewPassword")],
            )
            .with_options(r#"[{"passwordWords":["secret"]}]"#),
            // Words are regular expression sources.
            InvalidCase::ts(
                r#"let url = "https://example.com?pass_word=hl2OAIXXZ60";"#,
                vec![ExpectedError::id("reviewPassword")],
            )
            .with_options(r#"{"passwordWords":["pass.word"]}"#),
            InvalidCase::ts(
                r#"let url = "https://example.com?pass1word=hl2OAIXXZ60";"#,
                vec![ExpectedError::id("reviewPassword")],
            )
            .with_options(r#"{"passwordWords":["pass\\dword"]}"#),
            // Lookahead and backreference words match.
            InvalidCase::ts(
                r#"let url = "https://example.com?password=hl2OAIXXZ60";"#,
                vec![ExpectedError::id("reviewPassword")],
            )
            .with_options(r#"{"passwordWords":["pass(?=word)word"]}"#),
            InvalidCase::ts(
                r#"let url = "https://example.com?pass=hl2OAIXXZ60";"#,
                vec![ExpectedError::id("reviewPassword")],
            )
            .with_options(r#"{"passwordWords":["pa(s)\\1"]}"#),
            // No-substitution template literal type is a TemplateLiteral in ESTree.
            invalid("type A = `https://example.com?password=hl2OAIXXZ60`;"),
            // JSX attribute values are entity-decoded.
            InvalidCase::tsx(
                r#"const a = <input title="password=ab&#33;xK9mP2vL5nQ8" />;"#,
                vec![ExpectedError::id("reviewPassword")],
            )
            .with_options(DEFAULT_OPTS),
            // Value is searched from the match index; the second `=` is used.
            invalid(r#"let url = "a=b?password=hl2OAIXXZ60&x=1";"#),
            // Default options omitted
            InvalidCase::ts(
                "const dbPassword = 'xK9#mP2$vL5nQ8wR';",
                vec![ExpectedError::line("reviewPassword", 1)],
            ),
        ],
    );
}

#[test]
fn test_no_hardcoded_passwords_check_js_jsdoc_type() {
    // In a JS file with checkJs, reparsed JSDoc @type is placed into the declaration's Type
    // (before the name); ESTree has no annotation there. This must not slice with end < pos.
    let dir = TempFixtureDir::new("no_hardcoded_passwords_check_js", CHECK_JS_TSCONFIG);
    run_rule_tester(
        &dir.0,
        "no-hardcoded-passwords",
        &[],
        &[InvalidCase::new(
            "/** @type {string} */\nconst password = 'hl2OAIXXZ60';\n",
            "repro.js",
            vec![ExpectedError::line("reviewPassword", 2)],
        )
        .preserve_filename()
        .with_options(DEFAULT_OPTS)],
    );
}

#[test]
fn test_js_to_lower_case() {
    let cases = [
        ("PASSword", "password"),
        ("İ", "i\u{0307}"),
        ("ΑΣ", "ας"),
        ("ΣΑ", "σα"),
        ("ΑΣΑ", "ασα"),
        ("Σ", "σ"),
    ];
    for (input, want) in cases {
        assert_eq!(js_to_lower_case(input), want, "js_to_lower_case({input:?})");
    }
}
