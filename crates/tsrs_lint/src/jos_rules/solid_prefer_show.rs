//! Port of `J-Floor/tsgolint`'s `internal/rules/solid_prefer_show/solid_prefer_show.go`.
//!
//! Enforce using Solid's `<Show />` component for conditionally showing content.
//! Solid's compiler covers this case, so it's a stylistic rule only.

use tsrs_ast::{Kind, Node, SourceFile};
use tsrs_core::P;

use super::shared::solid_shared;
use crate::protocol::{Fix, Range, RuleMessage};
use crate::rule::{Listener, Rule, RuleContext};

const PREFER_SHOW_AND_MESSAGE: &str =
    "Use Solid's `<Show />` component for conditionally showing content.";
const PREFER_SHOW_TERNARY_MESSAGE: &str =
    "Use Solid's `<Show />` component for conditionally showing content with a fallback.";

#[derive(Default)]
pub struct SolidPreferShow;

impl Rule for SolidPreferShow {
    fn listens_to(&self, listener: Listener) -> bool {
        listener == Listener::Enter(Kind::JsxExpression)
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, context: &mut RuleContext<'_>) {
        if listener != Listener::Enter(Kind::JsxExpression) {
            return;
        }
        if !node.parent().is_some_and(solid_shared::is_jsx_element) {
            return;
        }
        let Some(raw_expression) = node.as_jsx_expression().expression else {
            return;
        };
        let expression = solid_shared::unparen(raw_expression);
        if is_logical(expression) {
            logical_handler(context, expression);
        } else if expression.kind() == Kind::ConditionalExpression {
            conditional_handler(context, expression);
        } else if expression.kind() == Kind::ArrowFunction
            && let Some(raw_body) = expression.body()
        {
            let body = solid_shared::unparen(raw_body);
            if is_logical(body) {
                logical_handler(context, body);
            } else if body.kind() == Kind::ConditionalExpression {
                conditional_handler(context, body);
            }
        }
    }
}

/// Leaves JSX as it is and wraps any other expression in braces.
fn put_into_jsx(file: P<SourceFile>, node: P<Node>) -> String {
    let text = solid_shared::text(file, node);
    if solid_shared::is_jsx_element(node) { text.to_owned() } else { format!("{{{text}}}") }
}

/// The JSX container when the expression fills it, and the expression otherwise.
fn replacement_target(file: P<SourceFile>, node: P<Node>) -> Range {
    if let Some(parent) = solid_shared::es_parent(node)
        && parent.kind() == Kind::JsxExpression
        && solid_shared::es_parent(parent).is_some_and(solid_shared::is_jsx_element)
    {
        return solid_shared::range(file, parent);
    }
    solid_shared::range(file, node)
}

fn logical_handler(context: &mut RuleContext<'_>, node: P<Node>) {
    let binary = node.as_binary_expression();
    if binary.operator_token.kind() != Kind::AmpersandAmpersandToken {
        return;
    }
    let right = solid_shared::unparen(binary.right());
    if !is_expensive(right) {
        return;
    }
    let file = context.source_file;
    context.report_node_with_fixes(
        node,
        RuleMessage {
            id: "preferShowAnd".into(),
            description: PREFER_SHOW_AND_MESSAGE.into(),
            help: String::new(),
        },
        || {
            let replacement = format!(
                "<Show when={{{}}}>{}</Show>",
                solid_shared::text(file, solid_shared::unparen(binary.left)),
                put_into_jsx(file, right)
            );
            vec![Fix { range: replacement_target(file, node), text: replacement }]
        },
    );
}

fn conditional_handler(context: &mut RuleContext<'_>, node: P<Node>) {
    let conditional = node.as_conditional_expression();
    let consequent = solid_shared::unparen(conditional.when_true);
    let alternate = solid_shared::unparen(conditional.when_false);
    if !is_expensive(consequent) && !is_expensive(alternate) {
        return;
    }
    let file = context.source_file;
    context.report_node_with_fixes(
        node,
        RuleMessage {
            id: "preferShowTernary".into(),
            description: PREFER_SHOW_TERNARY_MESSAGE.into(),
            help: String::new(),
        },
        || {
            let replacement = format!(
                "<Show when={{{}}} fallback={{{}}}>{}</Show>",
                solid_shared::text(file, solid_shared::unparen(conditional.condition)),
                solid_shared::text(file, alternate),
                put_into_jsx(file, consequent)
            );
            vec![Fix { range: replacement_target(file, node), text: replacement }]
        },
    );
}

/// Matches `ESTree`'s `LogicalExpression`: `&&`, `||` and `??`.
fn is_logical(node: P<Node>) -> bool {
    node.kind() == Kind::BinaryExpression
        && matches!(
            node.as_binary_expression().operator_token.kind(),
            Kind::AmpersandAmpersandToken | Kind::BarBarToken | Kind::QuestionQuestionToken
        )
}

/// Matches `EXPENSIVE_TYPES`: JSX elements, fragments and identifiers.
fn is_expensive(node: P<Node>) -> bool {
    solid_shared::is_jsx_element(node) || node.kind() == Kind::Identifier
}
