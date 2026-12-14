//! Port of `J-Floor/tsgolint`'s `internal/rules/disable_enable_pair/disable_enable_pair.go`.
//!
//! Every block disable (`oxlint-disable`, `tsgolint-disable`, `eslint-disable`) needs a
//! matching block enable of the same prefix in the same file.

use std::sync::OnceLock;

use regex::Regex;
use tsrs_ast::{Kind, Node, SourceFile};
use tsrs_core::P;
use tsrs_core::json::Value;

use crate::protocol::{Range, RuleMessage};
use crate::rule::{Listener, Rule, RuleContext, trim_node_range};

const MISSING_PAIR_MESSAGE_ID: &str = "missingPair";
const MISSING_RULE_PAIR_MESSAGE_ID: &str = "missingRulePair";

fn directive_pattern() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"(?s)^\s*(oxlint|tsgolint|eslint)-(disable|enable)(?:\s|$)(.*)$")
            .expect("directive pattern")
    })
}

fn reason_separator() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\s-{2,}(?:\s|$)").expect("reason separator"))
}

fn rule_id_line_break() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new("\r\n|[\r\n\u{2028}\u{2029}]").expect("line break regex"))
}

struct Area {
    prefix: String,
    rule_id: String,
    comment: Range,
    open: bool,
}

pub struct DisableEnablePair {
    allow_whole_file: bool,
}

impl DisableEnablePair {
    pub fn new(options: &Value) -> Result<Self, String> {
        let mut allow_whole_file = false;
        match options {
            Value::Null => {}
            Value::Object(map) => {
                if let Some(raw) = map.get("allowWholeFile") {
                    match raw {
                        Value::Null => {}
                        Value::Bool(b) => allow_whole_file = *b,
                        _ => {
                            return Err(
                                "disable-enable-pair: allowWholeFile must be a boolean".into()
                            );
                        }
                    }
                }
            }
            _ => return Err("disable-enable-pair: options must be an object".into()),
        }
        Ok(Self { allow_whole_file })
    }
}

impl Rule for DisableEnablePair {
    fn initialize(&mut self, context: &mut RuleContext<'_>) {
        let file = context.source_file;
        let text = file.text();
        let first_token = first_token_start(file);
        if self.allow_whole_file && first_token.is_none() {
            return;
        }
        let first_token_pos = first_token.unwrap_or(0);

        for area in find_areas(text, &real_comments(file)) {
            if !area.open {
                continue;
            }
            if self.allow_whole_file && area.comment.pos < first_token_pos {
                continue;
            }
            if area.rule_id.is_empty() {
                context.report_range(
                    area.comment,
                    RuleMessage {
                        id: MISSING_PAIR_MESSAGE_ID.into(),
                        description: format!("Requires '{}-enable' directive.", area.prefix),
                        help: String::new(),
                    },
                );
                continue;
            }
            let loc = rule_id_range(text, area.comment, &area.rule_id).unwrap_or(area.comment);
            context.report_range(
                loc,
                RuleMessage {
                    id: MISSING_RULE_PAIR_MESSAGE_ID.into(),
                    description: format!(
                        "Requires '{}-enable' directive for '{}'.",
                        area.prefix, area.rule_id
                    ),
                    help: String::new(),
                },
            );
        }
    }

    fn listens_to(&self, _listener: Listener) -> bool {
        false
    }

