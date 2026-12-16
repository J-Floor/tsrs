// SonarQube JavaScript Plugin
// Copyright (C) SonarSource Sàrl
// mailto:info AT sonarsource DOT com
//
// You can redistribute and/or modify this program under the terms of
// the Sonar Source-Available License Version 1, as published by SonarSource Sàrl.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.
// See the Sonar Source-Available License for more details.
//
// You should have received a copy of the Sonar Source-Available License
// along with this program; if not, see https://sonarsource.com/license/ssal/
//
// Rust translation of `internal/sonar/secrets/secret_exclusion.go` (ported from
// SonarJS `rules/helpers/secret-exclusion.ts` master @ 7d097df4).
//
// Third-party data: `secret-patterns.json`, embedded verbatim, comes from
// `@sonarsource/analyzer-commons-configurations` 2.38.0-15747 (LGPL-3.0-only).
//
// Engine parity notes:
//   - Two upstream patterns have hand-written matchers with exact JS `/i`
//     non-unicode semantics: `^.{0,5}$` and `(?<repeated>.)\k<repeated>{3}`.
//   - Four upstream patterns using `.` or `\S` are overridden to match JS line
//     terminators (`\n`, `\r`, U+2028, U+2029) and JS `WhiteSpace` /
//     `LineTerminator` exactly.
//   - Rust `regex::Regex` runs in Unicode mode by default, where `\w`, `\d`,
//     `\b`, `\B` match Unicode classes rather than ASCII; those shorthands are
//     rewritten to ASCII classes / `(?-u:\b)` to match JS non-unicode `/i`.
//   - JS `/i` (without `u`) does not fold U+017F (long s) or U+212A (Kelvin
//     sign) onto `s` and `k`; regex inputs map U+017F and U+212A to U+FFFD
//     before matching.
//   - Rust `str::to_lowercase` matches JS `String.prototype.toLowerCase` for
//     full Unicode case mapping (including U+0130 -> `i\u{0307}` and
//     U+212A -> `k`).

//! Secret-exclusion patterns ported from `internal/sonar/secrets/secret_exclusion.go`.

use std::borrow::Cow;
use std::sync::OnceLock;

use regex::Regex;
use rustc_hash::FxHashSet;
use tsrs_core::json::{self, Value};

const SECRET_PATTERNS_JSON: &str = include_str!("secret-patterns.json");

// JS `.` without the `s` flag: anything but a JS line terminator.
const JS_DOT_CLASS: &str = r"[^\n\r\u{2028}\u{2029}]";

// JS WhiteSpace and LineTerminator code points other than plain ASCII space.
// JS `\s` = space + JS_SPACE_CHARS.
const JS_SPACE_CHARS: &str =
    r"\t\n\v\f\r\u{00A0}\u{1680}\u{2000}-\u{200A}\u{2028}\u{2029}\u{202F}\u{205F}\u{3000}\u{FEFF}";

/// An upstream secret-exclusion pattern and its compiled matcher (find semantics, ignore case).
#[derive(Debug)]
pub struct Pattern {
    pub source: String,
    matcher: PatternMatcher,
}

#[derive(Debug)]
enum PatternMatcher {
    AtMostFiveChars,
    FourRepeated,
    Regex(Regex),
}

impl Pattern {
    /// Reports whether this pattern matches `value` with JS `/.../i` find semantics.
    pub fn is_match(&self, value: &str) -> bool {
        match &self.matcher {
            PatternMatcher::AtMostFiveChars => match_at_most_five_chars(value),
            PatternMatcher::FourRepeated => match_four_repeated(value),
            PatternMatcher::Regex(re) => re.is_match(&unfold_ascii_orbits(value)),
        }
    }
}

struct Loaded {
    compiled: Vec<Pattern>,
    unsupported: Vec<String>,
    exact: FxHashSet<String>,
}

fn hand_written_matcher(pattern: &str) -> Option<PatternMatcher> {
    match pattern {
        r"^.{0,5}$" => Some(PatternMatcher::AtMostFiveChars),
        r"(?<repeated>.)\k<repeated>{3}" => Some(PatternMatcher::FourRepeated),
        _ => None,
    }
}

fn regex_override(pattern: &str) -> Option<String> {
    match pattern {
        r"^\(\(.*\)\)$" => Some(format!(r"^\(\({JS_DOT_CLASS}*\)\)$")),
        r"^__.+__$" => Some(format!(r"^__{JS_DOT_CLASS}+__$")),
        r"^op:\/[\S\ ]+$" => Some(format!(r"^op:\/[^{JS_SPACE_CHARS}]+$")),
        r"^[a-zA-Z][a-zA-Z0-9+.-]*://\S+$" => {
            Some(format!(r"^[a-zA-Z][a-zA-Z0-9+.-]*://[^ {JS_SPACE_CHARS}]+$"))
        }
        _ => None,
    }
}

/// Reports whether `pattern` is handled by a hand-written matcher or explicit regex override.
pub fn has_pattern_rewrite(pattern: &str) -> bool {
    hand_written_matcher(pattern).is_some() || regex_override(pattern).is_some()
}

/// Rewrites JS ASCII shorthand escapes (`\w`, `\d`, `\b`, `\B`) so Rust's Unicode-mode
/// `regex::Regex` preserves JS non-unicode `/i` ASCII semantics.
fn ascii_shorthands_for_rust_regex(pattern: &str) -> String {
    let mut out = String::with_capacity(pattern.len());
    let mut in_class = false;
    let mut chars = pattern.chars();
    while let Some(ch) = chars.next() {
        match ch {
            '\\' => match chars.next() {
                Some('w') => out.push_str(if in_class { "0-9A-Za-z_" } else { "[0-9A-Za-z_]" }),
                Some('d') => out.push_str(if in_class { "0-9" } else { "[0-9]" }),
                Some('b') if !in_class => out.push_str(r"(?-u:\b)"),
                Some('B') if !in_class => out.push_str(r"(?-u:\B)"),
                Some(next) => {
                    out.push('\\');
                    out.push(next);
                }
                None => out.push('\\'),
            },
            '[' if !in_class => {
                in_class = true;
                out.push('[');
            }
            ']' if in_class => {
                in_class = false;
                out.push(']');
            }
            _ => out.push(ch),
        }
    }
    out
}

