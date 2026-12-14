use tsrs_lint::sonar_rules::no_hardcoded_secrets::{
    DEFAULT_SECRET_WORDS, build_secret_word_regexps, is_secret_word, value_passes_post_validation,
};

use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

const SECRET: &str = "1IfHMPanImzX8ZxC-Ud6+YhXiLwlXq$f_-3v~.=";

#[test]
fn test_no_hardcoded_secrets() {
    let dir = minimal_fixture_dir();
    let cb_options = r#"{"secretWords": "api[_.-]?key,auth,credential,secret,token,yolo", "randomnessSensibility": 5.0}"#;
    let cb_options_array = r#"[{"secretWords": "api[_.-]?key,auth,credential,secret,token,yolo", "randomnessSensibility": 5}]"#;
    let empty_words = r#"{"secretWords": ""}"#;
    let invalid_words = r#"{"secretWords": "sel/\\", "randomnessSensibility": 0.5}"#;

    run_rule_tester(
        &dir,
        "no-hardcoded-secrets",
        &[
            ValidCase::ts("const secret = 'not a secret'"),
            ValidCase::ts(format!("const token = `{SECRET}`")),
            ValidCase::ts(format!("const safe = '{SECRET}'")),
            ValidCase::ts(format!("req.session.safe = '{SECRET}'")),
            // an empty string key is falsy in the TS, although the empty word matches it
            ValidCase::ts(format!("const o = {{ '': '{SECRET}' }}")).with_options(empty_words),
            ValidCase::ts(format!(
                "const abstractSecret = 1; abstract class A {{ abstract secret = '{SECRET}' }}"
            )),
            ValidCase::ts(format!("class A {{ accessor secret = '{SECRET}' }}")),
            ValidCase::ts(format!("a[b?.secret] = '{SECRET}'")),
            ValidCase::ts("[secret = foo || 'x'] = arr"),
        ],
        &[
            InvalidCase::ts(
                "
      secret = '9ah9w8dha9w8hd98h';
      ",
                vec![ExpectedError::id("message").with_description(
                    r#""secret" detected here, make sure this is not a hard-coded secret."#,
                )],
            )
            .with_options(invalid_words),
            InvalidCase::ts(
                r#"function func() {
  const token = 'rf6acB24J//1FZLRrKpjmBUYSnUX5CHlt/iD5vVVcgVuAIOB6hzcWjDnv16V6hDLevW0Qs4hKPbP1M4YfuDI16sZna1/VGRLkAbTk6xMPs4epH6A3ZqSyyI-H92y' // Noncompliant {{"token" detected here, make sure this is not a hard-coded secret.}}
//              ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
  let api_key = 'not enough entropy'
  api_key = 'rf6acB24J//1FZLRrKpjmBUYSnUX5CHlt/iD5vVVcgVuAIOB6hzcWjDnv16V6hDLevW0Qs4hKPbP1M4YfuDI16sZna1/VGRLkAbTk6xMPs4epH6A3ZqSyyI-H92y' // Noncompliant {{"api_key" detected here, make sure this is not a hard-coded secret.}}
}
function entropyTooLow() {
  const token = 'rf6acB24J//1FZLRrKpjmBUYSnUX5CHlt/iD5vVaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa'
}
class MyClass {
  secret = '1IfHMPanImzX8ZxC-Ud6+YhXiLwlXq$f_-3v~.=' // Noncompliant {{"secret" detected here, make sure this is not a hard-coded secret.}}
}

function inFunctionCall() {
  callWithSecret({ secret: '1IfHMPanImzX8ZxC-Ud6+YhXiLwlXq$f_-3v~.=' }) // Noncompliant {{"secret" detected here, make sure this is not a hard-coded secret.}}

  function callWithSecret({}) {}
}
function functionWithSecret({ secret = '1IfHMPanImzX8ZxC-Ud6+YhXiLwlXq$f_-3v~.=' }) { // Noncompliant {{"secret" detected here, make sure this is not a hard-coded secret.}}
//                                     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
  }
function cleanFunction(someArg, parameter='a string', anotherParameter: 42, ...args) {
  another_call(42, 'a string', parameter, { a_keyword: 42 }, args)

  function another_call(...foo) {}
}

const someObject = {
  secret: '1IfHMPanImzX8ZxC-Ud6+YhXiLwlXq$f_-3v~.=', // Noncompliant {{"secret" detected here, make sure this is not a hard-coded secret.}}
//        ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
  not_a_problem: 'not_a_secret',
  42: 'forty-two'
}

function multipleAssignment() {
  let nothing = 1, secret = '1IfHMPanImzX8ZxC-Ud6+YhXiLwlXq$f_-3v.~=', nothing_else = 2; // Noncompliant {{"secret" detected here, make sure this is not a hard-coded secret.}}
//                          ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
}
function assignmentWithType() {
  const secret: string = '1IfHMPanImzX8ZxC-Ud6+YhXiLwlXq$f_-3v~.=' // Noncompliant {{"secret" detected here, make sure this is not a hard-coded secret.}}
  let someVar: string;
  const anotherVar: number = 42
}

function defaultValues(foo) {
  let secret;
  secret = foo || '1IfHMPanImzX8ZxC-Ud6+YhXiLwlXq$f_-3v~.='; // Noncompliant {{"secret" detected here, make sure this is not a hard-coded secret.}}
  secret = foo ?? '1IfHMPanImzX8ZxC-Ud6+YhXiLwlXq$f_-3v~.='; // Noncompliant {{"secret" detected here, make sure this is not a hard-coded secret.}}
}

function customSecretWord() {
  const yolo = '1IfHMPanImzX8ZxC-Ud6+YhXiLwlXq$f_-3v~.='; // Noncompliant {{"yolo" detected here, make sure this is not a hard-coded secret.}}
}

function ternaryExpression(condition: boolean) {
  const secret = condition ? '1IfHMPanImzX8ZxC-Ud6+YhXiLwlXq$f_-3v~.=' : 'fallback'; // Noncompliant {{"secret" detected here, make sure this is not a hard-coded secret.}}
  const token = condition ? 'fallback' : '1IfHMPanImzX8ZxC-Ud6+YhXiLwlXq$f_-3v~.='; // Noncompliant {{"token" detected here, make sure this is not a hard-coded secret.}}
  const safe = condition ? 'not-a-secret' : 'also-not-a-secret';
}

const objectWithStringKeys = {
  'api-key': '1IfHMPanImzX8ZxC-Ud6+YhXiLwlXq$f_-3v~.=', // Noncompliant {{"api-key" detected here, make sure this is not a hard-coded secret.}}
  'auth-token': '1IfHMPanImzX8ZxC-Ud6+YhXiLwlXq$f_-3v~.=', // Noncompliant {{"auth-token" detected here, make sure this is not a hard-coded secret.}}
  'not-secret': 'some-value',
}

function memberExpressionAssignment(req, res, next) {
  req.session.secret = '1IfHMPanImzX8ZxC-Ud6+YhXiLwlXq$f_-3v~.='; // Noncompliant {{"secret" detected here, make sure this is not a hard-coded secret.}}
  req.session['token'] = '1IfHMPanImzX8ZxC-Ud6+YhXiLwlXq$f_-3v~.='; // Noncompliant {{"token" detected here, make sure this is not a hard-coded secret.}}
  req.session.safe = '1IfHMPanImzX8ZxC-Ud6+YhXiLwlXq$f_-3v~.='; // Compliant - property name doesn't match secret words
}
"#,
                vec![
                    ExpectedError::at("message", 2, 17).with_description(
                        r#""token" detected here, make sure this is not a hard-coded secret."#,
                    ),
                    ExpectedError::line("message", 5).with_description(
                        r#""api_key" detected here, make sure this is not a hard-coded secret."#,
                    ),
                    ExpectedError::line("message", 11).with_description(
                        r#""secret" detected here, make sure this is not a hard-coded secret."#,
                    ),
                    ExpectedError::line("message", 15).with_description(
                        r#""secret" detected here, make sure this is not a hard-coded secret."#,
                    ),
                    ExpectedError::at("message", 19, 40).with_description(
                        r#""secret" detected here, make sure this is not a hard-coded secret."#,
                    ),
                    ExpectedError::at("message", 29, 11).with_description(
                        r#""secret" detected here, make sure this is not a hard-coded secret."#,
                    ),
                    ExpectedError::at("message", 36, 29).with_description(
                        r#""secret" detected here, make sure this is not a hard-coded secret."#,
                    ),
                    ExpectedError::line("message", 40).with_description(
                        r#""secret" detected here, make sure this is not a hard-coded secret."#,
                    ),
                    ExpectedError::line("message", 47).with_description(
                        r#""secret" detected here, make sure this is not a hard-coded secret."#,
                    ),
                    ExpectedError::line("message", 48).with_description(
                        r#""secret" detected here, make sure this is not a hard-coded secret."#,
                    ),
                    ExpectedError::line("message", 52).with_description(
                        r#""yolo" detected here, make sure this is not a hard-coded secret."#,
                    ),
                    ExpectedError::line("message", 56).with_description(
                        r#""secret" detected here, make sure this is not a hard-coded secret."#,
                    ),
                    ExpectedError::line("message", 57).with_description(
                        r#""token" detected here, make sure this is not a hard-coded secret."#,
                    ),
                    ExpectedError::line("message", 62).with_description(
                        r#""api-key" detected here, make sure this is not a hard-coded secret."#,
                    ),
                    ExpectedError::line("message", 63).with_description(
                        r#""auth-token" detected here, make sure this is not a hard-coded secret."#,
                    ),
                    ExpectedError::line("message", 68).with_description(
                        r#""secret" detected here, make sure this is not a hard-coded secret."#,
                    ),
                    ExpectedError::line("message", 69).with_description(
                        r#""token" detected here, make sure this is not a hard-coded secret."#,
                    ),
                ],
            )
            .with_options(cb_options),
            // ESLint array-wrapped options form `[{...}]`
            InvalidCase::ts(
                format!("const yolo = '{SECRET}';"),
                vec![ExpectedError::at("message", 1, 14).with_description(
                    r#""yolo" detected here, make sure this is not a hard-coded secret."#,
                )],
            )
            .with_options(cb_options_array),
            // the empty word is the regexp /()/i, which matches every name
            InvalidCase::ts(
                format!("const a = '{SECRET}'"),
                vec![ExpectedError::at("message", 1, 11)],
            )
            .with_options(empty_words),
            InvalidCase::ts(
                format!("[secret = '{SECRET}'] = arr"),
                vec![ExpectedError::at("message", 1, 11)],
            ),
            InvalidCase::ts(
                format!("({{ secret = '{SECRET}' }} = o)"),
                vec![ExpectedError::id("message")],
            ),
            InvalidCase::ts(
                format!("({{ a: {{ tok: token = '{SECRET}' }} }} = o)"),
                vec![ExpectedError::id("message")],
            ),
            InvalidCase::ts(
                format!("({{ [secret]: '{SECRET}' }})"),
                vec![ExpectedError::id("message")],
            ),
            InvalidCase::ts(
                format!("(secret) = ('{SECRET}')"),
                vec![ExpectedError::at("message", 1, 13)],
            ),
            InvalidCase::ts(
                format!("secret ||= '{SECRET}'"),
                vec![ExpectedError::id("message")],
            ),
            InvalidCase::ts(
                format!("secret += '{SECRET}'"),
                vec![ExpectedError::id("message")],
            ),
            InvalidCase::ts(
                format!("function f(secret = '{SECRET}', {{ token = '{SECRET}' }}) {{}}"),
                vec![ExpectedError::id("message"), ExpectedError::id("message")],
            ),
            InvalidCase::ts(
                format!(
                    "class A {{ constructor(private secret = '{SECRET}') {{}} static token = '{SECRET}' }}"
                ),
                vec![ExpectedError::id("message"), ExpectedError::id("message")],
            ),
            InvalidCase::ts(
                format!("const x = {{ secret: (cond ? ('{SECRET}') : 'y') }}"),
                vec![ExpectedError::id("message")],
            ),
            InvalidCase::ts(
                format!("this.secret = '{SECRET}'; a['x'][token] = '{SECRET}'"),
                vec![ExpectedError::id("message"), ExpectedError::id("message")],
            ),
        ],
    );
}

