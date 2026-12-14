//! Port of `SonarJS` rule `no-ignored-return` (S2201) from `internal/rules/no_ignored_return`.

use tsrs_ast::{Kind, Node};
use tsrs_checker::printer_types::Flags as NodeBuilderFlags;
use tsrs_checker::{Type, TypeFlags};
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};
use crate::sonar_rules::shared as sonar;

const ARRAY_METHODS: &[&str] = &[
    "concat",
    "includes",
    "join",
    "slice",
    "indexOf",
    "lastIndexOf",
    "entries",
    "filter",
    "findIndex",
    "findLast",
    "findLastIndex",
    "keys",
    "map",
    "values",
    "find",
    "reduce",
    "reduceRight",
    "toString",
    "toLocaleString",
];

const DATE_METHODS: &[&str] = &[
    "getDate",
    "getDay",
    "getFullYear",
    "getHours",
    "getMilliseconds",
    "getMinutes",
    "getMonth",
    "getSeconds",
    "getTime",
    "getTimezoneOffset",
    "getUTCDate",
    "getUTCDay",
    "getUTCFullYear",
    "getUTCHours",
    "getUTCMilliseconds",
    "getUTCMinutes",
    "getUTCMonth",
    "getUTCSeconds",
    "getYear",
    "toDateString",
    "toISOString",
    "toJSON",
    "toGMTString",
    "toLocaleDateString",
    "toLocaleTimeString",
    "toTimeString",
    "toUTCString",
    "toString",
    "toLocaleString",
];

const MATH_METHODS: &[&str] = &[
    "abs",
    "E",
    "LN2",
    "LN10",
    "LOG2E",
    "LOG10E",
    "PI",
    "SQRT1_2",
    "SQRT2",
    "acos",
    "acosh",
    "asin",
    "asinh",
    "atan",
    "atanh",
    "atan2",
    "cbrt",
    "ceil",
    "clz32",
    "cos",
    "cosh",
    "exp",
    "expm1",
    "floor",
    "fround",
    "hypot",
    "imul",
    "log",
    "log1p",
    "log10",
    "log2",
    "max",
    "min",
    "pow",
    "random",
    "round",
    "sign",
    "sin",
    "sinh",
    "sqrt",
    "tan",
    "tanh",
    "trunc",
];

const NUMBER_METHODS: &[&str] =
    &["toExponential", "toFixed", "toPrecision", "toLocaleString", "toString"];

const REGEXP_METHODS: &[&str] = &["test", "toString"];

const STRING_METHODS: &[&str] = &[
    "charAt",
    "charCodeAt",
    "codePointAt",
    "concat",
    "includes",
    "endsWith",
    "indexOf",
    "lastIndexOf",
    "localeCompare",
    "match",
    "normalize",
    "padEnd",
    "padStart",
    "repeat",
    "replace",
    "search",
    "slice",
    "split",
    "startsWith",
    "substr",
    "substring",
    "toLocaleLowerCase",
    "toLocaleUpperCase",
    "toLowerCase",
    "toUpperCase",
    "trim",
    "length",
    "toString",
    "valueOf",
    // HTML wrapper methods
    "anchor",
    "big",
    "blink",
    "bold",
    "fixed",
    "fontcolor",
    "fontsize",
    "italics",
    "link",
    "small",
    "strike",
    "sub",
    "sup",
];

const EARLY_EXIT_ARRAY_METHODS: &[&str] = &["find", "findIndex", "findLast", "findLastIndex"];

fn build_use_for_each_message() -> RuleMessage {
    RuleMessage {
        id: "useForEach".into(),
        description:
            r#"Consider using "forEach" instead of "map" as its return value is not being used here."#
                .into(),
        help: String::new(),
    }
}

fn build_return_value_must_be_used_message(method_name: &str) -> RuleMessage {
    RuleMessage {
        id: "returnValueMustBeUsed".into(),
        description: sonar::expand_message(
            r#"The return value of "{{methodName}}" must be used."#,
            &[("methodName", method_name)],
        ),
        help: String::new(),
    }
}

#[derive(Default)]
pub struct NoIgnoredReturn;

