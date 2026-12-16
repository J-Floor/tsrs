//! Cleartext protocol exclusion matching ported from
//! `internal/rules/no_clear_text_protocols/cleartext_protocol_exclusions.go`
//! (`SonarJS` `rules/S5332/cleartext-protocol-exclusions.ts`).

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::OnceLock;

use regex::Regex;
use tsrs_core::json::{self, Value};

const EXCLUSIONS_JSON: &str = include_str!("cleartext-protocol-exclusions.json");
const JAVA_MAX_INTEGER: u64 = 2_147_483_647;

/// Parsed match-semantics metadata from `cleartext-protocol-exclusions.json`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MatchSemantics {
    pub host_patterns_semantics: String,
    pub host_patterns_case_insensitive: bool,
    pub safe_url_prefixes_semantics: String,
    pub safe_url_prefixes_case_insensitive: bool,
    pub safe_url_prefixes_target: String,
}

struct LoadedExclusions {
    match_semantics: MatchSemantics,
    cleartext_protocols: Vec<String>,
    host_patterns: Vec<Regex>,
    safe_url_prefixes: Vec<String>,
    cleartext_authority: Regex,
}

fn exclusions() -> &'static LoadedExclusions {
    static EXCLUSIONS: OnceLock<LoadedExclusions> = OnceLock::new();
    EXCLUSIONS.get_or_init(load_exclusions)
}

fn single_label_regex() -> &'static Regex {
    static REGEX: OnceLock<Regex> = OnceLock::new();
    REGEX.get_or_init(|| {
        Regex::new(r"(?i)^(?:[^@]*@)?([a-z0-9](?:[a-z0-9-]*[a-z0-9])?)(?::([0-9]*))?$")
            .expect("valid singleLabelRegex")
    })
}

fn digits_or_hex_regex() -> &'static Regex {
    static REGEX: OnceLock<Regex> = OnceLock::new();
    REGEX.get_or_init(|| {
        Regex::new(r"(?i)^(?:[0-9]+|0x[0-9a-f]+)$").expect("valid digitsOrHexRegex")
    })
}

fn invalid_authority_char_regex() -> &'static Regex {
    static REGEX: OnceLock<Regex> = OnceLock::new();
    REGEX.get_or_init(|| {
        Regex::new(r#"[\p{Cc}\p{Z}<>"\\^`{|}]"#).expect("valid invalid_authority_char_regex")
    })
}

/// Returns the recognized cleartext protocol prefixes (`CLEARTEXT_PROTOCOLS`).
pub fn cleartext_protocols() -> &'static [String] {
    &exclusions().cleartext_protocols
}

/// Returns the `match` semantics declared in the embedded `cleartext-protocol-exclusions.json`.
pub fn match_semantics() -> &'static MatchSemantics {
    &exclusions().match_semantics
}

fn json_str_field<'a>(obj: &'a json::JsonMap, key: &str) -> &'a str {
    match obj.get(key) {
        Some(Value::String(s)) => s.as_str(),
        _ => panic!("no_clear_text_protocols: missing string field `{key}` in exclusions JSON"),
    }
}

fn json_bool_field(obj: &json::JsonMap, key: &str) -> bool {
    match obj.get(key) {
        Some(Value::Bool(b)) => *b,
        _ => panic!("no_clear_text_protocols: missing bool field `{key}` in exclusions JSON"),
    }
}

fn json_obj_field<'a>(obj: &'a json::JsonMap, key: &str) -> &'a json::JsonMap {
    match obj.get(key) {
        Some(Value::Object(map)) => map,
        _ => panic!("no_clear_text_protocols: missing object field `{key}` in exclusions JSON"),
    }
}

fn json_string_array_field(obj: &json::JsonMap, key: &str) -> Vec<String> {
    let Some(Value::Array(items)) = obj.get(key) else {
        panic!("no_clear_text_protocols: missing array field `{key}` in exclusions JSON");
    };
    items
        .iter()
        .map(|item| match item {
            Value::String(s) => s.clone(),
            _ => panic!("no_clear_text_protocols: non-string element in `{key}`"),
        })
        .collect()
}

/// Replaces unescaped `\d` with ASCII `[0-9]` so Rust's Unicode-mode `regex` crate
/// matches only ASCII digits, matching `JavaScript` and Go `RE2` `\d`.
fn replace_unescaped_digit_class(pattern: &str) -> String {
    let mut out = String::with_capacity(pattern.len());
    let mut chars = pattern.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('d') => out.push_str("[0-9]"),
                Some(next) => {
                    out.push('\\');
                    out.push(next);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(ch);
        }
    }
    out
}

