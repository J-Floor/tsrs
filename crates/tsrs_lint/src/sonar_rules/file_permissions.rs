//! Port of `SonarJS` rule `file-permissions` (S2612) from `internal/rules/file_permissions`.

use rustc_hash::FxHashSet;
use tsrs_ast::{Kind, Node};
use tsrs_core::{P, jsnum};

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext, trim_node_range};
use crate::sonar_rules::shared as sonar;

const CHMOD_LIKE_FUNCTIONS: &[&str] =
    &["chmod", "chmodSync", "fchmod", "fchmodSync", "lchmod", "lchmodSync"];

fn build_safe_permission_message() -> RuleMessage {
    RuleMessage {
        id: "safePermission".into(),
        description: "Make sure this permission is safe.".into(),
        help: String::new(),
    }
}

fn fs_const(name: &str) -> Option<f64> {
    match name {
        "S_IRWXU" => Some(f64::from(0o700)),
        "S_IRUSR" => Some(f64::from(0o400)),
        "S_IWUSR" => Some(f64::from(0o200)),
        "S_IXUSR" => Some(f64::from(0o100)),
        "S_IRWXG" => Some(f64::from(0o70)),
        "S_IRGRP" => Some(f64::from(0o40)),
        "S_IWGRP" => Some(f64::from(0o20)),
        "S_IXGRP" => Some(f64::from(0o10)),
        "S_IRWXO" => Some(f64::from(0o7)),
        "S_IROTH" => Some(f64::from(0o4)),
        "S_IWOTH" => Some(f64::from(0o2)),
        "S_IXOTH" => Some(f64::from(0o1)),
        _ => None,
    }
}

fn is_object_prototype_name(name: &str) -> bool {
    matches!(
        name,
        "constructor"
            | "hasOwnProperty"
            | "isPrototypeOf"
            | "propertyIsEnumerable"
            | "toLocaleString"
            | "toString"
            | "valueOf"
            | "__proto__"
            | "__defineGetter__"
            | "__defineSetter__"
            | "__lookupGetter__"
            | "__lookupSetter__"
    )
}

#[derive(Clone, Copy, Debug)]
enum ModeValue {
    Null,
    Undefined,
    Object,
    Number(f64),
}

impl ModeValue {
    fn truthy(self) -> bool {
        match self {
            Self::Object => true,
            Self::Number(v) => v != 0.0 && !v.is_nan(),
            Self::Null | Self::Undefined => false,
        }
    }

    fn number(self) -> f64 {
        match self {
            Self::Number(v) => v,
            Self::Null | Self::Undefined | Self::Object => f64::NAN,
        }
    }
}

#[derive(Default)]
pub struct FilePermissions;

impl Rule for FilePermissions {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(listener, Listener::Enter(Kind::CallExpression))
    }

    fn visit(&mut self, _listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        if node.expression().is_some_and(|e| e.kind() == Kind::ImportKeyword) {
            return;
        }
        let args = node.arguments();
        if is_chmod_like_function(node) {
            check_mode_argument(ctx, args.first().copied(), 0.0);
            check_mode_argument(ctx, args.get(1).copied(), 0.0);
        } else if sonar::get_fully_qualified_name(ctx, node).as_deref() == Some("process.umask") {
            check_mode_argument(ctx, args.first().copied(), 7.0);
        }
    }
}

fn is_chmod_like_function(node: P<Node>) -> bool {
    let Some(callee) = sonar::callee(node) else {
        return false;
    };
    if !sonar::is_member_expression(callee) || sonar::has_chain_expression_parent(callee) {
        return false;
    }
    sonar::is_identifier(sonar::member_property(callee), CHMOD_LIKE_FUNCTIONS)
}

fn mode_from_member_expression(mode_expr: P<Node>) -> ModeValue {
    let (Some(object), Some(property)) =
        (sonar::member_object(mode_expr), sonar::member_property(mode_expr))
    else {
        return ModeValue::Null;
    };
    if sonar::is_member_expression_of(object, "fs", &["constants"])
        && sonar::is_identifier(Some(property), &[])
    {
        let name = property.text();
        if let Some(v) = fs_const(name) {
            return ModeValue::Number(v);
        }
        if is_object_prototype_name(name) {
            return ModeValue::Object;
        }
        return ModeValue::Undefined;
    }
    ModeValue::Null
}

