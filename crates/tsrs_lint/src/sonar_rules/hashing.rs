//! Port of `SonarJS` rule `hashing` (S4790) from `internal/rules/hashing`.

use tsrs_ast::{Kind, Node};
use tsrs_core::{P, jsnum};

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};
use crate::sonar_rules::shared as sonar;
use crate::sonar_rules::shared::VariableId;

const CRYPTO_UNSECURE_HASH_ALGORITHMS: &[&str] = &[
    "md2",
    "md4",
    "md5",
    "md6",
    "haval128",
    "hmacmd5",
    "dsa",
    "ripemd",
    "ripemd128",
    "ripemd160",
    "hmacripemd160",
    "sha1",
];

const SUBTLE_UNSECURE_HASH_ALGORITHMS: &[&str] = &["sha-1"];

const TRUNCATION_METHODS: &[&str] = &["slice", "substring"];

fn build_message() -> RuleMessage {
    RuleMessage {
        id: "message".into(),
        description: "Make sure this weak hash algorithm is not used in a sensitive context here."
            .into(),
        help: String::new(),
    }
}

/// `ESTree` parent, returning `None` when `node` ends an optional chain (whose `ESTree` parent
/// is a `ChainExpression`).
fn node_parent(node: P<Node>) -> Option<P<Node>> {
    if sonar::has_chain_expression_parent(sonar::unparen(node)) {
        return None;
    }
    sonar::estree_parent(node)
}

#[derive(Default)]
pub struct Hashing;

impl Rule for Hashing {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(listener, Listener::Enter(Kind::CallExpression))
    }

    fn visit(&mut self, _listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        if node.expression().is_some_and(|e| e.kind() == Kind::ImportKeyword)
            || node.arguments().is_empty()
        {
            return;
        }
        let Some(fqn) = sonar::get_fully_qualified_name(ctx, node) else {
            return;
        };
        let Some(callee) = sonar::callee(node) else {
            return;
        };
        let first_arg = node.arguments()[0];
        if fqn == "crypto.createHash" && !is_digest_truncated(ctx, node) {
            check_unsecure_algorithm(ctx, callee, first_arg, CRYPTO_UNSECURE_HASH_ALGORITHMS);
        }
        if fqn == "crypto.subtle.digest" && !is_subtle_digest_truncated(ctx, node) {
            check_unsecure_algorithm(ctx, callee, first_arg, SUBTLE_UNSECURE_HASH_ALGORITHMS);
        }
    }
}

fn check_unsecure_algorithm(
    ctx: &mut RuleContext<'_>,
    method: P<Node>,
    hash: P<Node>,
    unsecure_algorithms: &[&str],
) {
    let hash_algorithm = sonar::get_unique_write_usage_or_node(ctx, hash, false);
    if sonar::is_string_literal(hash_algorithm) {
        let lowered = hash_algorithm.text().to_lowercase();
        if unsecure_algorithms.contains(&lowered.as_str()) {
            ctx.report_node(method, build_message());
        }
    }
}

/// A truncated digest cannot serve password storage, signing, or integrity checks - those all need
/// the full output - so the use is non-cryptographic (short identifier, cache key, `ETag`).
fn is_digest_truncated(ctx: &mut RuleContext<'_>, create_hash_call: P<Node>) -> bool {
    let mut node = create_hash_call;
    let mut digest_call: Option<P<Node>> = None;

    while let Some(parent) = node_parent(node) {
        if !sonar::is_member_expression(parent) || sonar::member_object(parent) != Some(node) {
            break;
        }
        let Some(grand_parent) = node_parent(parent) else {
            break;
        };
        if grand_parent.kind() != Kind::CallExpression
            || sonar::callee(grand_parent) != Some(parent)
        {
            break;
        }
        let method_name = sonar::member_property(parent)
            .filter(|&prop| sonar::is_identifier(Some(prop), &[]))
            .map_or("", |prop| prop.text());
        if digest_call.is_some() && is_truncation_call(ctx, grand_parent) {
            return true;
        }
        if method_name == "digest" {
            digest_call = Some(grand_parent);
        }
        node = grand_parent;
    }

    digest_call.is_some_and(|dc| is_bound_to_truncated_reference(ctx, dc))
}

/// Only suppress when every read of the bound digest is truncated - otherwise a mixed-use binding
/// (one full + one sliced) would silently silence the sensitive use.
fn is_bound_to_truncated_reference(ctx: &mut RuleContext<'_>, init_node: P<Node>) -> bool {
    let Some(declarator) = node_parent(init_node) else {
        return false;
    };
    if declarator.kind() != Kind::VariableDeclaration || sonar::init(declarator) != Some(init_node)
    {
        return false;
    }
    let Some(id) = declarator.name() else {
        return false;
    };
    if !sonar::is_identifier(Some(id), &[]) {
        return false;
    }
    let Some(var_id) = sonar::get_variable_from_name(ctx, id.text(), id) else {
        return false;
    };
    has_only_truncated_reads(ctx, var_id)
}