fn load_exclusions() -> LoadedExclusions {
    let parsed = json::unmarshal(EXCLUSIONS_JSON).unwrap_or_else(|err| {
        panic!(
            "no_clear_text_protocols: invalid embedded cleartext-protocol-exclusions.json: {err}"
        )
    });
    let Value::Object(root) = parsed else {
        panic!(
            "no_clear_text_protocols: embedded cleartext-protocol-exclusions.json is not an object"
        );
    };

    let match_obj = json_obj_field(&root, "match");
    let host_match = json_obj_field(match_obj, "hostPatterns");
    let prefix_match = json_obj_field(match_obj, "safeUrlPrefixes");

    let match_semantics = MatchSemantics {
        host_patterns_semantics: json_str_field(host_match, "semantics").to_owned(),
        host_patterns_case_insensitive: json_bool_field(host_match, "caseInsensitive"),
        safe_url_prefixes_semantics: json_str_field(prefix_match, "semantics").to_owned(),
        safe_url_prefixes_case_insensitive: json_bool_field(prefix_match, "caseInsensitive"),
        safe_url_prefixes_target: json_str_field(prefix_match, "target").to_owned(),
    };

    assert!(
        match_semantics.host_patterns_semantics == "find"
            && match_semantics.safe_url_prefixes_semantics == "prefix"
            && match_semantics.safe_url_prefixes_target == "fullUrl",
        "no_clear_text_protocols: unsupported match semantics in cleartext-protocol-exclusions.json"
    );

    let cleartext_protocols = json_string_array_field(&root, "cleartextProtocols");

    let raw_host_patterns = json_obj_field(&root, "hostPatterns");
    let mut sorted_host_patterns: BTreeMap<String, String> = BTreeMap::new();
    for (name, value) in raw_host_patterns {
        let Value::String(pattern) = value else {
            panic!("no_clear_text_protocols: non-string host pattern `{name}`");
        };
        sorted_host_patterns.insert(name.to_owned(), pattern.clone());
    }

    let mut host_patterns = Vec::with_capacity(sorted_host_patterns.len());
    for (name, raw_pattern) in sorted_host_patterns {
        let rewritten = raw_pattern.replace("(?=:|$)", "(?::|$)");
        assert!(
            !rewritten.contains("(?=") && !rewritten.contains("(?!") && !rewritten.contains("(?<"),
            "no_clear_text_protocols: lookaround left in host pattern {name}"
        );
        let rewritten = replace_unescaped_digit_class(&rewritten);
        let final_pattern = if match_semantics.host_patterns_case_insensitive {
            format!("(?i){rewritten}")
        } else {
            rewritten
        };
        let compiled = Regex::new(&final_pattern).unwrap_or_else(|err| {
            panic!("no_clear_text_protocols: invalid host pattern `{name}`: {err}")
        });
        host_patterns.push(compiled);
    }

    let safe_url_prefixes: Vec<String> = json_string_array_field(&root, "safeUrlPrefixes")
        .into_iter()
        .map(|prefix| {
            if match_semantics.safe_url_prefixes_case_insensitive {
                js_lower(&prefix)
            } else {
                prefix
            }
        })
        .collect();

    // Extract the raw authority, skipping user information, even when a URL contains placeholders.
    // The explicit whitespace characters match Java's default `\s`.
    let escaped_protocols: Vec<String> = cleartext_protocols
        .iter()
        .map(|protocol| regex::escape(&protocol.replacen("://", "", 1)))
        .collect();
    let authority_pattern = format!(
        r"(?i)^(?:{})://(?:[^@\t\n\x0B\f\r /?#]*@)?([^\t\n\x0B\f\r /?#]+)",
        escaped_protocols.join("|")
    );
    let cleartext_authority =
        Regex::new(&authority_pattern).expect("valid cleartextAuthority regex");

    LoadedExclusions {
        match_semantics,
        cleartext_protocols,
        host_patterns,
        safe_url_prefixes,
        cleartext_authority,
    }
}

/// `JAVA_WHITESPACE` class: Commons calls `String.strip()`, whose whitespace definition
/// differs from `JavaScript`'s `trim()`.
fn is_java_whitespace(c: char) -> bool {
    matches!(
        c,
        '\t'..='\r'
            | '\u{001c}'..='\u{0020}'
            | '\u{1680}'
            | '\u{2000}'..='\u{2006}'
            | '\u{2008}'..='\u{200a}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{205f}'
            | '\u{3000}'
    )
}

