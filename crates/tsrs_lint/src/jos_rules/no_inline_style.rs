//! Port of `J-Floor/tsgolint`'s `internal/rules/no_inline_style/no_inline_style.go`.
//!
//! Port of J-OS-oxlint's inline-style selectors (`JSXAttribute[name.name='style']`). A `style`
//! may only be an object literal, or a choice between one and `undefined`, whose keys are `--*`
//! custom properties.

use tsrs_ast::{Kind, Node, SourceFile};
use tsrs_core::P;

use super::shared::estree_shape;
use crate::protocol::{Range, RuleMessage};
use crate::rule::{Listener, Rule, RuleContext, trim_node_range};

const MESSAGE: &str = "Style in the .module.scss file. An inline style may only be an object literal of `--*` custom properties that the SCSS reads (a data-* attribute or a class covers everything else).";
const CUSTOM_PROPERTY_PREFIX: &str = "--";

enum FindingTarget {
    Node(P<Node>),
    Range(Range),
}

struct Finding {
    pos: u32,
    target: FindingTarget,
}

#[derive(Default)]
pub struct NoInlineStyle {
    found: Vec<Finding>,
}

impl NoInlineStyle {
    fn report_node(&mut self, file: P<SourceFile>, node: P<Node>) {
        self.found.push(Finding {
            pos: trim_node_range(file, node).pos,
            target: FindingTarget::Node(node),
        });
    }

    fn report_range(&mut self, range: Range) {
        self.found.push(Finding { pos: range.pos, target: FindingTarget::Range(range) });
    }

    fn check_style_attribute(&mut self, attribute: P<Node>, file: P<SourceFile>) {
        if !is_style_attribute(attribute) {
            return;
        }
        let Some(initializer) = attribute.as_jsx_attribute().initializer else {
            return;
        };
        if initializer.kind() == Kind::StringLiteral {
            self.report_node(file, attribute);
            return;
        }
        if initializer.kind() != Kind::JsxExpression {
            return;
        }
        let Some(expression) = initializer.as_jsx_expression().expression else {
            // `style={}`: an empty expression, reported where the `{` is.
            let start = trim_node_range(file, initializer).pos + 1;
            self.report_range(Range { pos: start, end: start });
            return;
        };
        let value = estree_shape::unparen(expression);
        if value.kind() == Kind::ObjectLiteralExpression {
            return;
        }
        if value.kind() == Kind::ConditionalExpression {
            let conditional = value.as_conditional_expression();
            self.report_bad_branch(file, conditional.when_true);
            self.report_bad_branch(file, conditional.when_false);
        } else if estree_shape::is_logical(value) {
            self.report_bad_branch(file, value.as_binary_expression().right());
        } else {
            self.report_node(file, value);
        }
    }

    fn report_bad_branch(&mut self, file: P<SourceFile>, branch: P<Node>) {
        let value = estree_shape::unparen(branch);
        if is_non_object_branch(value) {
            self.report_node(file, value);
        }
    }
}

impl Rule for NoInlineStyle {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(
            listener,
            Listener::Enter(
                Kind::JsxAttribute
                    | Kind::PropertyAssignment
                    | Kind::ShorthandPropertyAssignment
                    | Kind::MethodDeclaration
                    | Kind::GetAccessor
                    | Kind::SetAccessor
                    | Kind::EndOfFile
            )
        )
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, context: &mut RuleContext<'_>) {
        match listener {
            Listener::Enter(Kind::JsxAttribute) => {
                self.check_style_attribute(node, context.source_file);
            }
            Listener::Enter(
                Kind::PropertyAssignment
                | Kind::ShorthandPropertyAssignment
                | Kind::MethodDeclaration
                | Kind::GetAccessor
                | Kind::SetAccessor,
            ) => {
                if is_in_style_attribute(node) && is_bad_key(node) {
                    self.report_node(context.source_file, node);
                }
            }
            Listener::Enter(Kind::EndOfFile) => {
                self.found.sort_by_key(|f| f.pos);
                for finding in self.found.drain(..) {
                    let msg = RuleMessage {
                        id: "inlineStyle".into(),
                        description: MESSAGE.into(),
                        help: String::new(),
                    };
                    match finding.target {
                        FindingTarget::Range(range) => context.report_range(range, msg),
                        FindingTarget::Node(target) => context.report_node(target, msg),
                    }
                }
            }
            _ => {}
        }
    }
}

fn is_style_attribute(attribute: P<Node>) -> bool {
    let name = attribute.as_jsx_attribute().name();
    name.kind() == Kind::Identifier && name.text() == "style"
}

fn is_non_object_branch(value: P<Node>) -> bool {
    match value.kind() {
        Kind::Identifier => value.text() != "undefined",
        Kind::PropertyAccessExpression | Kind::ElementAccessExpression => {
            !estree_shape::is_optional_chain_link(value)
        }
        Kind::CallExpression => {
            !estree_shape::is_optional_chain_link(value)
                && value.as_call_expression().expression.kind() != Kind::ImportKeyword
        }
        Kind::StringLiteral
        | Kind::NumericLiteral
        | Kind::BigIntLiteral
        | Kind::RegularExpressionLiteral
        | Kind::NullKeyword
        | Kind::TrueKeyword
        | Kind::FalseKeyword
        | Kind::NoSubstitutionTemplateLiteral
        | Kind::TemplateExpression => true,
        _ => false,
    }
}

fn is_in_style_attribute(node: P<Node>) -> bool {
    let Some(object) = node.parent() else {
        return false;
    };
    if object.kind() != Kind::ObjectLiteralExpression {
        return false;
    }
    let mut ancestor = object.parent();
    while let Some(curr) = ancestor {
        if curr.kind() == Kind::JsxAttribute && is_style_attribute(curr) {
            return true;
        }
        ancestor = curr.parent();
    }
    false
}

fn is_bad_key(property: P<Node>) -> bool {
    let Some(name) = property.name() else {
        return false;
    };
    match name.kind() {
        Kind::ComputedPropertyName => {
            let key = estree_shape::unparen(name.as_computed_property_name().expression);
            if key.kind() == Kind::TemplateExpression {
                return !key
                    .as_template_expression()
                    .head
                    .as_template_head()
                    .raw_text()
                    .starts_with(CUSTOM_PROPERTY_PREFIX);
            }
            if key.kind() == Kind::NoSubstitutionTemplateLiteral {
                return !key.raw_text().starts_with(CUSTOM_PROPERTY_PREFIX);
            }
            true
        }
        Kind::Identifier | Kind::NumericLiteral | Kind::BigIntLiteral => true,
        Kind::StringLiteral => !name.text().starts_with(CUSTOM_PROPERTY_PREFIX),
        _ => false,
    }
}