fn has_only_truncated_reads(ctx: &mut RuleContext<'_>, var_id: VariableId) -> bool {
    let read_identifiers: Vec<P<Node>> = {
        let sm_rc = sonar::get_scope_manager(ctx);
        let sm = sm_rc.borrow();
        sm.var(var_id)
            .references
            .iter()
            .filter_map(|&ref_id| {
                let r = sm.reference(ref_id);
                r.is_read().then_some(r.identifier)
            })
            .collect()
    };
    if read_identifiers.is_empty() {
        return false;
    }
    read_identifiers.into_iter().all(|ident| is_identifier_truncated(ctx, ident))
}

/// `crypto.subtle.digest(...)` returns `Promise<ArrayBuffer>`. Truncation can happen via `.then`
/// callback, after `await` on a binding, or immediately on the awaited value.
fn is_subtle_digest_truncated(ctx: &mut RuleContext<'_>, digest_call: P<Node>) -> bool {
    if is_promise_then_truncated(ctx, digest_call) {
        return true;
    }
    let value_node = node_parent(digest_call)
        .filter(|p| p.kind() == Kind::AwaitExpression)
        .unwrap_or(digest_call);
    is_identifier_truncated(ctx, value_node) || is_bound_to_truncated_reference(ctx, value_node)
}

fn is_promise_then_truncated(ctx: &mut RuleContext<'_>, digest_call: P<Node>) -> bool {
    let Some(member) = node_parent(digest_call) else {
        return false;
    };
    if !sonar::is_member_expression(member)
        || sonar::member_object(member) != Some(digest_call)
        || !sonar::is_identifier(sonar::member_property(member), &["then"])
    {
        return false;
    }
    let Some(then_call) = node_parent(member) else {
        return false;
    };
    if then_call.kind() != Kind::CallExpression || sonar::callee(then_call) != Some(member) {
        return false;
    }
    let Some(&first_arg) = then_call.arguments().first() else {
        return false;
    };
    let callback = sonar::unparen(first_arg);
    if !matches!(callback.kind(), Kind::ArrowFunction | Kind::FunctionExpression) {
        return false;
    }
    let Some(&first_param) = callback.parameters().first() else {
        return false;
    };
    // ESTree: params[0] must be a plain Identifier (not AssignmentPattern / RestElement / pattern)
    let param_decl = first_param.as_parameter_declaration();
    if param_decl.dot_dot_dot_token().is_some() || param_decl.initializer().is_some() {
        return false;
    }
    let Some(param) = first_param.name() else {
        return false;
    };
    if !sonar::is_identifier(Some(param), &[]) {
        return false;
    }
    let Some(var_id) = sonar::get_variable_from_name(ctx, param.text(), param) else {
        return false;
    };
    has_only_truncated_reads(ctx, var_id)
}

fn is_identifier_truncated(ctx: &mut RuleContext<'_>, identifier: P<Node>) -> bool {
    let Some(parent) = node_parent(identifier) else {
        return false;
    };
    if !sonar::is_member_expression(parent) || sonar::member_object(parent) != Some(identifier) {
        return false;
    }
    let Some(grand_parent) = node_parent(parent) else {
        return false;
    };
    grand_parent.kind() == Kind::CallExpression
        && sonar::callee(grand_parent) == Some(parent)
        && is_truncation_call(ctx, grand_parent)
}

