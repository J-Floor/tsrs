//! Port of `SonarJS` rule `array-callback-without-return` (S3796) from
//! `internal/rules/array_callback_without_return`.

use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};
use crate::sonar_rules::shared as sonar;

const METHODS_WITH_CALLBACK: &[&str] = &[
    "every",
    "filter",
    "find",
    "findLast",
    "findIndex",
    "findLastIndex",
    "map",
    "flatMap",
    "reduce",
    "reduceRight",
    "some",
    "sort",
    "toSorted",
];

fn build_message() -> RuleMessage {
    RuleMessage {
        id: "message".into(),
        description: r#"Add a "return" statement to this callback."#.into(),
        help: String::new(),
    }
}

fn has_callback_without_return(ctx: &mut RuleContext<'_>, argument: P<Node>) -> bool {
    let t = ctx.checker.get_type_at_location(argument);
    let signatures = ctx.checker.get_call_signatures(t);
    if signatures.is_empty() {
        return false;
    }
    for &sig in signatures {
        let ret = ctx.checker.get_return_type_of_signature_exported(sig);
        if ctx.checker.type_to_string_exported(ret) != "void" {
            return false;
        }
    }
    true
}

fn report_callback(ctx: &mut RuleContext<'_>, argument: P<Node>, parent: P<Node>) {
    if matches!(argument.kind(), Kind::FunctionExpression | Kind::ArrowFunction) {
        if let Some(range) =
            sonar::get_main_function_token_location(ctx.source_file, argument, Some(parent))
        {
            ctx.report_range(range, build_message());
        }
    } else {
        ctx.report_node(argument, build_message());
    }
}

fn extract_prop_name(member_expression: P<Node>) -> Option<&'static str> {
    if sonar::is_dot_notation(member_expression) || sonar::is_index_notation(member_expression) {
        return sonar::member_property(member_expression).map(|p| p.text());
    }
    None
}

#[derive(Default)]
pub struct ArrayCallbackWithoutReturn;

impl Rule for ArrayCallbackWithoutReturn {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(listener, Listener::Enter(Kind::CallExpression))
    }

    fn visit(&mut self, _listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        if !sonar::is_required_parser_services(ctx) {
            return;
        }
        if node.expression().is_some_and(|e| e.kind() == Kind::ImportKeyword) {
            return;
        }
        let Some(member_expression) = sonar::callee(node) else {
            return;
        };
        if !sonar::is_member_expression(member_expression)
            || sonar::has_chain_expression_parent(member_expression)
        {
            return;
        }
        let args = node.arguments();
        let Some(object) = sonar::member_object(member_expression) else {
            return;
        };
        let Some(prop_name) = extract_prop_name(member_expression) else {
            return;
        };
        if args.is_empty() {
            return;
        }

        if METHODS_WITH_CALLBACK.contains(&prop_name)
            && (sonar::is_array(ctx, object) || sonar::is_typed_array(ctx, object))
            && has_callback_without_return(ctx, sonar::unparen(args[0]))
        {
            report_callback(ctx, sonar::unparen(args[0]), node);
        } else if sonar::is_member_expression_of(member_expression, "Array", &["from"])
            && args.len() > 1
            && has_callback_without_return(ctx, sonar::unparen(args[1]))
        {
            report_callback(ctx, sonar::unparen(args[1]), node);
        }
    }
}
