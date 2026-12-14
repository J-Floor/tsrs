//! Port of `SonarJS` rule `publicly-writable-directories` (S5443) from
//! `internal/rules/publicly_writable_directories`.

use std::sync::OnceLock;

use regex::Regex;
use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext, trim_node_range};
use crate::sonar_rules::shared as sonar;

const UNIX_DIRECTORIES: &[&str] = &[
    "/tmp/",
    "/var/tmp/",
    "/usr/tmp/",
    "/dev/shm/",
    "/dev/mqueue/",
    "/run/lock/",
    "/var/run/lock/",
    "/library/caches/",
    "/users/shared/",
    "/private/tmp/",
    "/private/var/tmp/",
];

fn windows_directories_pattern() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"^[^\\]*(\\){1,2}(windows(\\){1,2}temp|temp|tmp)(\\.*|$)")
            .expect("valid windows directories regex")
    })
}

fn is_sensitive_env_variable(name: &str) -> bool {
    matches!(name, "TMPDIR" | "TMP" | "TEMPDIR" | "TEMP")
}

fn js_slice_one_minus_one(s: &str) -> &str {
    let n = sonar::utf16_length(s);
    if n <= 1 {
        return "";
    }
    &s[sonar::utf16_index_to_byte_offset(s, 1)..sonar::utf16_index_to_byte_offset(s, n - 1)]
}

fn build_message() -> RuleMessage {
    RuleMessage {
        id: "safeDirectory".into(),
        description: "Make sure publicly writable directories are used safely here.".into(),
        help: String::new(),
    }
}

#[derive(Default)]
pub struct PubliclyWritableDirectories;

impl Rule for PubliclyWritableDirectories {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(
            listener,
            Listener::Enter(
                Kind::StringLiteral
                    | Kind::NumericLiteral
                    | Kind::BigIntLiteral
                    | Kind::RegularExpressionLiteral
                    | Kind::TrueKeyword
                    | Kind::FalseKeyword
                    | Kind::NullKeyword
                    | Kind::PropertyAccessExpression
                    | Kind::ElementAccessExpression
            )
        )
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        match listener {
            Listener::Enter(
                Kind::StringLiteral
                | Kind::NumericLiteral
                | Kind::BigIntLiteral
                | Kind::RegularExpressionLiteral
                | Kind::TrueKeyword
                | Kind::FalseKeyword
                | Kind::NullKeyword,
            ) => check_literal(node, ctx),
            Listener::Enter(Kind::PropertyAccessExpression | Kind::ElementAccessExpression) => {
                check_member_expression(node, ctx);
            }
            _ => {}
        }
    }
}

fn check_literal(node: P<Node>, ctx: &mut RuleContext<'_>) {
    let r = trim_node_range(ctx.source_file, node);
    let value = js_slice_one_minus_one(&ctx.source_file.text()[r.pos as usize..r.end as usize]);
    if value.is_empty() {
        return;
    }
    let lower = value.to_ascii_lowercase();
    let matched = windows_directories_pattern().is_match(&lower)
        || UNIX_DIRECTORIES.iter().any(|dir| lower.starts_with(dir));
    if matched {
        ctx.report_node(node, build_message());
    }
}

fn check_member_expression(node: P<Node>, ctx: &mut RuleContext<'_>) {
    let (Some(object), Some(property)) =
        (sonar::member_object(node), sonar::member_property(node))
    else {
        return;
    };
    if !sonar::is_identifier(Some(property), &[])
        || !is_sensitive_env_variable(property.text())
        || !sonar::is_member_expression(object)
        || sonar::has_chain_expression_parent(object)
    {
        return;
    }
    if sonar::is_identifier(sonar::member_property(object), &["env"])
        && sonar::is_identifier(sonar::member_object(object), &["process"])
    {
        ctx.report_node(node, build_message());
    }
}
