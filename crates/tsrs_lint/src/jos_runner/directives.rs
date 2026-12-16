//! The oxlint disable comments in a file, honoured for the typed rules.
//!
//! They are read the way `ESLint` reads its own: `oxlint-disable-next-line <rule>`, `oxlint-disable-line <rule>`, and the block pair `oxlint-disable` /
//! `oxlint-enable`. oxlint reads the same comments for its own rules, so a directive is read here only when every rule
//! it names is typed. Rule names are bare rule names. `eslint-` comments are not directives here.
//!
//! A directive that names no typed rule is oxlint's and is ignored here. A directive that names no rule, or mixes typed
//! and oxlint rules, is a finding.
//!
//! Comments come from the parser, so text inside a string, a template or a regex literal is never a comment. A line
//! comment counts only as the same-line and next-line forms; an `oxlint-disable` written as a line comment is a
//! finding, not a silent no-op. A bare `oxlint-enable` line comment has no rules, so it is oxlint's and is ignored. A
//! block comment counts as every form, and may span lines.
//!
//! A disable that suppresses no diagnostic is reported as unused, as `ESLint` reports unused disable directives.

use rustc_hash::FxHashSet;
use tsrs_ast::{ExternalModuleIndicatorOptions, SourceFileParseOptions};
use tsrs_core::tspath;

use super::position::{LineColumn, Locator};
use crate::jos_rules::disable_enable_pair::real_comments;

const PREFIX: &str = "oxlint-";
const NEXT_LINE_SCOPE: &str = "-next-line";
const FORM_RULE: &str = "invalid-disable-directive";
const NO_RULE_MESSAGE: &str = "name the rules this disables";
const MIXED_RULES_MESSAGE: &str = "name typed rules and oxlint rules in separate comments";
/// The rule a directive reports as unused: a finding id, not an oxlint rule.
pub const UNUSED_RULE: &str = "unused-disable-directive";

/// JavaScript's `\s`: its white space and line terminators.
pub fn is_js_space(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202f}'
                | '\u{205f}'
                | '\u{3000}'
                | '\u{feff}'
    )
}

/// Whether a directive's rules are all typed, all oxlint's, or a mix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
    Typed,
    Oxlint,
    Mixed,
}