impl Rule for NoIgnoredReturn {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(listener, Listener::Enter(Kind::CallExpression))
    }

    fn visit(&mut self, _listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        if !sonar::is_required_parser_services(ctx) {
            return;
        }
        let Some(c) = sonar::callee(node) else {
            return;
        };
        if c.kind() == Kind::ImportKeyword {
            return;
        }
        if !sonar::is_member_expression(c) || sonar::has_chain_expression_parent(c) {
            return;
        }
        if sonar::has_chain_expression_parent(node) {
            return;
        }
        let Some(parent) = sonar::estree_parent(node) else {
            return;
        };
        if parent.kind() != Kind::ExpressionStatement {
            return;
        }
        let (Some(prop), Some(obj)) = (sonar::member_property(c), sonar::member_object(c)) else {
            return;
        };
        let method_name =
            tsrs_scanner::get_source_text_of_node_from_source_file(ctx.source_file, prop, false);
        let object_type = ctx.checker.get_type_at_location(obj);
        let args = node.arguments();
        if !has_side_effect(ctx, &method_name, object_type)
            && !is_replace_with_callback(ctx, &method_name, args)
            && !is_find_with_assignment_callback(&method_name, args)
        {
            let msg = if method_name == "map" {
                build_use_for_each_message()
            } else {
                build_return_value_must_be_used_message(&method_name)
            };
            ctx.report_node(node, msg);
        }
    }
}

fn is_replace_with_callback(
    ctx: &mut RuleContext<'_>,
    method_name: &str,
    call_arguments: &[P<Node>],
) -> bool {
    if method_name == "replace" && call_arguments.len() > 1 {
        let t = sonar::get_type_from_tree_node(ctx, sonar::unparen(call_arguments[1]));
        let type_node = ctx.checker.type_to_type_node(t, None, NodeBuilderFlags::None, None);
        return type_node.is_some_and(|n| n.kind() == Kind::FunctionType);
    }
    false
}

fn is_find_with_assignment_callback(method_name: &str, call_arguments: &[P<Node>]) -> bool {
    if !EARLY_EXIT_ARRAY_METHODS.contains(&method_name) || call_arguments.is_empty() {
        return false;
    }
    let callback = sonar::unparen(call_arguments[0]);
    if !matches!(callback.kind(), Kind::ArrowFunction | Kind::FunctionExpression) {
        return false;
    }
    callback.body().is_some_and(contains_assignment)
}

fn is_function_boundary(node: P<Node>) -> bool {
    matches!(
        node.kind(),
        Kind::FunctionExpression | Kind::ArrowFunction | Kind::FunctionDeclaration
    )
}

fn contains_assignment(node: P<Node>) -> bool {
    if is_estree_assignment_expression(node) {
        return true;
    }
    if is_function_boundary(node) {
        return false;
    }
    if matches!(
        node.kind(),
        Kind::MethodDeclaration | Kind::GetAccessor | Kind::SetAccessor | Kind::Constructor
    ) {
        for child in sonar::children_of(node) {
            if (node.name() == Some(child) || child.kind() == Kind::Decorator)
                && contains_assignment(child)
            {
                return true;
            }
        }
        return false;
    }
    sonar::children_of(node).into_iter().any(contains_assignment)
}

fn is_estree_assignment_expression(node: P<Node>) -> bool {
    if !sonar::is_assignment_expression(node) {
        return false;
    }
    let Some(parent) = node.parent() else {
        return true;
    };
    if node.as_binary_expression().operator_token.kind() != Kind::EqualsToken {
        return true;
    }
    match parent.kind() {
        Kind::ArrayLiteralExpression => !sonar::is_destructuring_pattern(parent),
        Kind::PropertyAssignment => {
            !(parent.as_property_assignment().initializer.get() == node
                && parent.parent().is_some_and(sonar::is_destructuring_pattern))
        }
        _ => true,
    }
}

fn has_side_effect(ctx: &mut RuleContext<'_>, method_name: &str, object_type: P<Type>) -> bool {
    let Some(kind) = type_to_category(ctx, object_type) else {
        return true;
    };
    let methods = match kind {
        "array" => ARRAY_METHODS,
        "date" => DATE_METHODS,
        "math" => MATH_METHODS,
        "number" => NUMBER_METHODS,
        "regexp" => REGEXP_METHODS,
        "string" => STRING_METHODS,
        _ => return true,
    };
    !methods.contains(&method_name)
}

fn type_to_category(ctx: &mut RuleContext<'_>, tp: P<Type>) -> Option<&'static str> {
    if tp.flags().intersects(TypeFlags::NumberLike | TypeFlags::StringLike) {
        let base_type = ctx.checker.get_base_type_of_literal_type_exported(tp);
        let type_as_string = ctx.checker.type_to_string_exported(base_type);
        if type_as_string == "number" {
            return Some("number");
        }
        if type_as_string == "string" {
            return Some("string");
        }
    }
    if let Some(symbol) = tp.symbol() {
        return match symbol.name() {
            "Array" => Some("array"),
            "Date" => Some("date"),
            "Math" => Some("math"),
            "RegExp" => Some("regexp"),
            _ => None,
        };
    }
    None
}
