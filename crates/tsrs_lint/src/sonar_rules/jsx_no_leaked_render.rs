//! Port of `SonarJS` rule `jsx-no-leaked-render` (S6439) from `internal/rules/jsx_no_leaked_render`.

use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use crate::protocol::{Fix, Range, RuleMessage, Suggestion};
use crate::rule::{Listener, Rule, RuleContext, replace_node, trim_node_range};
use crate::sonar_rules::shared as sonar;

fn build_non_boolean_might_render_message() -> RuleMessage {
    RuleMessage {
        id: "nonBooleanMightRender".into(),
        description: "Convert the conditional to a boolean to avoid leaked value".into(),
        help: String::new(),
    }
}

fn build_suggest_conversion_message() -> RuleMessage {
    RuleMessage {
        id: "suggestConversion".into(),
        description: "Convert the conditional to a boolean".into(),
        help: String::new(),
    }
}

fn is_react_native_require(node: P<Node>) -> bool {
    let Some(c) = sonar::callee(node) else {
        return false;
    };
    if c.kind() != Kind::Identifier || c.text() != "require" {
        return false;
    }
    let args = node.arguments();
    if args.is_empty() {
        return false;
    }
    let arg = sonar::unparen(args[0]);
    arg.kind() == Kind::StringLiteral && arg.text() == "react-native"
}

fn is_react_native_import(node: P<Node>) -> bool {
    let source = node.as_import_declaration().module_specifier;
    source.kind() == Kind::StringLiteral && source.text() == "react-native"
}

#[derive(Default)]
pub struct JsxNoLeakedRender {
    uses_react_native: bool,
}

impl Rule for JsxNoLeakedRender {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(
            listener,
            Listener::Enter(
                Kind::CallExpression | Kind::ImportDeclaration | Kind::BinaryExpression
            )
        )
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        if !sonar::is_required_parser_services(ctx) {
            return;
        }
        match listener {
            Listener::Enter(Kind::CallExpression) => {
                if is_react_native_require(node) {
                    self.uses_react_native = true;
                }
            }
            Listener::Enter(Kind::ImportDeclaration) => {
                if is_react_native_import(node) {
                    self.uses_react_native = true;
                }
            }
            Listener::Enter(Kind::BinaryExpression) => {
                let binary = node.as_binary_expression();
                if binary.operator_token.kind() != Kind::AmpersandAmpersandToken {
                    return;
                }
                let Some(parent) = sonar::estree_parent(node) else {
                    return;
                };
                if parent.kind() != Kind::JsxExpression
                    || parent.as_jsx_expression().dot_dot_dot_token.is_some()
                {
                    return;
                }
                let left_side = sonar::unparen(binary.left);
                check_non_boolean(ctx, self.uses_react_native, left_side);
            }
            _ => {}
        }
    }
}

fn report(node: P<Node>, ctx: &mut RuleContext<'_>) {
    let file = ctx.source_file;
    ctx.report_node_with_suggestions(node, build_non_boolean_might_render_message(), || {
        let mut fixes = Vec::new();
        if let Some(parent) = node.parent()
            && parent.kind() == Kind::ParenthesizedExpression
        {
            let paren_range = trim_node_range(file, parent);
            fixes.push(Fix {
                range: Range { pos: paren_range.pos, end: paren_range.pos + 1 },
                text: String::new(),
            });
            fixes.push(Fix {
                range: Range { pos: paren_range.end - 1, end: paren_range.end },
                text: String::new(),
            });
        }
        let text = tsrs_scanner::get_source_text_of_node_from_source_file(file, node, false);
        fixes.push(replace_node(file, node, format!("!!({text})")));
        vec![Suggestion { message: build_suggest_conversion_message(), fixes }]
    });
}

fn is_leaking_type(ctx: &mut RuleContext<'_>, uses_react_native: bool, node: P<Node>) -> bool {
    let t = sonar::get_type_from_tree_node(ctx, node);
    if uses_react_native {
        sonar::is_string_type(t) || sonar::is_bigint_type(t) || sonar::is_number_type(t)
    } else {
        sonar::is_bigint_type(t) || sonar::is_number_type(t)
    }
}

fn check_non_boolean(ctx: &mut RuleContext<'_>, uses_react_native: bool, node: P<Node>) {
    if sonar::is_logical_expression(node) {
        let binary = node.as_binary_expression();
        check_non_boolean(ctx, uses_react_native, sonar::unparen(binary.left));
        check_non_boolean(ctx, uses_react_native, sonar::unparen(binary.right()));
    } else if is_leaking_type(ctx, uses_react_native, node) {
        report(node, ctx);
    }
}
