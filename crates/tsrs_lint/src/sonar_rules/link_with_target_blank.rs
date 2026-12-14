//! Port of `SonarJS` rule `link-with-target-blank` (S5148) from
//! `internal/rules/link_with_target_blank`.

use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};
use crate::sonar_rules::shared as sonar;

const REQUIRED_OPTION: &str = "noopener";
const REQUIRED_OPTION_INDEX: usize = 2;
const URL_INDEX: usize = 0;

fn build_missing_noopener_message() -> RuleMessage {
    RuleMessage {
        id: "missingNoopener".into(),
        description: r#"Make sure not using "noopener" is safe here."#.into(),
        help: String::new(),
    }
}

#[derive(Default)]
pub struct LinkWithTargetBlank;

impl Rule for LinkWithTargetBlank {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(listener, Listener::Enter(Kind::CallExpression))
    }

    fn visit(&mut self, _listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        if node.expression().is_some_and(|e| e.kind() == Kind::ImportKeyword) {
            return;
        }
        if !sonar::is_method_call(node) {
            return;
        }
        let Some(callee) = sonar::callee(node) else {
            return;
        };
        let (Some(object), Some(property)) =
            (sonar::member_object(callee), sonar::member_property(callee))
        else {
            return;
        };

        let is_window_open = sonar::is_identifier(Some(property), &["open"])
            && (sonar::is_identifier(Some(object), &["window"]) || is_this_window(object));

        if !is_window_open {
            return;
        }

        let args = node.arguments();
        let has_http_url = args.get(URL_INDEX).is_some_and(|&arg| is_http_url(ctx, arg));
        if !has_http_url {
            return;
        }

        if args
            .get(REQUIRED_OPTION_INDEX)
            .is_none_or(|&arg| !has_required_option(ctx, arg))
        {
            ctx.report_node(property, build_missing_noopener_message());
        }
    }
}

fn is_this_window(node: P<Node>) -> bool {
    sonar::is_member_expression(node)
        && sonar::member_object(node).is_some_and(|obj| obj.kind() == Kind::ThisKeyword)
        && sonar::is_identifier(sonar::member_property(node), &["window"])
}

fn has_required_option(ctx: &mut RuleContext<'_>, argument: P<Node>) -> bool {
    extract_string(ctx, argument).is_some_and(|s| s.contains(REQUIRED_OPTION))
}

fn is_http_url(ctx: &mut RuleContext<'_>, argument: P<Node>) -> bool {
    extract_string(ctx, argument)
        .is_some_and(|s| s.starts_with("http://") || s.starts_with("https://"))
}

fn extract_string(ctx: &mut RuleContext<'_>, node: P<Node>) -> Option<&'static str> {
    let literal = sonar::get_value_of_expression(ctx, node, &sonar::is_literal, false)?;
    sonar::is_string_literal(literal).then(|| literal.text())
}