    fn visit(&mut self, _listener: Listener, _node: P<Node>, _context: &mut RuleContext<'_>) {}
}

fn find_areas(text: &str, comments: &[Range]) -> Vec<Area> {
    let mut areas: Vec<Area> = Vec::new();
    for &comment in comments {
        let raw = &text[comment.pos as usize..comment.end as usize];
        let Some(after_open) = raw.strip_prefix("/*") else {
            continue;
        };
        let body = after_open.strip_suffix("*/").unwrap_or(after_open);
        let Some(caps) = directive_pattern().captures(body) else {
            continue;
        };
        let prefix = &caps[1];
        let action = &caps[2];
        let ids = rule_ids(&caps[3]);

        if action == "disable" {
            if ids.is_empty() {
                areas.push(Area {
                    prefix: prefix.to_owned(),
                    rule_id: String::new(),
                    comment,
                    open: true,
                });
            } else {
                for id in ids {
                    areas.push(Area {
                        prefix: prefix.to_owned(),
                        rule_id: id.to_owned(),
                        comment,
                        open: true,
                    });
                }
            }
            continue;
        }
        for area in &mut areas {
            if !area.open || area.prefix != prefix {
                continue;
            }
            if ids.is_empty() || ids.iter().any(|id| *id == area.rule_id) {
                area.open = false;
            }
        }
    }
    areas
}

fn rule_ids(rest: &str) -> Vec<&str> {
    let with_space = format!(" {rest}");
    let slice = match reason_separator().find(&with_space) {
        Some(m) => &with_space[..m.start()],
        None => &with_space,
    };
    // Because `slice` is backed by a temporary `String`, map back to offsets in `rest`.
    let end_in_rest = slice.len().saturating_sub(1);
    rest[..end_in_rest]
        .split(|c: char| c == ',' || c.is_whitespace())
        .filter(|s| !s.is_empty())
        .collect()
}

fn rule_id_range(text: &str, comment: Range, rule_id: &str) -> Option<Range> {
    let raw = &text[comment.pos as usize..comment.end as usize];
    let body_start = comment.pos as usize + 2;
    let body = raw.strip_prefix("/*")?.strip_suffix("*/").unwrap_or(&raw[2..]);
    let pattern =
        Regex::new(&format!(r"([\s,]|^){}(?:[\s,]|$)", regex::escape(rule_id))).ok()?;

    let breaks: Vec<(usize, usize)> =
        rule_id_line_break().find_iter(body).map(|m| (m.start(), m.end())).collect();
    let mut lo = 0usize;
    for i in 0..=breaks.len() {
        let (hi, next) = if i < breaks.len() { breaks[i] } else { (body.len(), body.len()) };
        if let Some(caps) = pattern.captures(&body[lo..hi]) {
            let prefix_end = caps.get(1)?.end();
            let start = body_start + lo + prefix_end;
            return Some(Range {
                pos: u32::try_from(start).unwrap_or(u32::MAX),
                end: u32::try_from(start + rule_id.len()).unwrap_or(u32::MAX),
            });
        }
        lo = next;
    }
    None
}

fn first_token_start(file: P<SourceFile>) -> Option<u32> {
    let mut scanner = tsrs_scanner::Scanner::new();
    scanner.set_text(file.text());
    scanner.set_skip_trivia(true);
    if scanner.scan() == Kind::EndOfFile { None } else { Some(scanner.token_start()) }
}

/// Returns all real comments in `file`, in source order, skipping inside literals and JSX text.
pub(crate) fn real_comments(file: P<SourceFile>) -> Vec<Range> {
    let text = file.text();
    let literals = literal_ranges(file);

    let mut scanner = tsrs_scanner::Scanner::new();
    scanner.set_text(text);
    scanner.set_skip_trivia(false);

    let mut comments = Vec::new();
    let mut scan_segment = |from: u32, to: u32| {
        if from >= to {
            return;
        }
        scanner.reset_token_state(from);
        loop {
            let kind = scanner.scan();
            if kind == Kind::EndOfFile || scanner.token_start() >= to {
                return;
            }
            if matches!(kind, Kind::SingleLineCommentTrivia | Kind::MultiLineCommentTrivia) {
                comments.push(Range { pos: scanner.token_start(), end: scanner.token_end() });
            }
        }
    };

    let mut cursor = 0u32;
    for literal in literals {
        scan_segment(cursor, literal.pos);
        cursor = literal.end;
    }
    scan_segment(cursor, u32::try_from(text.len()).unwrap_or(u32::MAX));
    comments
}

fn literal_ranges(file: P<SourceFile>) -> Vec<Range> {
    fn visit(file: P<SourceFile>, node: P<Node>, ranges: &mut Vec<Range>) {
        match node.kind() {
            Kind::StringLiteral
            | Kind::NoSubstitutionTemplateLiteral
            | Kind::TemplateHead
            | Kind::TemplateMiddle
            | Kind::TemplateTail
            | Kind::RegularExpressionLiteral => {
                ranges.push(trim_node_range(file, node));
                return;
            }
            Kind::JsxText | Kind::JsxTextAllWhiteSpaces => {
                ranges.push(Range {
                    pos: node.pos().expect_source("jsx text pos"),
                    end: node.end().expect_source("jsx text end"),
                });
                return;
            }
            _ => {}
        }
        node.for_each_child(&mut |child| {
            visit(file, child, ranges);
            false
        });
    }

    let mut ranges = Vec::new();
    file.as_node().for_each_child(&mut |child| {
        visit(file, child, &mut ranges);
        false
    });
    ranges
}