/// The rule names in a directive's body, the text after the directive keyword.
///
/// The reason after the separator (two or more dashes with white space before, and white space or the end after) is
/// not read as rules.
pub fn rules_of(body: &str) -> Vec<String> {
    let list = &body[..reason_start(body).unwrap_or(body.len())];
    list.split(',')
        .map(|name| name.trim_matches(is_js_space))
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Where `\s-{2,}(?:\s|$)` first matches in `body`.
fn reason_start(body: &str) -> Option<usize> {
    let chars: Vec<(usize, char)> = body.char_indices().collect();
    for (i, &(at, c)) in chars.iter().enumerate() {
        if !is_js_space(c) {
            continue;
        }
        let dashes = chars[i + 1..].iter().take_while(|(_, c)| *c == '-').count();
        if dashes < 2 {
            continue;
        }
        match chars.get(i + 1 + dashes) {
            None => return Some(at),
            Some(&(_, after)) if is_js_space(after) => return Some(at),
            Some(_) => {}
        }
    }
    None
}

/// The rule names lint:typed runs: an `oxlint-` directive naming one of them is read here.
#[derive(Debug, Default)]
pub struct TypedRules(FxHashSet<String>);

impl TypedRules {
    pub fn contains(&self, rule: &str) -> bool {
        self.0.contains(rule)
    }
}

impl FromIterator<String> for TypedRules {
    fn from_iter<I: IntoIterator<Item = String>>(names: I) -> Self {
        Self(names.into_iter().collect())
    }
}

/// Who owns a directive's rules.
///
/// An empty list counts as typed (a bare `oxlint-enable`); callers that need a named rule check the length first.
pub fn owner_of(rules: &[String], typed: &TypedRules) -> Owner {
    let typed_count = rules.iter().filter(|rule| typed.contains(rule)).count();
    if typed_count == rules.len() {
        Owner::Typed
    } else if typed_count == 0 {
        Owner::Oxlint
    } else {
        Owner::Mixed
    }
}

/// A comment's text without its markers, and the UTF-8 offsets it spans.
pub struct Comment {
    pub block: bool,
    pub inner: String,
    pub start: u32,
    pub end: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Kind {
    /// A line or next-line directive, taking effect on `line`.
    Scoped {
        line: u32,
    },
    Disable,
    Enable,
}

#[derive(Clone, Debug)]
struct Directive {
    kind: Kind,
    /// Where the comment starts: a block directive takes effect from here, and the unused report points here.
    at: LineColumn,
    rules: Vec<String>,
    keyword: String,
}

/// A finding about a directive: an unused disable, or a directive in the wrong form.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub line: u32,
    pub column: u32,
    pub rule: String,
    pub message: String,
}

fn problem_at(at: LineColumn, message: String) -> Problem {
    Problem { line: at.line, column: at.column, rule: FORM_RULE.into(), message }
}

/// A directive, a wrong-form problem, or neither (an ordinary comment).
enum Read {
    Nothing,
    Directive(Directive),
    Problem(Problem),
}

/// `^\s*oxlint-(disable|enable)(-next-line|-line)?(?=\s|$)([\s\S]*)$`: the action, the scope and the body.
fn parse_head(inner: &str) -> Option<(&str, &str, &str)> {
    let rest = inner.trim_start_matches(is_js_space).strip_prefix(PREFIX)?;
    let (action, rest) = if let Some(rest) = rest.strip_prefix("disable") {
        ("disable", rest)
    } else {
        ("enable", rest.strip_prefix("enable")?)
    };
    let (scope, body) = if let Some(body) = rest.strip_prefix(NEXT_LINE_SCOPE) {
        (NEXT_LINE_SCOPE, body)
    } else if let Some(body) = rest.strip_prefix("-line") {
        ("-line", body)
    } else {
        ("", rest)
    };
    let ends_word = body.chars().next().is_none_or(is_js_space);
    if ends_word {
        return Some((action, scope, body));
    }
    // The regex backtracks to an empty scope when a scope is not followed by white space.
    if !scope.is_empty() && rest.chars().next().is_none_or(is_js_space) {
        return Some((action, "", rest));
    }
    None
}

fn read_comment(comment: &Comment, locator: &Locator, typed: &TypedRules) -> Read {
    let Some((action, scope, body)) = parse_head(&comment.inner) else {
        return Read::Nothing;
    };
    if !scope.is_empty() && action != "disable" {
        return Read::Nothing;
    }
    let rules = rules_of(body);
    if !comment.block && action == "enable" && rules.is_empty() {
        return Read::Nothing;
    }
    let start = locator.at_byte(comment.start);
    if action == "disable" && rules.is_empty() {
        return Read::Problem(problem_at(start, NO_RULE_MESSAGE.into()));
    }
    match owner_of(&rules, typed) {
        Owner::Oxlint => return Read::Nothing,
        Owner::Mixed => return Read::Problem(problem_at(start, MIXED_RULES_MESSAGE.into())),
        Owner::Typed => {}
    }
    let keyword = format!("oxlint-{action}{scope}");
    if !scope.is_empty() {
        let end = locator.at_byte(comment.end);
        if scope == NEXT_LINE_SCOPE {
            return Read::Directive(Directive {
                kind: Kind::Scoped { line: end.line + 1 },
                at: start,
                rules,
                keyword,
            });
        }
        // ESLint rejects a block disable-line that spans lines: it applies nothing.
        if comment.block && start.line != end.line {
            return Read::Nothing;
        }
        return Read::Directive(Directive {
            kind: Kind::Scoped { line: start.line },
            at: start,
            rules,
            keyword,
        });
    }
    if !comment.block {
        return Read::Problem(problem_at(
            start,
            format!("{keyword} must be a block comment: write /* {keyword} <rules> */"),
        ));
    }
    let kind = if action == "disable" { Kind::Disable } else { Kind::Enable };
    Read::Directive(Directive { kind, at: start, rules, keyword })
}

/// The comments of a file's text, from the parser: never text inside a string, template, regex or JSX text.
pub fn comments_of(file_name: &str, text: &str) -> Vec<Comment> {
    let region = tsrs_core::arena::Region::new_scratch(text.len().saturating_mul(4) + (64 << 10));
    let _scope = region.enter();
    let options = SourceFileParseOptions {
        file_name: file_name.to_owned(),
        path: tspath::Path::from(file_name),
        external_module_indicator_options: ExternalModuleIndicatorOptions::default(),
    };
    // The owned form gives the text's slot back when the region is freed.
    let file = tsrs_parser::parse_source_file_owned(
        options,
        text.to_owned(),
        tsrs_core::ensure_script_kind_from_file_name(file_name),
    );
    real_comments(file)
        .into_iter()
        .map(|range| {
            let raw = &text[range.pos as usize..range.end as usize];
            let (block, inner) = raw.strip_prefix("//").map_or_else(
                || {
                    let open = raw.strip_prefix("/*").unwrap_or(raw);
                    (true, open.strip_suffix("*/").unwrap_or(open))
                },
                |line| (false, line),
            );
            Comment { block, inner: inner.to_owned(), start: range.pos, end: range.end }
        })
        .collect()
}

/// The lookup one file's directives answer with.
///
/// It says whether a rule is disabled at a 1-based line and column, recording which directives were used, then lists
/// the directives no lookup used and the ones in the wrong form.
pub struct DisableIndex {
    scoped: Vec<Directive>,
    blocks: Vec<Directive>,
    used_scoped: Vec<bool>,
    used_blocks: Vec<bool>,
    order: Vec<(bool, usize)>,
    form_problems: Vec<Problem>,
}

impl DisableIndex {
    /// The index for a file.
    ///
    /// A file without the `oxlint-` prefix is not parsed at all. `typed` is the set of rule names lint:typed runs.
    /// `file_name` is the absolute path the parser names the file by.
    pub fn new(file_name: &str, text: &str, locator: &Locator, typed: &TypedRules) -> Self {
        let mut index = Self {
            scoped: Vec::new(),
            blocks: Vec::new(),
            used_scoped: Vec::new(),
            used_blocks: Vec::new(),
            order: Vec::new(),
            form_problems: Vec::new(),
        };
        if !text.contains(PREFIX) {
            return index;
        }
        for comment in comments_of(file_name, text) {
            match read_comment(&comment, locator, typed) {
                Read::Nothing => {}
                Read::Problem(problem) => index.form_problems.push(problem),
                Read::Directive(directive) => {
                    if matches!(directive.kind, Kind::Scoped { .. }) {
                        index.order.push((true, index.scoped.len()));
                        index.scoped.push(directive);
                    } else {
                        index.order.push((false, index.blocks.len()));
                        index.blocks.push(directive);
                    }
                }
            }
        }
        index.used_scoped = vec![false; index.scoped.len()];
        index.used_blocks = vec![false; index.blocks.len()];
        index
    }

    pub fn is_disabled(&mut self, line: u32, column: u32, rule: &str) -> bool {
        let mut is_scoped_hit = false;
        for (i, directive) in self.scoped.iter().enumerate() {
            if directive.kind == (Kind::Scoped { line }) && covers(&directive.rules, rule) {
                self.used_scoped[i] = true;
                is_scoped_hit = true;
            }
        }
        if is_scoped_hit {
            return true;
        }
        let mut is_disabled_here = false;
        let mut deciding = None;
        for (i, block) in self.blocks.iter().enumerate() {
            let starts_before =
                block.at.line < line || (block.at.line == line && block.at.column <= column);
            if !starts_before {
                break;
            }
            if !covers(&block.rules, rule) {
                continue;
            }
            is_disabled_here = block.kind == Kind::Disable;
            deciding = Some(i);
        }
        if is_disabled_here && let Some(i) = deciding {
            self.used_blocks[i] = true;
        }
        is_disabled_here
    }

    /// The wrong-form problems, then each scoped or disable directive no lookup used, in comment order.
    pub fn problems(self) -> Vec<Problem> {
        let mut problems = self.form_problems;
        for (scoped, i) in self.order {
            let (directive, used) = if scoped {
                (&self.scoped[i], self.used_scoped[i])
            } else {
                (&self.blocks[i], self.used_blocks[i])
            };
            if used || directive.kind == Kind::Enable {
                continue;
            }
            problems.push(Problem {
                line: directive.at.line,
                column: directive.at.column,
                rule: UNUSED_RULE.into(),
                message: format!(
                    "{} {} suppresses nothing; remove it",
                    directive.keyword,
                    directive.rules.join(", ")
                ),
            });
        }
        problems
    }
}

/// Whether a directive's rule list covers `rule`.
///
/// Only a bare `oxlint-enable` has an empty list, and it ends every block disable.
fn covers(rules: &[String], rule: &str) -> bool {
    rules.is_empty() || rules.iter().any(|name| name == rule)
}