fn mode_from_expression(
    ctx: &mut RuleContext<'_>,
    expr: P<Node>,
    visited: &mut FxHashSet<P<Node>>,
) -> ModeValue {
    let expr = sonar::unparen(expr);
    if sonar::is_member_expression(expr) {
        if sonar::has_chain_expression_parent(expr) {
            return ModeValue::Null;
        }
        return mode_from_member_expression(expr);
    }
    if sonar::is_literal(expr) {
        return mode_from_literal(ctx, expr);
    }
    if expr.kind() == Kind::Identifier {
        if let Some(usage) = sonar::get_unique_write_usage(ctx, expr.text(), expr)
            && visited.insert(usage)
        {
            return mode_from_expression(ctx, usage, visited);
        }
    } else if expr.kind() == Kind::BinaryExpression {
        let binary = expr.as_binary_expression();
        if binary.operator_token.kind() == Kind::BarToken {
            let left_value = mode_from_expression(ctx, binary.left, visited);
            let right_value = mode_from_expression(ctx, binary.right(), visited);
            if left_value.truthy() && right_value.truthy() {
                return ModeValue::Number(f64::from(
                    to_int32(left_value.number()) | to_int32(right_value.number()),
                ));
            }
        }
    }
    ModeValue::Null
}

fn check_mode_argument(ctx: &mut RuleContext<'_>, node: Option<P<Node>>, modulo_test: f64) {
    let Some(node) = node.map(sonar::unparen) else {
        return;
    };
    let mut visited = FxHashSet::default();
    let mode = mode_from_expression(ctx, node, &mut visited);
    let is_nan = matches!(mode, ModeValue::Number(v) if v.is_nan());
    #[expect(clippy::float_cmp, reason = "exact JS modulo comparison matching SonarJS S2612")]
    let matches_modulo = (mode.number() % 8.0) == modulo_test;
    if !matches!(mode, ModeValue::Null) && !is_nan && !matches_modulo {
        ctx.report_node(node, build_safe_permission_message());
    }
}

fn mode_from_literal(ctx: &RuleContext<'_>, mode_expr: P<Node>) -> ModeValue {
    match mode_expr.kind() {
        Kind::StringLiteral => ModeValue::Number(parse_int_octal(mode_expr.text())),
        Kind::NumericLiteral => {
            let r = trim_node_range(ctx.source_file, mode_expr);
            let raw = &ctx.source_file.text()[r.pos as usize..r.end as usize];
            if raw.starts_with('0') && !raw.starts_with("0o") {
                return ModeValue::Number(parse_int_octal(raw));
            }
            ModeValue::Number(jsnum::from_string(mode_expr.text()).0)
        }
        _ => ModeValue::Null,
    }
}

fn is_js_whitespace(c: char) -> bool {
    matches!(
        c,
        '\t' | '\n'
            | '\u{000B}'
            | '\u{000C}'
            | '\r'
            | ' '
            | '\u{00A0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200A}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202F}'
            | '\u{205F}'
            | '\u{3000}'
            | '\u{FEFF}'
    )
}

fn parse_int_octal(s: &str) -> f64 {
    let s = s.trim_start_matches(is_js_whitespace);
    let (negative, s) = if let Some(rest) = s.strip_prefix('-') {
        (true, rest)
    } else if let Some(rest) = s.strip_prefix('+') {
        (false, rest)
    } else {
        (false, s)
    };
    let end = s.bytes().take_while(|b| (b'0'..=b'7').contains(b)).count();
    if end == 0 {
        return f64::NAN;
    }
    let digits = s[..end].trim_start_matches('0');
    let value = if digits.is_empty() {
        0.0
    } else if let Ok(v) = u128::from_str_radix(digits, 8) {
        v as f64
    } else {
        let mut acc = 0.0_f64;
        for b in digits.bytes() {
            acc = acc.mul_add(8.0, f64::from(b - b'0'));
        }
        acc
    };
    if negative { -value } else { value }
}

fn to_int32(v: f64) -> i32 {
    if v.is_nan() || v.is_infinite() {
        return 0;
    }
    let mut t = v.trunc() % 4_294_967_296.0;
    if t < 0.0 {
        t += 4_294_967_296.0;
    }
    (t as u32) as i32
}