/// Strips surrounding whitespace as Java's `String.strip()` does (`stripJavaWhitespace`).
pub fn strip_java_whitespace(value: &str) -> &str {
    value.trim_matches(is_java_whitespace)
}

/// `String.prototype.toLowerCase` for ASCII prefixes and protocol comparisons.
///
/// Rust's `str::to_lowercase` already maps `U+0130` to `"i\u{0307}"`, matching `JavaScript`.
pub(crate) fn js_lower(s: &str) -> String {
    s.to_lowercase()
}

/// Maps the two characters Unicode `(?i)` folds onto ASCII letters (`U+017F` long s and
/// `U+212A` Kelvin sign) that `JavaScript` `/i` (without `u`) does not fold.
fn js_case_fold(s: &str) -> Cow<'_, str> {
    if s.contains(['\u{017f}', '\u{212a}']) {
        Cow::Owned(s.replace(['\u{017f}', '\u{212a}'], "\u{fffd}"))
    } else {
        Cow::Borrowed(s)
    }
}

fn starts_with_cleartext_protocol(lower: &str) -> bool {
    cleartext_protocols().iter().any(|protocol| lower.starts_with(protocol.as_str()))
}

/// Applies the Commons cleartext protocol exclusions (`isSafeWithoutTls`).
pub fn is_safe_without_tls(value: &str) -> bool {
    let loaded = exclusions();
    let stripped = strip_java_whitespace(value);
    let lower = js_lower(stripped);
    let prefix_target = if loaded.match_semantics.safe_url_prefixes_case_insensitive {
        lower.as_str()
    } else {
        stripped
    };
    if !starts_with_cleartext_protocol(&lower) {
        return true;
    }
    if loaded.safe_url_prefixes.iter().any(|prefix| prefix_target.starts_with(prefix.as_str())) {
        return true;
    }

    let folded_stripped = js_case_fold(stripped);
    let Some(captures) = loaded.cleartext_authority.captures(&folded_stripped) else {
        return false;
    };
    let Some(authority_match) = captures.get(1) else {
        return false;
    };
    let authority = authority_match.as_str();
    if loaded.host_patterns.iter().any(|pattern| pattern.is_match(authority)) {
        return true;
    }

    // Commons validates the complete authority separately: malformed paths do not disable this exemption.
    let Some(scheme_pos) = stripped.find("://") else {
        return false;
    };
    let mut raw_authority = &stripped[scheme_pos + "://".len()..];
    // `split('://', 2)[1]`: the text up to the next `://`.
    if let Some(end) = raw_authority.find("://") {
        raw_authority = &raw_authority[..end];
    }
    if let Some(end) = raw_authority.find(['/', '?', '#']) {
        raw_authority = &raw_authority[..end];
    }
    let folded_raw = js_case_fold(raw_authority);
    let Some(single_label) = single_label_regex().captures(&folded_raw) else {
        return false;
    };
    let host = if let Some(m) = single_label.get(1) { m.as_str() } else { "" };
    let port = if let Some(m) = single_label.get(2) { m.as_str() } else { "" };
    !digits_or_hex_regex().is_match(host)
        && port_at_most_java_max_integer(port)
        && !has_invalid_authority_character(raw_authority)
        && !raw_authority.contains(['[', ']'])
}

/// `Number(port ?? 0) <= JAVA_MAX_INTEGER` for a digit string.
fn port_at_most_java_max_integer(port: &str) -> bool {
    if port.is_empty() {
        return true;
    }
    port.parse::<u64>().is_ok_and(|n| n <= JAVA_MAX_INTEGER)
}

/// Matches ``/[\p{Cc}\p{Z}<>"\\^`{|}]|%(?![\da-f]{2})/iu``.
fn has_invalid_authority_character(s: &str) -> bool {
    if invalid_authority_char_regex().is_match(s) {
        return true;
    }
    let bytes = s.as_bytes();
    for (i, &b) in bytes.iter().enumerate() {
        if b == b'%'
            && (i + 2 >= bytes.len()
                || !bytes[i + 1].is_ascii_hexdigit()
                || !bytes[i + 2].is_ascii_hexdigit())
        {
            return true;
        }
    }
    false
}