fn load() -> &'static Loaded {
    static LOADED: OnceLock<Loaded> = OnceLock::new();
    LOADED.get_or_init(|| {
        let root = json::unmarshal(SECRET_PATTERNS_JSON)
            .unwrap_or_else(|err| panic!("secrets: invalid embedded secret-patterns.json: {err}"));
        let Value::Object(map) = root else {
            panic!(
                "secrets: invalid embedded secret-patterns.json: top-level value is not an object"
            );
        };

        let mut compiled = Vec::new();
        let mut unsupported = Vec::new();
        let mut exact = FxHashSet::default();

        if let Some(Value::Array(groups)) = map.get("patternGroups") {
            for group in groups {
                let Value::Object(group_obj) = group else {
                    continue;
                };
                let Some(Value::Array(patterns)) = group_obj.get("patterns") else {
                    continue;
                };
                for pat_val in patterns {
                    let Value::String(pattern) = pat_val else {
                        continue;
                    };
                    if let Some(matcher) = hand_written_matcher(pattern) {
                        compiled.push(Pattern { source: pattern.clone(), matcher });
                        continue;
                    }
                    let translated = regex_override(pattern)
                        .unwrap_or_else(|| ascii_shorthands_for_rust_regex(pattern));
                    if let Ok(re) = Regex::new(&format!("(?i){translated}")) {
                        compiled.push(Pattern {
                            source: pattern.clone(),
                            matcher: PatternMatcher::Regex(re),
                        });
                    } else {
                        unsupported.push(pattern.clone());
                    }
                }
            }
        }

        if let Some(Value::Array(groups)) = map.get("exactMatchGroups") {
            for group in groups {
                let Value::Object(group_obj) = group else {
                    continue;
                };
                let Some(Value::Array(values)) = group_obj.get("values") else {
                    continue;
                };
                for val in values {
                    let Value::String(value) = val else {
                        continue;
                    };
                    exact.insert(js_lower(value));
                }
            }
        }

        Loaded { compiled, unsupported, exact }
    })
}

/// Returns the upstream patterns this engine could compile.
pub fn compiled_patterns() -> &'static [Pattern] {
    &load().compiled
}

/// Returns the upstream patterns this engine could not compile.
/// A non-empty slice indicates a bug that tests must catch.
pub fn unsupported_patterns() -> &'static [String] {
    &load().unsupported
}

/// Reports whether `value` matches the exact-match exclusion set using JS `toLowerCase` semantics.
pub fn is_exact_excluded_secret_value(value: &str) -> bool {
    load().exact.contains(&js_lower(value))
}

/// Reports whether a candidate secret value looks like a fake, placeholder,
/// encrypted, or otherwise non-sensitive value, per the `SecretClassifier`
/// patterns shared across `SonarSource` analyzers.
pub fn is_excluded_secret_value(value: &str) -> bool {
    let loaded = load();
    if loaded.exact.contains(&js_lower(value)) {
        return true;
    }
    loaded.compiled.iter().any(|p| p.is_match(value))
}

fn js_lower(s: &str) -> String {
    s.to_lowercase()
}

// Replaces the two non-ASCII characters that Unicode `(?i)` folds onto an ASCII
// letter but JS `/i` (without `u`) does not: U+017F (long s) and U+212A (Kelvin sign).
fn unfold_ascii_orbits(s: &str) -> Cow<'_, str> {
    if s.is_ascii() || !s.contains(['\u{017F}', '\u{212A}']) {
        return Cow::Borrowed(s);
    }
    Cow::Owned(
        s.chars()
            .map(|r| if r == '\u{017F}' || r == '\u{212A}' { '\u{FFFD}' } else { r })
            .collect(),
    )
}

fn is_js_line_terminator(r: char) -> bool {
    matches!(r, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

/// Matches JS `/^.{0,5}$/i`: no JS line terminator and at most 5 UTF-16 code units.
pub fn match_at_most_five_chars(value: &str) -> bool {
    let mut units = 0usize;
    for r in value.chars() {
        if is_js_line_terminator(r) {
            return false;
        }
        units += r.len_utf16();
        if units > 5 {
            return false;
        }
    }
    true
}

// ES2025 `Canonicalize(ch)` for a non-unicode ignoreCase regexp on a BMP scalar.
fn canonicalize(r: char) -> char {
    let mut upper = r.to_uppercase();
    let Some(u) = upper.next() else {
        return r;
    };
    if upper.next().is_some() || u.len_utf16() > 1 {
        return r;
    }
    if !r.is_ascii() && u.is_ascii() {
        return r;
    }
    u
}

/// Matches JS `/(?<repeated>.)\k<repeated>{3}/i`: four consecutive UTF-16 code
/// units equal under ES2025 `Canonicalize`, none of which is a line terminator.
pub fn match_four_repeated(value: &str) -> bool {
    let mut run = 0usize;
    let mut prev = '\0';
    for r in value.chars() {
        if is_js_line_terminator(r) || r.len_utf16() > 1 {
            run = 0;
            continue;
        }
        let c = canonicalize(r);
        if run > 0 && c == prev {
            run += 1;
        } else {
            run = 1;
            prev = c;
        }
        if run >= 4 {
            return true;
        }
    }
    false
}
