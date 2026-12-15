//! Port of `J-Floor/tsgolint`'s `internal/rules/require_disable_reason/require_disable_reason.go`.
//!
//! Every `oxlint` disable directive needs a reason after ` -- `. J-OS has one
//! directive syntax, so `eslint-` and `tsgolint-` directives are refused outright.

use std::sync::OnceLock;

use regex::Regex;
use tsrs_ast::Node;
use tsrs_core::P;

use super::disable_enable_pair::real_comments;
use crate::protocol::{Range, RuleMessage};
use crate::rule::{Listener, Rule, RuleContext};

const MISSING_REASON_MESSAGE: &str =
    "Give a reason after ` -- `: why this rule does not apply here.";
const FOREIGN_DIRECTIVE_MESSAGE: &str =
    "Use oxlint-disable, with a reason after ` -- `: it covers every J-OS rule.";

const DIRECTIVE_KEYWORDS: &[&str] = &[
    "oxlint-disable-next-line",
    "oxlint-disable-line",
    "oxlint-disable",
    "oxlint-enable",
];

const FOREIGN_DIRECTIVE_NAMES: &[&str] = &[
    "eslint-disable-next-line",
    "eslint-disable-line",
    "eslint-disable",
    "eslint-enable",
    "tsgolint-disable-next-line",
    "tsgolint-disable-line",
    "tsgolint-disable",
    "tsgolint-enable",
];

fn reason_pattern() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\s-{2,}\s+\S").expect("reason pattern"))
}

pub struct RequireDisableReason;

impl Rule for RequireDisableReason {
    fn initialize(&mut self, context: &mut RuleContext<'_>) {
        let file = context.source_file;
        let text = file.text();
        for comment in real_comments(file) {
            check_comment(context, text, comment);
        }
    }

    fn listens_to(&self, _listener: Listener) -> bool {
        false
    }

    fn visit(&mut self, _listener: Listener, _node: P<Node>, _context: &mut RuleContext<'_>) {}
}

fn check_comment(context: &mut RuleContext<'_>, text: &str, comment: Range) {
    let raw = &text[comment.pos as usize..comment.end as usize];
    let body = if let Some(line) = raw.strip_prefix("//") {
        line
    } else {
        let without_open = raw.strip_prefix("/*").unwrap_or(raw);
        without_open.strip_suffix("*/").unwrap_or(without_open)
    };
    let body = body.trim_start();

    if is_foreign_directive(body) {
        context.report_range(
            comment,
            RuleMessage {
                id: "foreignDirective".into(),
                description: FOREIGN_DIRECTIVE_MESSAGE.into(),
                help: String::new(),
            },
        );
        return;
    }

    for &keyword in DIRECTIVE_KEYWORDS {
        let Some(rest) = body.strip_prefix(keyword) else {
            continue;
        };
        if !rest.is_empty() && !starts_with_space(rest) {
            return;
        }
        if keyword.ends_with("-enable") || reason_pattern().is_match(rest) {
            return;
        }
        context.report_range(
            comment,
            RuleMessage {
                id: "missingReason".into(),
                description: MISSING_REASON_MESSAGE.into(),
                help: String::new(),
            },
        );
        return;
    }
}

fn is_foreign_directive(body: &str) -> bool {
    for &name in FOREIGN_DIRECTIVE_NAMES {
        if let Some(rest) = body.strip_prefix(name)
            && (rest.is_empty() || starts_with_space(rest))
        {
            return true;
        }
    }
    false
}

fn starts_with_space(s: &str) -> bool {
    s.chars().next().is_some_and(char::is_whitespace)
}
