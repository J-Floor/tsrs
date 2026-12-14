//! Port of `SonarJS` rule `no-in-misuse` (S4619) from `internal/rules/no_in_misuse`.

use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use crate::protocol::{RuleMessage, Suggestion};
use crate::rule::{Listener, Rule, RuleContext, replace_node};
use crate::sonar_rules::shared as sonar;

const PROTOTYPE_PROPERTIES: &[&str] =
    &["indexOf", "lastIndexOf", "forEach", "map", "filter", "every", "some"];

fn build_in_misuse_message() -> RuleMessage {
    RuleMessage {
        id: "inMisuse".into(),
        description: r#"Use "indexOf" or "includes" (available from ES2016) instead."#.into(),
        help: String::new(),
    }
}

fn build_suggest_index_of_message() -> RuleMessage {
    RuleMessage {
        id: "suggestIndexOf".into(),
        description: r#"Replace with "indexOf" method"#.into(),
        help: String::new(),
    }
}

fn build_suggest_includes_message() -> RuleMessage {
    RuleMessage {
        id: "suggestIncludes".into(),
        description: r#"Replace with "includes" method"#.into(),
        help: String::new(),
    }
}

fn is_prototype_property(expr: P<Node>) -> bool {
    expr.kind() == Kind::StringLiteral && PROTOTYPE_PROPERTIES.contains(&expr.text())
}

#[derive(Default)]
pub struct NoInMisuse;

impl Rule for NoInMisuse {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(listener, Listener::Enter(Kind::BinaryExpression))
    }

    fn visit(&mut self, _listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        if !sonar::is_required_parser_services(ctx) {
            return;
        }
        let binary = node.as_binary_expression();
        if binary.operator_token.kind() != Kind::InKeyword {
            return;
        }
        let left = sonar::unparen(binary.left);
        let right = sonar::unparen(binary.right());
        if sonar::is_array(ctx, right)
            && !is_prototype_property(left)
            && !sonar::is_number(ctx, left)
        {
            let file = ctx.source_file;
            let left_text =
                tsrs_scanner::get_source_text_of_node_from_source_file(file, left, false);
            let right_text =
                tsrs_scanner::get_source_text_of_node_from_source_file(file, right, false);
            ctx.report_node_with_suggestions(node, build_in_misuse_message(), || {
                vec![
                    Suggestion {
                        message: build_suggest_index_of_message(),
                        fixes: vec![replace_node(
                            file,
                            node,
                            format!("{right_text}.indexOf({left_text}) > -1"),
                        )],
                    },
                    Suggestion {
                        message: build_suggest_includes_message(),
                        fixes: vec![replace_node(
                            file,
                            node,
                            format!("{right_text}.includes({left_text})"),
                        )],
                    },
                ]
            });
        }
    }
}