#[test]
fn test_value_passes_post_validation() {
    // Minimum length: 1 first-class + 14 body + 1 final = 16 chars
    assert!(!value_passes_post_validation(""));
    assert!(!value_passes_post_validation(&"a".repeat(15)));
    assert!(value_passes_post_validation(&"a".repeat(16)));

    // Leading '=' is NOT in the first-char class; trailing '=' IS in the body/final class
    assert!(!value_passes_post_validation(&format!("={}", "=".repeat(15))));
    assert!(!value_passes_post_validation(&format!("={}", "a".repeat(15))));
    assert!(value_passes_post_validation(&format!("={}", "a".repeat(16))));
    assert!(value_passes_post_validation(&format!("a{}", "=".repeat(15))));
    assert!(!value_passes_post_validation(&format!("a{}", "=".repeat(14))));

    // Upper bound on segment length: max 1022 non-terminating items (`\\\\`) between first and final
    assert!(value_passes_post_validation(&format!("a{}a", r"\\\\".repeat(1022))));
    assert!(!value_passes_post_validation(&format!("a{}a", r"\\\\".repeat(1023))));

    // Four-backslash atom `\\\\` not followed by n, t, r, or "
    assert!(value_passes_post_validation(&format!("a{}a", r"\\\\".repeat(14))));
    assert!(!value_passes_post_validation(&format!("a{}a", r"\\\\".repeat(13))));
    // Ending on a four-backslash atom cannot satisfy the final char class
    assert!(!value_passes_post_validation(&format!("a{}", r"\\\\".repeat(15))));
    // Negative lookahead blocks `\\\\` before n, t, r, "
    assert!(!value_passes_post_validation(&format!("a{}n", r"\\\\".repeat(14))));
    assert!(!value_passes_post_validation(&format!("a{}t", r"\\\\".repeat(14))));
    assert!(!value_passes_post_validation(&format!("a{}r", r"\\\\".repeat(14))));
    assert!(!value_passes_post_validation(&format!("a{}\"", r"\\\\".repeat(14))));
    // Non-multiple-of-4 backslash run breaks the segment
    assert!(!value_passes_post_validation(&format!("a{}\\a", "a".repeat(13))));
    assert!(!value_passes_post_validation(&format!("a{}\\\\a", "a".repeat(13))));
    assert!(!value_passes_post_validation(&format!("a{}\\\\\\a", "a".repeat(13))));
    assert!(!value_passes_post_validation(&format!("a{}\\\\\\\\\\a", "a".repeat(13))));

    // Selected Node-verified cases from testdata/regex.json
    assert!(value_passes_post_validation(r"a\\\\a=_b+ar.naaa9n"));
    assert!(value_passes_post_validation(
        r#"aaa/Z$=b_aa9aar$9"\\\\Z/aa\\\\~"#,
    ));
    assert!(value_passes_post_validation(" .éarZ==n+aa9-ba+a$"));
    assert!(value_passes_post_validation(r" _aaataa+aaa==+-/\\\"));
    assert!(!value_passes_post_validation(r"a.a__é\\Z9\aZ$\a\.a\\_aa\.aba9\\\\"));
    assert!(!value_passes_post_validation("a/==a"));
    assert!(value_passes_post_validation(SECRET));
}

#[test]
fn test_secret_word_regexps_match_node() {
    let defaults = build_secret_word_regexps(DEFAULT_SECRET_WORDS);
    let default_cases: &[(&str, bool)] = &[
        ("secret", true),
        ("SECRET", true),
        ("Secret", true),
        ("ſecret", false),
        ("tokenſ", true),
        ("TOKEN", true),
        ("api_key", true),
        ("apikey", true),
        ("API-KEY", true),
        ("api.key", true),
        ("api key", false),
        ("apiKey", true),
        ("api_\u{212a}ey", false),
        ("api\u{212a}ey", false),
        ("AUTH", true),
        ("autH", true),
        ("auth_token", true),
        ("credentials", true),
        ("Credential", true),
        ("K", false),
        ("ſ", false),
        ("plain", false),
        ("", false),
        ("pass", false),
        ("sécret", false),
        ("mySecretValue", true),
        ("a\nsecret", true),
        ("\u{2028}token", true),
    ];
    for &(input, expected) in default_cases {
        assert_eq!(
            is_secret_word(&defaults, input),
            expected,
            "default secretWords on input {input:?}"
        );
    }

    let pattern_cases: &[(&str, &str, bool)] = &[
        ("yolo", "YOLO", true),
        ("yolo", "yolo", true),
        ("yolo", "abc", false),
        ("a.c", "abc", true),
        ("a.c", "a\nc", false),
        ("a.c", "a\u{2028}c", false),
        ("^x$", "x", true),
        ("^x$", "X", true),
        ("^x$", "xx", false),
        ("a|b", "ab", true),
        (r"\d+", "12", true),
        (r"\d+", "abc", false),
        ("x{2}", "xx", true),
        ("x{2}", "x", false),
        ("é", "É", true),
        ("é", "é", true),
        ("é", "e", false),
        ("ſ", "ſ", true),
        ("ſ", "s", false),
        ("ſ", "S", false),
        ("k", "K", true),
        ("k", "k", true),
        ("k", "\u{212a}", false),
        ("[a-c]+z", "abz", true),
        ("[a-c]+z", "ac", false),
        (r"\bfoo\b", "foo bar", true),
        (r"\bfoo\b", "xfoo", false),
        ("ab?c", "ac", true),
        ("ab?c", "AC", true),
        ("ab?c", "abc", true),
        ("x*", "", true),
        ("(a)(b)", "abz", true),
        ("[^a-z]", "YOLO", false),
        ("[^a-z]", "abc", false),
        ("[^a-z]", "a\nc", true),
        ("[^a-z]", "a\u{2028}c", true),
        ("[^a-z]", "É", true),
        ("[^a-z]", "ſ", true),
        ("[^a-z]", "\u{212a}", true),
        ("[^a-z]", "K", false),
        ("[^a-z]", "k", false),
        ("a$", "a", true),
        ("a$", "a\n", false),
    ];
    for &(word, input, expected) in pattern_cases {
        let compiled = build_secret_word_regexps(word);
        assert_eq!(
            is_secret_word(&compiled, input),
            expected,
            "word {word:?} on input {input:?}"
        );
    }

    // Invalid regex patterns must fall back to default secretWords
    let invalid_words = [r"sel/\", "(unclosed", "[a", "(?i)x", "a**", "*a"];
    for invalid in invalid_words {
        let compiled = build_secret_word_regexps(invalid);
        for input in ["secret", r"sel/\", "x"] {
            assert_eq!(
                is_secret_word(&compiled, input),
                is_secret_word(&defaults, input),
                "invalid word {invalid:?} fallback on input {input:?}"
            );
        }
    }
}