#[derive(Clone, Copy, Debug)]
enum StaticValue {
    Unknown,
    Undefined,
    Number(f64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SubstringKind {
    Zero,
    Length,
    Other,
}

fn is_truncation_call(ctx: &mut RuleContext<'_>, call: P<Node>) -> bool {
    let Some(callee) = sonar::callee(call) else {
        return false;
    };
    if !sonar::is_member_expression(callee) || sonar::has_chain_expression_parent(callee) {
        return false;
    }
    let Some(prop) = sonar::member_property(callee) else {
        return false;
    };
    if !sonar::is_identifier(Some(prop), &[]) {
        return false;
    }
    let method = prop.text();
    if !TRUNCATION_METHODS.contains(&method) {
        return false;
    }
    !is_obviously_full_output(ctx, method, call.arguments())
}

fn is_obviously_full_output(ctx: &mut RuleContext<'_>, method: &str, args: &[P<Node>]) -> bool {
    if args.is_empty() {
        return true;
    }
    if method == "slice" {
        return is_slice_full_output(ctx, args);
    }
    is_substring_full_output(ctx, args)
}

fn is_slice_full_output(ctx: &mut RuleContext<'_>, args: &[P<Node>]) -> bool {
    if !is_slice_no_op_start(resolve_static_value(ctx, args[0])) {
        return false;
    }
    args.len() == 1 || is_slice_full_output_end(resolve_static_value(ctx, args[1]))
}

fn is_substring_full_output(ctx: &mut RuleContext<'_>, args: &[P<Node>]) -> bool {
    let start_kind = get_substring_start_kind(resolve_static_value(ctx, args[0]));
    if args.len() == 1 {
        return start_kind == SubstringKind::Zero;
    }
    let end_kind = get_substring_end_kind(resolve_static_value(ctx, args[1]));
    (start_kind == SubstringKind::Zero && end_kind == SubstringKind::Length)
        || (start_kind == SubstringKind::Length && end_kind == SubstringKind::Zero)
}

fn is_slice_no_op_start(value: StaticValue) -> bool {
    match value {
        StaticValue::Undefined => true,
        StaticValue::Number(n) => n == 0.0 || n.is_nan(),
        StaticValue::Unknown => false,
    }
}

fn is_slice_full_output_end(value: StaticValue) -> bool {
    match value {
        StaticValue::Undefined => true,
        StaticValue::Number(n) => n.is_infinite() && n.is_sign_positive(),
        StaticValue::Unknown => false,
    }
}

fn get_substring_start_kind(value: StaticValue) -> SubstringKind {
    match value {
        StaticValue::Undefined => SubstringKind::Zero,
        StaticValue::Number(n) if n.is_infinite() && n.is_sign_positive() => SubstringKind::Length,
        StaticValue::Number(n) if n <= 0.0 || n.is_nan() => SubstringKind::Zero,
        StaticValue::Number(_) | StaticValue::Unknown => SubstringKind::Other,
    }
}

fn get_substring_end_kind(value: StaticValue) -> SubstringKind {
    match value {
        StaticValue::Undefined => SubstringKind::Length,
        StaticValue::Number(n) if n.is_infinite() && n.is_sign_positive() => SubstringKind::Length,
        StaticValue::Number(n) if n <= 0.0 || n.is_nan() => SubstringKind::Zero,
        StaticValue::Number(_) | StaticValue::Unknown => SubstringKind::Other,
    }
}

fn resolve_static_value(ctx: &mut RuleContext<'_>, node: P<Node>) -> StaticValue {
    if node.kind() == Kind::SpreadElement {
        return StaticValue::Unknown;
    }
    get_static_value(sonar::get_unique_write_usage_or_node(ctx, node, true))
}

fn get_static_value(node: P<Node>) -> StaticValue {
    if sonar::is_literal(node) {
        return coerce_literal_value(node);
    }
    if node.kind() == Kind::Identifier {
        return get_identifier_static_value(node);
    }
    if node.kind() == Kind::PrefixUnaryExpression {
        let operator = node.as_prefix_unary_expression().operator;
        if matches!(operator, Kind::PlusToken | Kind::MinusToken) {
            return get_unary_static_value(node);
        }
    }
    StaticValue::Unknown
}

fn get_identifier_static_value(node: P<Node>) -> StaticValue {
    match node.text() {
        "undefined" => StaticValue::Undefined,
        "Infinity" => StaticValue::Number(f64::INFINITY),
        "NaN" => StaticValue::Number(f64::NAN),
        _ => StaticValue::Unknown,
    }
}

fn get_unary_static_value(node: P<Node>) -> StaticValue {
    let unary = node.as_prefix_unary_expression();
    let value = get_static_value(sonar::unparen(unary.operand));
    match value {
        StaticValue::Unknown => StaticValue::Unknown,
        StaticValue::Undefined => StaticValue::Number(f64::NAN),
        StaticValue::Number(n) => {
            if unary.operator == Kind::PlusToken {
                StaticValue::Number(n)
            } else {
                StaticValue::Number(-n)
            }
        }
    }
}

fn coerce_literal_value(node: P<Node>) -> StaticValue {
    match node.kind() {
        Kind::NumericLiteral | Kind::StringLiteral => {
            StaticValue::Number(jsnum::from_string(node.text()).0)
        }
        Kind::BigIntLiteral => {
            StaticValue::Number(jsnum::from_string(node.text().trim_end_matches('n')).0)
        }
        Kind::TrueKeyword => StaticValue::Number(1.0),
        Kind::FalseKeyword | Kind::NullKeyword => StaticValue::Number(0.0),
        _ => StaticValue::Unknown,
    }
}
