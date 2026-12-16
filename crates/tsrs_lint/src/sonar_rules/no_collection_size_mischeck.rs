//! Port of `SonarJS` rule `no-collection-size-mischeck` (S3981) from
//! `internal/rules/no_collection_size_mischeck`.

use tsrs_ast::{Kind, Node};
use tsrs_core::{P, jsnum};

use crate::protocol::{RuleMessage, Suggestion};
use crate::rule::{Listener, Rule, RuleContext, replace_node};
use crate::sonar_rules::shared as sonar;

const COLLECTION_LIKE: &[&str] = &["Array", "Map", "Set", "WeakMap", "WeakSet"];
const COLLECTION_SIZE_LIKE: &[&str] = &["length", "size"];

fn build_fix_collection_size_check_message(property_name: &str, object_name: &str) -> RuleMessage {
    RuleMessage {
        id: "fixCollectionSizeCheck".into(),
        description: format!(
            r#"Fix this expression; {property_name} of "{object_name}" is always greater or equal to zero."#
        ),
        help: String::new(),
    }
}

fn build_suggest_fixed_size_check_message(operator: &str, operation: &str) -> RuleMessage {
    RuleMessage {
        id: "suggestFixedSizeCheck".into(),
        description: format!(r#"Use "{operator}" for {operation} check"#),
        help: String::new(),
    }
}

fn is_zero_literal(node: P<Node>) -> bool {
    node.kind() == Kind::NumericLiteral && jsnum::from_string(node.text()).0 == 0.0
}

fn is_collection(ctx: &mut RuleContext<'_>, node: P<Node>) -> bool {
    let tp = sonar::get_type_from_tree_node(ctx, node);
    tp.symbol().is_some_and(|s| COLLECTION_LIKE.contains(&s.name()))
}

#[derive(Default)]
pub struct NoCollectionSizeMischeck;

impl Rule for NoCollectionSizeMischeck {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(listener, Listener::Enter(Kind::BinaryExpression))
    }

    fn visit(&mut self, _listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        let is_type_checker_available = sonar::is_required_parser_services(ctx);
        let binary = node.as_binary_expression();
        let operator_token = binary.operator_token;
        let operator_kind = operator_token.kind();
        if !matches!(operator_kind, Kind::LessThanToken | Kind::GreaterThanEqualsToken) {
            return;
        }
        let lhs = sonar::unparen(binary.left);
        let rhs = sonar::unparen(binary.right());
        if !is_zero_literal(rhs)
            || !sonar::is_member_expression(lhs)
            || sonar::has_chain_expression_parent(lhs)
        {
            return;
        }
        let (Some(object), Some(property)) =
            (sonar::member_object(lhs), sonar::member_property(lhs))
        else {
            return;
        };
        if sonar::is_identifier(Some(property), &[])
            && COLLECTION_SIZE_LIKE.contains(&property.text())
            && (!is_type_checker_available || is_collection(ctx, object))
        {
            let property_name = property.text();
            let file = ctx.source_file;
            let object_name =
                tsrs_scanner::get_source_text_of_node_from_source_file(file, object, false);
            let msg = build_fix_collection_size_check_message(property_name, &object_name);
            let fixed_operator = if operator_kind == Kind::LessThanToken { "==" } else { ">" };
            ctx.report_node_with_suggestions(node, msg, || {
                vec![Suggestion {
                    message: build_suggest_fixed_size_check_message(fixed_operator, property_name),
                    fixes: vec![replace_node(file, operator_token, fixed_operator.to_owned())],
                }]
            });
        }
    }
}
