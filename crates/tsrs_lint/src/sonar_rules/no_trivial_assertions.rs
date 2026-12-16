//! Port of `SonarJS` rule `no-trivial-assertions` (S5914) from
//! `internal/rules/no_trivial_assertions`.

use std::cmp::Ordering;

use rustc_hash::FxHashSet;
use tsrs_ast::{self as ast, Kind, Node};
use tsrs_core::{P, jsnum};

use crate::protocol::{RuleMessage, Suggestion};
use crate::rule::{Listener, Rule, RuleContext, replace_node, trim_node_range};
use crate::sonar_rules::shared as sonar;
use crate::sonar_rules::shared::testing::{
    Assertion, AssertionComparison, AssertionKind, AssertionPredicate, AssertionStyle,
    extract_test_assertion,
};

const MAX_BIG_INT_BITS: usize = 1 << 20;

fn build_issue_message() -> RuleMessage {
    RuleMessage {
        id: "issue".into(),
        description: "Replace this assertion; it always succeeds.".into(),
        help: String::new(),
    }
}

fn build_fresh_identity_message(matcher: &str) -> RuleMessage {
    RuleMessage {
        id: "freshIdentity".into(),
        description: format!(
            "Use `{matcher}` instead; freshly-created values are never identical to other values."
        ),
        help: String::new(),
    }
}

fn build_fresh_predicate_message() -> RuleMessage {
    RuleMessage {
        id: "freshPredicate".into(),
        description: "Replace this assertion; the value is freshly created here, so the result is independent of the code under test.".into(),
        help: String::new(),
    }
}

fn build_suggest_deep_equality_message(matcher: &str) -> RuleMessage {
    RuleMessage {
        id: "suggestDeepEquality".into(),
        description: format!("Replace with `{matcher}`."),
        help: String::new(),
    }
}

struct DeepEqualitySuggestion {
    matcher: String,
    node: P<Node>,
    text: String,
}

struct TrivialAssertion {
    report_node: P<Node>,
    message: RuleMessage,
    suggestion: Option<DeepEqualitySuggestion>,
}

#[derive(Default)]
pub struct NoTrivialAssertions;

impl Rule for NoTrivialAssertions {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(
            listener,
            Listener::Enter(
                Kind::CallExpression
                    | Kind::PropertyAccessExpression
                    | Kind::ElementAccessExpression
            )
        )
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        match listener {
            Listener::Enter(Kind::CallExpression) => {
                if node.expression().is_some_and(|e| e.kind() == Kind::ImportKeyword) {
                    return;
                }
                check_assertion(ctx, node);
            }
            Listener::Enter(Kind::PropertyAccessExpression) => {
                if ast::is_jsx_tag_name(node) {
                    return;
                }
                check_assertion(ctx, node);
            }
            Listener::Enter(Kind::ElementAccessExpression) => {
                check_assertion(ctx, node);
            }
            _ => {}
        }
    }
}

fn check_assertion(ctx: &mut RuleContext<'_>, node: P<Node>) {
    let Some(assertion) = extract_test_assertion(ctx, node) else {
        return;
    };
    let Some(trivial) = get_trivial_assertion(ctx, assertion) else {
        return;
    };
    let Some(suggestion) = trivial.suggestion else {
        ctx.report_node(trivial.report_node, trivial.message);
        return;
    };
    let source_file = ctx.source_file;
    ctx.report_node_with_suggestions(trivial.report_node, trivial.message, move || {
        vec![Suggestion {
            message: build_suggest_deep_equality_message(&suggestion.matcher),
            fixes: vec![replace_node(source_file, suggestion.node, suggestion.text)],
        }]
    });
}

fn get_trivial_assertion(
    ctx: &mut RuleContext<'_>,
    assertion: Assertion,
) -> Option<TrivialAssertion> {
    match assertion.kind {
        AssertionKind::Predicate => resolve_predicate_assertion(ctx, assertion),
        AssertionKind::Comparison => resolve_comparison_assertion(ctx, assertion),
    }
}

fn resolve_predicate_assertion(
    ctx: &mut RuleContext<'_>,
    assertion: Assertion,
) -> Option<TrivialAssertion> {
    let predicate = assertion.predicate?;
    let actual_node = sonar::unparen(assertion.actual);
    if let Some(actual) = resolve_constant_primitive_value(ctx, actual_node, None)
        && predicate_holds(predicate, &actual) != assertion.negated
    {
        return Some(TrivialAssertion {
            report_node: actual_node,
            message: build_issue_message(),
            suggestion: None,
        });
    }
    if is_fresh_reference_expression(actual_node)
        && fresh_reference_predicate_holds(predicate) != assertion.negated
    {
        return Some(TrivialAssertion {
            report_node: actual_node,
            message: build_fresh_predicate_message(),
            suggestion: None,
        });
    }
    None
}

fn resolve_comparison_assertion(
    ctx: &mut RuleContext<'_>,
    assertion: Assertion,
) -> Option<TrivialAssertion> {
    let comparison = assertion.comparison?;
    let actual_node = sonar::unparen(assertion.actual);
    let expected_node = sonar::unparen(assertion.expected?);
    if comparison == AssertionComparison::Strict {
        if is_fresh_reference_expression(actual_node) {
            return Some(TrivialAssertion {
                report_node: actual_node,
                message: build_fresh_identity_message(get_deep_equality_matcher(
                    assertion.style,
                    assertion.negated,
                )),
                suggestion: get_fresh_identity_suggestion(ctx, assertion),
            });
        }
        if is_fresh_reference_expression(expected_node) {
            return Some(TrivialAssertion {
                report_node: expected_node,
                message: build_fresh_identity_message(get_deep_equality_matcher(
                    assertion.style,
                    assertion.negated,
                )),
                suggestion: get_fresh_identity_suggestion(ctx, assertion),
            });
        }
    }
    if matches!(comparison, AssertionComparison::Strict | AssertionComparison::Loose)
        && let Some(actual) = resolve_constant_primitive_value(ctx, actual_node, None)
        && let Some(expected) = resolve_constant_primitive_value(ctx, expected_node, None)
    {
        let equal = if comparison == AssertionComparison::Strict {
            strict_equality_holds(assertion.style, &actual, &expected)
        } else {
            loose_equals(&actual, &expected)
        };
        if equal != assertion.negated {
            return Some(TrivialAssertion {
                report_node: actual_node,
                message: build_issue_message(),
                suggestion: None,
            });
        }
    }
    None
}

fn get_deep_equality_matcher(style: AssertionStyle, negated: bool) -> &'static str {
    match style {
        AssertionStyle::JestLike | AssertionStyle::Jasmine | AssertionStyle::Playwright => {
            if negated {
                "not.toEqual"
            } else {
                "toEqual"
            }
        }
        AssertionStyle::ChaiBDD | AssertionStyle::Cypress => {
            if negated {
                "not.deep.equal"
            } else {
                "deep.equal"
            }
        }
        AssertionStyle::ChaiAssert => {
            if negated {
                "notDeepEqual"
            } else {
                "deepEqual"
            }
        }
        AssertionStyle::NodeAssert => {
            if negated {
                "notDeepStrictEqual"
            } else {
                "deepStrictEqual"
            }
        }
    }
}

fn get_fresh_identity_suggestion(
    ctx: &RuleContext<'_>,
    assertion: Assertion,
) -> Option<DeepEqualitySuggestion> {
    let matcher = get_deep_equality_matcher(assertion.style, assertion.negated);
    match assertion.style {
        AssertionStyle::JestLike | AssertionStyle::Jasmine | AssertionStyle::Playwright => {
            replace_property_identifier(assertion.report_node, "toEqual", matcher)
        }
        AssertionStyle::ChaiBDD => {
            let label = if assertion.negated { "not.eql" } else { "eql" };
            replace_property_identifier(assertion.report_node, "eql", label)
        }
        AssertionStyle::ChaiAssert => {
            let new_name = if assertion.negated { "notDeepEqual" } else { "deepEqual" };
            replace_callee_method_name(assertion.node, new_name, matcher)
        }
        AssertionStyle::NodeAssert => {
            let new_name = if assertion.negated { "notDeepStrictEqual" } else { "deepStrictEqual" };
            replace_callee_method_name(assertion.node, new_name, matcher)
        }
        AssertionStyle::Cypress => replace_cypress_predicate_string(ctx, assertion, matcher),
    }
}

fn replace_property_identifier(
    report_node: P<Node>,
    new_name: &str,
    matcher: &str,
) -> Option<DeepEqualitySuggestion> {
    if report_node.kind() != Kind::Identifier {
        return None;
    }
    Some(DeepEqualitySuggestion {
        matcher: matcher.to_owned(),
        node: report_node,
        text: new_name.to_owned(),
    })
}

fn replace_callee_method_name(
    assertion_node: P<Node>,
    new_name: &str,
    matcher: &str,
) -> Option<DeepEqualitySuggestion> {
    if assertion_node.kind() != Kind::CallExpression {
        return None;
    }
    let callee = sonar::callee(assertion_node)?;
    let prop = sonar::member_property(callee)?;
    if !sonar::is_member_expression(callee)
        || sonar::has_chain_expression_parent(callee)
        || sonar::is_computed_member(callee)
        || !sonar::is_identifier(Some(prop), &[])
    {
        return None;
    }
    Some(DeepEqualitySuggestion {
        matcher: matcher.to_owned(),
        node: prop,
        text: new_name.to_owned(),
    })
}

fn replace_cypress_predicate_string(
    ctx: &RuleContext<'_>,
    assertion: Assertion,
    matcher: &str,
) -> Option<DeepEqualitySuggestion> {
    if assertion.node.kind() != Kind::CallExpression {
        return None;
    }
    let first_arg = *assertion.node.arguments().first()?;
    let predicate_arg = sonar::unparen(first_arg);
    if predicate_arg.kind() != Kind::StringLiteral {
        return None;
    }
    let predicate_range = trim_node_range(ctx.source_file, predicate_arg);
    let start = predicate_range.pos as usize;
    let quote = ctx.source_file.text().get(start..start + 1)?;
    let new_value = if assertion.negated { "not.deep.equal" } else { "deep.equal" };
    Some(DeepEqualitySuggestion {
        matcher: matcher.to_owned(),
        node: predicate_arg,
        text: format!("{quote}{new_value}{quote}"),
    })
}

fn is_fresh_reference_expression(node: P<Node>) -> bool {
    if sonar::is_regex_literal(node) {
        return true;
    }
    match node.kind() {
        Kind::ArrayLiteralExpression => sonar::is_array_expression(node),
        Kind::ObjectLiteralExpression => !sonar::is_destructuring_pattern(node),
        Kind::FunctionExpression
        | Kind::ArrowFunction
        | Kind::ClassExpression
        | Kind::NewExpression => true,
        _ => false,
    }
}

// ---- Constant evaluation (ported from constant_evaluation.go) ----

#[derive(Clone, Debug)]
enum ConstantPrimitive {
    Undefined,
    Null,
    Boolean(bool),
    String(String),
    Number(jsnum::Number),
    BigInt(BigInt),
}

fn is_truthy(v: &ConstantPrimitive) -> bool {
    match v {
        ConstantPrimitive::Boolean(b) => *b,
        ConstantPrimitive::String(s) => !s.is_empty(),
        ConstantPrimitive::Number(n) => n.0 != 0.0 && !n.is_nan(),
        ConstantPrimitive::BigInt(bi) => !bi.is_zero(),
        ConstantPrimitive::Undefined | ConstantPrimitive::Null => false,
    }
}

fn predicate_holds(predicate: AssertionPredicate, value: &ConstantPrimitive) -> bool {
    match predicate {
        AssertionPredicate::Truthy => is_truthy(value),
        AssertionPredicate::Falsy => !is_truthy(value),
        AssertionPredicate::True => matches!(value, ConstantPrimitive::Boolean(true)),
        AssertionPredicate::False => matches!(value, ConstantPrimitive::Boolean(false)),
        AssertionPredicate::Defined => !matches!(value, ConstantPrimitive::Undefined),
        AssertionPredicate::Undefined => matches!(value, ConstantPrimitive::Undefined),
        AssertionPredicate::Null => matches!(value, ConstantPrimitive::Null),
        AssertionPredicate::Exists => {
            !matches!(value, ConstantPrimitive::Null | ConstantPrimitive::Undefined)
        }
    }
}

fn fresh_reference_predicate_holds(predicate: AssertionPredicate) -> bool {
    matches!(
        predicate,
        AssertionPredicate::Truthy | AssertionPredicate::Defined | AssertionPredicate::Exists
    )
}

fn uses_object_is_for_strict_equality(style: AssertionStyle) -> bool {
    matches!(
        style,
        AssertionStyle::JestLike | AssertionStyle::Playwright | AssertionStyle::NodeAssert
    )
}

fn strict_equality_holds(
    style: AssertionStyle,
    actual: &ConstantPrimitive,
    expected: &ConstantPrimitive,
) -> bool {
    if uses_object_is_for_strict_equality(style) {
        same_value(actual, expected)
    } else {
        strict_equals(actual, expected)
    }
}

fn strict_equals(a: &ConstantPrimitive, b: &ConstantPrimitive) -> bool {
    match (a, b) {
        (ConstantPrimitive::Undefined, ConstantPrimitive::Undefined)
        | (ConstantPrimitive::Null, ConstantPrimitive::Null) => true,
        (ConstantPrimitive::Boolean(x), ConstantPrimitive::Boolean(y)) => x == y,
        (ConstantPrimitive::String(x), ConstantPrimitive::String(y)) => x == y,
        (ConstantPrimitive::Number(x), ConstantPrimitive::Number(y)) => {
            #[expect(clippy::float_cmp, reason = "exact JS === comparison (NaN != NaN, 0 == -0)")]
            let eq = x.0 == y.0;
            eq
        }
        (ConstantPrimitive::BigInt(x), ConstantPrimitive::BigInt(y)) => x == y,
        _ => false,
    }
}

fn same_value(a: &ConstantPrimitive, b: &ConstantPrimitive) -> bool {
    if let (ConstantPrimitive::Number(x), ConstantPrimitive::Number(y)) = (a, b) {
        if x.is_nan() && y.is_nan() {
            return true;
        }
        #[expect(clippy::float_cmp, reason = "exact JS Object.is comparison including signed zero")]
        let eq = x.0 == y.0 && x.0.is_sign_negative() == y.0.is_sign_negative();
        return eq;
    }
    strict_equals(a, b)
}

fn to_number_from_primitive(v: &ConstantPrimitive) -> jsnum::Number {
    match v {
        ConstantPrimitive::Undefined => jsnum::nan(),
        ConstantPrimitive::Null => jsnum::Number(0.0),
        ConstantPrimitive::Boolean(b) => jsnum::Number(if *b { 1.0 } else { 0.0 }),
        ConstantPrimitive::String(s) => jsnum::from_string(s),
        ConstantPrimitive::Number(n) => *n,
        ConstantPrimitive::BigInt(_) => unreachable!("to_number_from_primitive called on BigInt"),
    }
}

fn is_str_white_space(ch: char) -> bool {
    matches!(
        ch as u32,
        0x000A
            | 0x000D
            | 0x2028
            | 0x2029
            | 0x0009
            | 0x000B
            | 0x000C
            | 0xFEFF
            | 0x0020
            | 0x00A0
            | 0x1680
            | 0x2000..=0x200A | 0x202F | 0x205F | 0x3000
    )
}

fn string_to_bigint(s: &str) -> Option<BigInt> {
    let s = s.trim_matches(is_str_white_space);
    if s.is_empty() {
        return Some(BigInt::zero());
    }
    let bytes = s.as_bytes();
    let (base, digits) = if bytes.len() > 2 && bytes[0] == b'0' {
        match bytes[1] {
            b'x' | b'X' => (16, &s[2..]),
            b'o' | b'O' => (8, &s[2..]),
            b'b' | b'B' => (2, &s[2..]),
            _ => (10, s),
        }
    } else {
        (10, s)
    };
    let dbytes = digits.as_bytes();
    let (negative, unsigned_digits) = if base == 10 && matches!(dbytes[0], b'+' | b'-') {
        if dbytes.len() == 1 || matches!(dbytes[1], b'+' | b'-') {
            return None;
        }
        (dbytes[0] == b'-', &digits[1..])
    } else if matches!(dbytes[0], b'+' | b'-') {
        return None;
    } else {
        (false, digits)
    };
    if unsigned_digits.contains('_') {
        return None;
    }
    BigInt::parse_unsigned_radix(unsigned_digits, base, negative)
}

enum Numeric {
    Number(jsnum::Number),
    BigInt(BigInt),
}

fn to_numeric(v: &ConstantPrimitive) -> Numeric {
    match v {
        ConstantPrimitive::BigInt(bi) => Numeric::BigInt(bi.clone()),
        _ => Numeric::Number(to_number_from_primitive(v)),
    }
}

fn to_js_string(v: &ConstantPrimitive) -> String {
    match v {
        ConstantPrimitive::Undefined => "undefined".to_owned(),
        ConstantPrimitive::Null => "null".to_owned(),
        ConstantPrimitive::Boolean(true) => "true".to_owned(),
        ConstantPrimitive::Boolean(false) => "false".to_owned(),
        ConstantPrimitive::String(s) => s.clone(),
        ConstantPrimitive::Number(n) => n.string(),
        ConstantPrimitive::BigInt(bi) => bi.to_decimal_string(),
    }
}

fn compare_utf16(a: &str, b: &str) -> Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

fn is_less_than(x: &ConstantPrimitive, y: &ConstantPrimitive) -> Option<bool> {
    if let (ConstantPrimitive::String(xs), ConstantPrimitive::String(ys)) = (x, y) {
        return Some(compare_utf16(xs, ys) == Ordering::Less);
    }
    if let (ConstantPrimitive::BigInt(xb), ConstantPrimitive::String(ys)) = (x, y) {
        let ny = string_to_bigint(ys)?;
        return Some(xb < &ny);
    }
    if let (ConstantPrimitive::String(xs), ConstantPrimitive::BigInt(yb)) = (x, y) {
        let nx = string_to_bigint(xs)?;
        return Some(&nx < yb);
    }
    match (to_numeric(x), to_numeric(y)) {
        (Numeric::Number(xn), Numeric::Number(yn)) => {
            if xn.is_nan() || yn.is_nan() {
                None
            } else {
                Some(xn.0 < yn.0)
            }
        }
        (Numeric::BigInt(xb), Numeric::BigInt(yb)) => Some(xb < yb),
        (Numeric::BigInt(xb), Numeric::Number(yn)) => {
            xb.compare_with_f64(yn.0).map(|ord| ord == Ordering::Less)
        }
        (Numeric::Number(xn), Numeric::BigInt(yb)) => {
            yb.compare_with_f64(xn.0).map(|ord| ord == Ordering::Greater)
        }
    }
}

fn loose_equals(x: &ConstantPrimitive, y: &ConstantPrimitive) -> bool {
    if std::mem::discriminant(x) == std::mem::discriminant(y) {
        return strict_equals(x, y);
    }
    let x_nullish = matches!(x, ConstantPrimitive::Null | ConstantPrimitive::Undefined);
    let y_nullish = matches!(y, ConstantPrimitive::Null | ConstantPrimitive::Undefined);
    if x_nullish || y_nullish {
        return x_nullish && y_nullish;
    }
    match (x, y) {
        (ConstantPrimitive::Number(xn), ConstantPrimitive::String(ys)) => {
            #[expect(clippy::float_cmp, reason = "exact JS == comparison after ToNumber")]
            let eq = xn.0 == jsnum::from_string(ys).0;
            eq
        }
        (ConstantPrimitive::String(xs), ConstantPrimitive::Number(yn)) => {
            #[expect(clippy::float_cmp, reason = "exact JS == comparison after ToNumber")]
            let eq = jsnum::from_string(xs).0 == yn.0;
            eq
        }
        (ConstantPrimitive::BigInt(xb), ConstantPrimitive::String(ys)) => {
            string_to_bigint(ys).is_some_and(|ny| xb == &ny)
        }
        (ConstantPrimitive::String(_), ConstantPrimitive::BigInt(_)) => loose_equals(y, x),
        (ConstantPrimitive::Boolean(_), _) => {
            loose_equals(&ConstantPrimitive::Number(to_number_from_primitive(x)), y)
        }
        (_, ConstantPrimitive::Boolean(_)) => {
            loose_equals(x, &ConstantPrimitive::Number(to_number_from_primitive(y)))
        }
        (ConstantPrimitive::BigInt(xb), ConstantPrimitive::Number(yn)) => {
            xb.compare_with_f64(yn.0) == Some(Ordering::Equal)
        }
        (ConstantPrimitive::Number(xn), ConstantPrimitive::BigInt(yb)) => {
            yb.compare_with_f64(xn.0) == Some(Ordering::Equal)
        }
        _ => false,
    }
}

fn numeric_binary(
    l: &ConstantPrimitive,
    r: &ConstantPrimitive,
    number_op: fn(jsnum::Number, jsnum::Number) -> jsnum::Number,
    big_op: Option<fn(&BigInt, &BigInt) -> Option<BigInt>>,
) -> Option<ConstantPrimitive> {
    match (to_numeric(l), to_numeric(r)) {
        (Numeric::Number(a), Numeric::Number(b)) => {
            Some(ConstantPrimitive::Number(number_op(a, b)))
        }
        (Numeric::BigInt(a), Numeric::BigInt(b)) => {
            let op = big_op?;
            op(&a, &b).map(ConstantPrimitive::BigInt)
        }
        _ => None,
    }
}

fn evaluate_binary(
    operator: Kind,
    l: ConstantPrimitive,
    r: ConstantPrimitive,
) -> Option<ConstantPrimitive> {
    match operator {
        Kind::PlusToken => {
            if matches!(l, ConstantPrimitive::String(_))
                || matches!(r, ConstantPrimitive::String(_))
            {
                return Some(ConstantPrimitive::String(format!(
                    "{}{}",
                    to_js_string(&l),
                    to_js_string(&r)
                )));
            }
            numeric_binary(&l, &r, |a, b| a + b, Some(|a, b| Some(a.big_add(b))))
        }
        Kind::MinusToken => numeric_binary(&l, &r, |a, b| a - b, Some(|a, b| Some(a.big_sub(b)))),
        Kind::AsteriskToken => {
            numeric_binary(&l, &r, |a, b| a * b, Some(|a, b| Some(a.big_mul(b))))
        }
        Kind::SlashToken => numeric_binary(&l, &r, |a, b| a / b, Some(BigInt::big_quo)),
        Kind::PercentToken => {
            numeric_binary(&l, &r, jsnum::Number::remainder, Some(BigInt::big_rem))
        }
        Kind::AsteriskAsteriskToken => {
            numeric_binary(&l, &r, jsnum::Number::exponentiate, Some(BigInt::big_pow))
        }
        Kind::EqualsEqualsEqualsToken => Some(ConstantPrimitive::Boolean(strict_equals(&l, &r))),
        Kind::ExclamationEqualsEqualsToken => {
            Some(ConstantPrimitive::Boolean(!strict_equals(&l, &r)))
        }
        Kind::EqualsEqualsToken => Some(ConstantPrimitive::Boolean(loose_equals(&l, &r))),
        Kind::ExclamationEqualsToken => Some(ConstantPrimitive::Boolean(!loose_equals(&l, &r))),
        Kind::LessThanToken => {
            Some(ConstantPrimitive::Boolean(is_less_than(&l, &r).unwrap_or(false)))
        }
        Kind::GreaterThanToken => {
            Some(ConstantPrimitive::Boolean(is_less_than(&r, &l).unwrap_or(false)))
        }
        Kind::LessThanEqualsToken => {
            Some(ConstantPrimitive::Boolean(is_less_than(&r, &l).is_some_and(|lt| !lt)))
        }
        Kind::GreaterThanEqualsToken => {
            Some(ConstantPrimitive::Boolean(is_less_than(&l, &r).is_some_and(|lt| !lt)))
        }
        Kind::LessThanLessThanToken => {
            numeric_binary(&l, &r, jsnum::Number::left_shift, Some(BigInt::big_shl))
        }
        Kind::GreaterThanGreaterThanToken => {
            numeric_binary(&l, &r, jsnum::Number::signed_right_shift, Some(BigInt::big_shr))
        }
        Kind::GreaterThanGreaterThanGreaterThanToken => {
            numeric_binary(&l, &r, jsnum::Number::unsigned_right_shift, None)
        }
        Kind::AmpersandToken => {
            numeric_binary(&l, &r, jsnum::Number::bitwise_and, Some(|a, b| Some(a.big_and(b))))
        }
        Kind::BarToken => {
            numeric_binary(&l, &r, jsnum::Number::bitwise_or, Some(|a, b| Some(a.big_or(b))))
        }
        Kind::CaretToken => {
            numeric_binary(&l, &r, jsnum::Number::bitwise_xor, Some(|a, b| Some(a.big_xor(b))))
        }
        Kind::AmpersandAmpersandToken => Some(if is_truthy(&l) { r } else { l }),
        Kind::BarBarToken => Some(if is_truthy(&l) { l } else { r }),
        Kind::QuestionQuestionToken => {
            Some(if matches!(l, ConstantPrimitive::Null | ConstantPrimitive::Undefined) {
                r
            } else {
                l
            })
        }
        _ => None,
    }
}

fn resolve_constant_primitive_value(
    ctx: &mut RuleContext<'_>,
    node: P<Node>,
    mut visited: Option<FxHashSet<sonar::VariableId>>,
) -> Option<ConstantPrimitive> {
    let node = sonar::unparen(node);
    if node.kind() == Kind::Identifier && node.text() != "undefined" {
        let vis = visited.get_or_insert_with(FxHashSet::default);
        if let Some(resolved) = resolve_const_binding(ctx, node, vis) {
            return resolve_constant_primitive_value(ctx, resolved, visited);
        }
    }
    match node.kind() {
        Kind::StringLiteral
        | Kind::NumericLiteral
        | Kind::BigIntLiteral
        | Kind::TrueKeyword
        | Kind::FalseKeyword
        | Kind::NullKeyword
        | Kind::RegularExpressionLiteral => resolve_literal(ctx, node),
        Kind::Identifier => resolve_undefined_identifier(ctx, node),
        Kind::NoSubstitutionTemplateLiteral => {
            let cooked = sonar::cook_template_literal(node).unwrap_or_default();
            Some(ConstantPrimitive::String(cooked))
        }
        Kind::PrefixUnaryExpression
        | Kind::TypeOfExpression
        | Kind::VoidExpression
        | Kind::DeleteExpression => resolve_unary(ctx, node, visited),
        Kind::BinaryExpression => {
            if sonar::is_estree_binary_expression(node) || sonar::is_logical_expression(node) {
                return resolve_binary(ctx, node, visited.as_ref());
            }
            None
        }
        _ => None,
    }
}

fn resolve_literal(ctx: &RuleContext<'_>, node: P<Node>) -> Option<ConstantPrimitive> {
    match node.kind() {
        Kind::NullKeyword => Some(ConstantPrimitive::Null),
        Kind::TrueKeyword => Some(ConstantPrimitive::Boolean(true)),
        Kind::FalseKeyword => Some(ConstantPrimitive::Boolean(false)),
        Kind::StringLiteral => Some(ConstantPrimitive::String(node.text().to_owned())),
        Kind::NumericLiteral => Some(ConstantPrimitive::Number(jsnum::from_string(node.text()))),
        Kind::BigIntLiteral => {
            let raw = trim_node_range(ctx.source_file, node);
            let text = &ctx.source_file.text()[raw.pos as usize..raw.end as usize];
            let cleaned = text.trim_end_matches('n').replace('_', "");
            BigInt::parse_literal(&cleaned).map(ConstantPrimitive::BigInt)
        }
        _ => None,
    }
}

fn resolve_undefined_identifier(
    ctx: &mut RuleContext<'_>,
    node: P<Node>,
) -> Option<ConstantPrimitive> {
    if node.text() != "undefined" {
        return None;
    }
    let var_id = sonar::get_variable_from_name(ctx, "undefined", node);
    let has_defs = var_id.is_some_and(|vid| {
        let sm_rc = sonar::get_scope_manager(ctx);
        let sm = sm_rc.borrow();
        !sm.var(vid).defs.is_empty()
    });
    if has_defs { None } else { Some(ConstantPrimitive::Undefined) }
}

fn resolve_unary(
    ctx: &mut RuleContext<'_>,
    node: P<Node>,
    visited: Option<FxHashSet<sonar::VariableId>>,
) -> Option<ConstantPrimitive> {
    enum UnaryOp {
        Not,
        Plus,
        Minus,
        TypeOf,
    }
    let (op, argument_node) = match node.kind() {
        Kind::VoidExpression => return Some(ConstantPrimitive::Undefined),
        Kind::TypeOfExpression => (UnaryOp::TypeOf, node.expression()?),
        Kind::PrefixUnaryExpression => {
            let prefix = node.as_prefix_unary_expression();
            let op = match prefix.operator {
                Kind::ExclamationToken => UnaryOp::Not,
                Kind::PlusToken => UnaryOp::Plus,
                Kind::MinusToken => UnaryOp::Minus,
                _ => return None,
            };
            (op, prefix.operand)
        }
        _ => return None,
    };
    let argument = resolve_constant_primitive_value(ctx, argument_node, visited)?;
    match op {
        UnaryOp::Not => Some(ConstantPrimitive::Boolean(!is_truthy(&argument))),
        UnaryOp::Plus => {
            if matches!(argument, ConstantPrimitive::BigInt(_)) {
                return None;
            }
            Some(ConstantPrimitive::Number(to_number_from_primitive(&argument)))
        }
        UnaryOp::Minus => match argument {
            ConstantPrimitive::BigInt(bi) => Some(ConstantPrimitive::BigInt(bi.negate())),
            other => Some(ConstantPrimitive::Number(-to_number_from_primitive(&other))),
        },
        UnaryOp::TypeOf => {
            let name = match argument {
                ConstantPrimitive::Undefined => "undefined",
                ConstantPrimitive::Null => "object",
                ConstantPrimitive::Boolean(_) => "boolean",
                ConstantPrimitive::String(_) => "string",
                ConstantPrimitive::Number(_) => "number",
                ConstantPrimitive::BigInt(_) => "bigint",
            };
            Some(ConstantPrimitive::String(name.to_owned()))
        }
    }
}

fn resolve_binary(
    ctx: &mut RuleContext<'_>,
    node: P<Node>,
    visited: Option<&FxHashSet<sonar::VariableId>>,
) -> Option<ConstantPrimitive> {
    let binary = node.as_binary_expression();
    let operator = binary.operator_token.kind();
    if !is_supported_operator(operator) {
        return None;
    }
    let left = resolve_constant_primitive_value(ctx, binary.left, visited.cloned())?;
    if operator == Kind::AmpersandAmpersandToken && !is_truthy(&left) {
        return Some(left);
    }
    if operator == Kind::BarBarToken && is_truthy(&left) {
        return Some(left);
    }
    if operator == Kind::QuestionQuestionToken
        && !matches!(left, ConstantPrimitive::Null | ConstantPrimitive::Undefined)
    {
        return Some(left);
    }
    let right = resolve_constant_primitive_value(ctx, binary.right(), visited.cloned())?;
    evaluate_binary(operator, left, right)
}

fn is_supported_operator(operator: Kind) -> bool {
    matches!(
        operator,
        Kind::PlusToken
            | Kind::MinusToken
            | Kind::AsteriskToken
            | Kind::SlashToken
            | Kind::PercentToken
            | Kind::AsteriskAsteriskToken
            | Kind::EqualsEqualsEqualsToken
            | Kind::ExclamationEqualsEqualsToken
            | Kind::EqualsEqualsToken
            | Kind::ExclamationEqualsToken
            | Kind::LessThanToken
            | Kind::LessThanEqualsToken
            | Kind::GreaterThanToken
            | Kind::GreaterThanEqualsToken
            | Kind::LessThanLessThanToken
            | Kind::GreaterThanGreaterThanToken
            | Kind::GreaterThanGreaterThanGreaterThanToken
            | Kind::AmpersandToken
            | Kind::BarToken
            | Kind::CaretToken
            | Kind::AmpersandAmpersandToken
            | Kind::BarBarToken
            | Kind::QuestionQuestionToken
    )
}

fn get_execution_context_scope(
    sm: &sonar::ScopeManager,
    mut scope_id: sonar::ScopeId,
) -> sonar::ScopeId {
    while let Some(upper) = sm.scope(scope_id).upper {
        if is_execution_context_scope_type(sm.scope(scope_id).scope_type) {
            break;
        }
        scope_id = upper;
    }
    scope_id
}

fn is_execution_context_scope_type(scope_type: sonar::ScopeType) -> bool {
    matches!(
        scope_type,
        sonar::ScopeType::Function
            | sonar::ScopeType::Global
            | sonar::ScopeType::Module
            | sonar::ScopeType::ClassStaticBlock
    )
}

fn resolve_const_binding(
    ctx: &mut RuleContext<'_>,
    node: P<Node>,
    visited: &mut FxHashSet<sonar::VariableId>,
) -> Option<P<Node>> {
    let var_id = sonar::get_variable_from_name(ctx, node.text(), node)?;
    if visited.contains(&var_id) {
        return None;
    }
    let read_scope = sonar::get_scope(ctx, node);
    let def_node = {
        let sm_rc = sonar::get_scope_manager(ctx);
        let sm = sm_rc.borrow();
        let variable = sm.var(var_id);
        if variable.defs.len() != 1 {
            return None;
        }
        let def = &variable.defs[0];
        if def.def_type != sonar::DefinitionType::Variable
            || def.parent.is_none_or(|p| p.kind() != Kind::VariableDeclarationList)
        {
            return None;
        }
        if def.kind != "const" || def.node.name().is_none_or(|n| n.kind() != Kind::Identifier) {
            return None;
        }
        let same_execution_context = get_execution_context_scope(&sm, read_scope)
            == get_execution_context_scope(&sm, variable.scope);
        if same_execution_context
            && trim_node_range(ctx.source_file, node).pos
                < trim_node_range(ctx.source_file, def.node).pos
        {
            return None;
        }
        def.node
    };
    visited.insert(var_id);
    sonar::init(def_node)
}

// ---- Arbitrary-precision signed BigInt for JS BigInt constant evaluation ----

#[derive(Clone, Debug, PartialEq, Eq)]
struct BigInt {
    neg: bool,
    /// Little-endian base 2^32 limbs, no trailing zeros. Empty means 0 (`neg == false`).
    digits: Vec<u32>,
}

impl Ord for BigInt {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self.sign(), other.sign()) {
            (a, b) if a != b => a.cmp(&b),
            (0, 0) => Ordering::Equal,
            (1, 1) => cmp_mag(&self.digits, &other.digits),
            (-1, -1) => cmp_mag(&other.digits, &self.digits),
            _ => unreachable!(),
        }
    }
}

impl PartialOrd for BigInt {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl BigInt {
    fn zero() -> Self {
        Self { neg: false, digits: Vec::new() }
    }

    fn from_i64(value: i64) -> Self {
        let neg = value < 0;
        let mag = value.unsigned_abs();
        let mut res = Self::from_u64(mag);
        if !res.digits.is_empty() {
            res.neg = neg;
        }
        res
    }

    fn from_u64(value: u64) -> Self {
        if value == 0 {
            return Self::zero();
        }
        let lo = value as u32;
        let hi = (value >> 32) as u32;
        let digits = if hi == 0 { vec![lo] } else { vec![lo, hi] };
        Self { neg: false, digits }
    }

    fn normalize(&mut self) {
        while self.digits.last() == Some(&0) {
            self.digits.pop();
        }
        if self.digits.is_empty() {
            self.neg = false;
        }
    }

    fn is_zero(&self) -> bool {
        self.digits.is_empty()
    }

    fn sign(&self) -> i8 {
        if self.digits.is_empty() {
            0
        } else if self.neg {
            -1
        } else {
            1
        }
    }

    fn bit_len(&self) -> usize {
        match self.digits.last() {
            None => 0,
            Some(&top) => (self.digits.len() - 1) * 32 + (32 - top.leading_zeros() as usize),
        }
    }

    fn to_u64(&self) -> Option<u64> {
        if self.neg {
            return None;
        }
        match self.digits.as_slice() {
            [] => Some(0),
            &[lo] => Some(u64::from(lo)),
            &[lo, hi] => Some(u64::from(lo) | (u64::from(hi) << 32)),
            _ => None,
        }
    }

    fn negate(&self) -> Self {
        if self.is_zero() {
            Self::zero()
        } else {
            Self { neg: !self.neg, digits: self.digits.clone() }
        }
    }

    fn parse_literal(text: &str) -> Option<Self> {
        let (radix, digits) =
            if let Some(rest) = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")) {
                (16, rest)
            } else if let Some(rest) = text.strip_prefix("0o").or_else(|| text.strip_prefix("0O")) {
                (8, rest)
            } else if let Some(rest) = text.strip_prefix("0b").or_else(|| text.strip_prefix("0B")) {
                (2, rest)
            } else {
                (10, text)
            };
        Self::parse_unsigned_radix(digits, radix, false)
    }

    fn parse_unsigned_radix(digits: &str, radix: u32, negative: bool) -> Option<Self> {
        if digits.is_empty() {
            return None;
        }
        let mut mag: Vec<u32> = Vec::new();
        for ch in digits.chars() {
            let d = ch.to_digit(radix)?;
            let mut carry = u64::from(d);
            for limb in &mut mag {
                let val = u64::from(*limb) * u64::from(radix) + carry;
                *limb = val as u32;
                carry = val >> 32;
            }
            if carry != 0 {
                mag.push(carry as u32);
            }
        }
        let mut res = Self { neg: negative, digits: mag };
        res.normalize();
        Some(res)
    }

    fn big_add(&self, other: &Self) -> Self {
        if self.neg == other.neg {
            let mut res = Self { neg: self.neg, digits: add_mag(&self.digits, &other.digits) };
            res.normalize();
            res
        } else {
            match cmp_mag(&self.digits, &other.digits) {
                Ordering::Equal => Self::zero(),
                Ordering::Greater => {
                    let mut res =
                        Self { neg: self.neg, digits: sub_mag(&self.digits, &other.digits) };
                    res.normalize();
                    res
                }
                Ordering::Less => {
                    let mut res =
                        Self { neg: other.neg, digits: sub_mag(&other.digits, &self.digits) };
                    res.normalize();
                    res
                }
            }
        }
    }

    fn big_sub(&self, other: &Self) -> Self {
        self.big_add(&other.negate())
    }

    fn big_mul(&self, other: &Self) -> Self {
        if self.is_zero() || other.is_zero() {
            return Self::zero();
        }
        let mut out = vec![0u32; self.digits.len() + other.digits.len()];
        for (i, &a) in self.digits.iter().enumerate() {
            let mut carry = 0u64;
            for (j, &b) in other.digits.iter().enumerate() {
                let prod = u64::from(a) * u64::from(b) + u64::from(out[i + j]) + carry;
                out[i + j] = prod as u32;
                carry = prod >> 32;
            }
            out[i + other.digits.len()] = carry as u32;
        }
        let mut res = Self { neg: self.neg ^ other.neg, digits: out };
        res.normalize();
        res
    }

    fn div_rem(&self, other: &Self) -> Option<(Self, Self)> {
        if other.is_zero() {
            return None;
        }
        if self.is_zero() {
            return Some((Self::zero(), Self::zero()));
        }
        let (q_mag, r_mag) = div_rem_mag(&self.digits, &other.digits);
        let mut q = Self { neg: self.neg ^ other.neg, digits: q_mag };
        q.normalize();
        let mut r = Self { neg: self.neg, digits: r_mag };
        r.normalize();
        Some((q, r))
    }

    fn big_quo(&self, other: &Self) -> Option<Self> {
        self.div_rem(other).map(|(q, _)| q)
    }

    fn big_rem(&self, other: &Self) -> Option<Self> {
        self.div_rem(other).map(|(_, r)| r)
    }

    fn big_pow(&self, exponent: &Self) -> Option<Self> {
        if exponent.sign() < 0 {
            return None;
        }
        if exponent.is_zero() {
            return Some(Self::from_i64(1));
        }
        if self.is_zero() {
            return Some(Self::zero());
        }
        if self.digits == [1] {
            let odd = exponent.digits.first().is_some_and(|&lo| lo & 1 == 1);
            return Some(Self::from_i64(if self.neg && odd { -1 } else { 1 }));
        }
        let exp = exponent.to_u64()?;
        let base_bits = (self.bit_len() - 1) as u128;
        if base_bits.saturating_mul(u128::from(exp)) > MAX_BIG_INT_BITS as u128 {
            return None;
        }
        let mut result = Self::from_i64(1);
        let mut base = self.clone();
        let mut e = exp;
        while e > 0 {
            if e & 1 == 1 {
                result = result.big_mul(&base);
            }
            e >>= 1;
            if e > 0 {
                base = base.big_mul(&base);
            }
        }
        Some(result)
    }

    fn big_shl(&self, rhs: &Self) -> Option<Self> {
        if rhs.sign() < 0 {
            return self.big_shr(&rhs.negate());
        }
        if self.is_zero() {
            return Some(Self::zero());
        }
        let shift = rhs.to_u64()?;
        if shift.saturating_add(self.bit_len() as u64) > MAX_BIG_INT_BITS as u64 {
            return None;
        }
        let shift = shift as usize;
        let mut res = Self { neg: self.neg, digits: shl_mag(&self.digits, shift) };
        res.normalize();
        Some(res)
    }

    fn big_shr(&self, rhs: &Self) -> Option<Self> {
        if rhs.sign() < 0 {
            return self.big_shl(&rhs.negate());
        }
        let Some(shift) = rhs.to_u64() else {
            return Some(if self.neg { Self::from_i64(-1) } else { Self::zero() });
        };
        if shift > self.bit_len() as u64 {
            return Some(if self.neg { Self::from_i64(-1) } else { Self::zero() });
        }
        let shift = shift as usize;
        let (mut mag, lost_ones) = shr_mag(&self.digits, shift);
        if self.neg && lost_ones {
            mag = add_mag(&mag, &[1]);
        }
        let mut res = Self { neg: self.neg, digits: mag };
        res.normalize();
        Some(res)
    }

    fn bitop(&self, other: &Self, op: fn(u32, u32) -> u32) -> Self {
        let n = self.digits.len().max(other.digits.len());
        let (a_limbs, a_ext) = to_twos_complement(self, n);
        let (b_limbs, b_ext) = to_twos_complement(other, n);
        let res_limbs = a_limbs.iter().zip(&b_limbs).map(|(&a, &b)| op(a, b)).collect();
        let res_ext = op(a_ext, b_ext);
        from_twos_complement(res_limbs, res_ext != 0)
    }

    fn big_and(&self, other: &Self) -> Self {
        self.bitop(other, |a, b| a & b)
    }

    fn big_or(&self, other: &Self) -> Self {
        self.bitop(other, |a, b| a | b)
    }

    fn big_xor(&self, other: &Self) -> Self {
        self.bitop(other, |a, b| a ^ b)
    }

    fn to_decimal_string(&self) -> String {
        const CHUNK_BASE: u64 = 1_000_000_000;
        if self.is_zero() {
            return "0".to_owned();
        }
        let mut mag = self.digits.clone();
        let mut chunks: Vec<u32> = Vec::new();
        while !mag.is_empty() {
            let mut rem = 0u64;
            for limb in mag.iter_mut().rev() {
                let cur = (rem << 32) | u64::from(*limb);
                *limb = (cur / CHUNK_BASE) as u32;
                rem = cur % CHUNK_BASE;
            }
            chunks.push(rem as u32);
            while mag.last() == Some(&0) {
                mag.pop();
            }
        }
        let mut out = String::new();
        if self.neg {
            out.push('-');
        }
        if let Some(&top) = chunks.last() {
            out.push_str(&top.to_string());
            for &chunk in chunks[..chunks.len() - 1].iter().rev() {
                let s = chunk.to_string();
                for _ in s.len()..9 {
                    out.push('0');
                }
                out.push_str(&s);
            }
        }
        out
    }

    fn compare_with_f64(&self, f: f64) -> Option<Ordering> {
        if f.is_nan() {
            return None;
        }
        if f.is_infinite() {
            return Some(if f.is_sign_positive() { Ordering::Less } else { Ordering::Greater });
        }
        if f == 0.0 {
            return Some(self.cmp(&Self::zero()));
        }
        let f_neg = f.is_sign_negative();
        if self.is_zero() {
            return Some(if f_neg { Ordering::Greater } else { Ordering::Less });
        }
        if self.neg != f_neg {
            return Some(if self.neg { Ordering::Less } else { Ordering::Greater });
        }
        let bits = f.abs().to_bits();
        let exp_bits = ((bits >> 52) & 0x7FF) as i32;
        let frac_bits = bits & ((1u64 << 52) - 1);
        let mag_ord = if exp_bits == 0 {
            // Subnormal: 0 < |f| < 1 <= |self|
            Ordering::Greater
        } else {
            let mantissa = (1u64 << 52) | frac_bits;
            let exp = exp_bits - 1023 - 52;
            if exp >= 0 {
                let f_digits = shl_mag(&Self::from_u64(mantissa).digits, exp as usize);
                cmp_mag(&self.digits, &f_digits)
            } else {
                let shift = (-exp) as u32;
                if shift >= 53 {
                    // |f| < 1 <= |self|
                    Ordering::Greater
                } else {
                    let int_part = mantissa >> shift;
                    let has_frac = (mantissa & ((1u64 << shift) - 1)) != 0;
                    let f_int = Self::from_u64(int_part);
                    match cmp_mag(&self.digits, &f_int.digits) {
                        Ordering::Equal => {
                            if has_frac {
                                Ordering::Less
                            } else {
                                Ordering::Equal
                            }
                        }
                        other => other,
                    }
                }
            }
        };
        Some(if self.neg { mag_ord.reverse() } else { mag_ord })
    }
}

fn cmp_mag(a: &[u32], b: &[u32]) -> Ordering {
    let a = trim_zeros(a);
    let b = trim_zeros(b);
    a.len().cmp(&b.len()).then_with(|| a.iter().rev().cmp(b.iter().rev()))
}

fn trim_zeros(mut s: &[u32]) -> &[u32] {
    while let Some((&0, rest)) = s.split_last() {
        s = rest;
    }
    s
}

fn add_mag(a: &[u32], b: &[u32]) -> Vec<u32> {
    let n = a.len().max(b.len());
    let mut out = Vec::with_capacity(n + 1);
    let mut carry = 0u64;
    for i in 0..n {
        let av = u64::from(a.get(i).copied().unwrap_or(0));
        let bv = u64::from(b.get(i).copied().unwrap_or(0));
        let sum = av + bv + carry;
        out.push(sum as u32);
        carry = sum >> 32;
    }
    if carry != 0 {
        out.push(carry as u32);
    }
    out
}

/// Requires `a >= b` in magnitude.
fn sub_mag(a: &[u32], b: &[u32]) -> Vec<u32> {
    let mut out = Vec::with_capacity(a.len());
    let mut borrow = 0i64;
    for (i, &limb_a) in a.iter().enumerate() {
        let av = i64::from(limb_a);
        let bv = i64::from(b.get(i).copied().unwrap_or(0));
        let mut diff = av - bv - borrow;
        if diff < 0 {
            diff += 1i64 << 32;
            borrow = 1;
        } else {
            borrow = 0;
        }
        out.push(diff as u32);
    }
    while out.last() == Some(&0) {
        out.pop();
    }
    out
}

fn shl_mag(a: &[u32], shift: usize) -> Vec<u32> {
    let a = trim_zeros(a);
    if a.is_empty() {
        return Vec::new();
    }
    let word_shift = shift / 32;
    let bit_shift = shift % 32;
    let mut out = vec![0u32; word_shift + a.len() + usize::from(bit_shift != 0)];
    if bit_shift == 0 {
        out[word_shift..word_shift + a.len()].copy_from_slice(a);
    } else {
        let mut carry = 0u32;
        for (i, &limb) in a.iter().enumerate() {
            out[word_shift + i] = (limb << bit_shift) | carry;
            carry = limb >> (32 - bit_shift);
        }
        out[word_shift + a.len()] = carry;
    }
    while out.last() == Some(&0) {
        out.pop();
    }
    out
}

/// Returns `(a >> shift, any_shifted_out_bit_was_one)`.
fn shr_mag(a: &[u32], shift: usize) -> (Vec<u32>, bool) {
    let a = trim_zeros(a);
    let word_shift = shift / 32;
    let bit_shift = shift % 32;
    if word_shift >= a.len() {
        return (Vec::new(), !a.is_empty());
    }
    let mut lost_ones = a[..word_shift].iter().any(|&w| w != 0);
    if bit_shift != 0 && (a[word_shift] & ((1u32 << bit_shift) - 1)) != 0 {
        lost_ones = true;
    }
    let len = a.len() - word_shift;
    let mut out = vec![0u32; len];
    if bit_shift == 0 {
        out.copy_from_slice(&a[word_shift..]);
    } else {
        for (i, slot) in out.iter_mut().enumerate() {
            let lo = a[word_shift + i] >> bit_shift;
            let hi = a.get(word_shift + i + 1).map_or(0, |&w| w << (32 - bit_shift));
            *slot = lo | hi;
        }
    }
    while out.last() == Some(&0) {
        out.pop();
    }
    (out, lost_ones)
}

fn div_rem_mag(a: &[u32], b: &[u32]) -> (Vec<u32>, Vec<u32>) {
    let a = trim_zeros(a);
    let b = trim_zeros(b);
    if cmp_mag(a, b) == Ordering::Less {
        return (Vec::new(), a.to_vec());
    }
    if b.len() == 1 {
        let d = u64::from(b[0]);
        let mut q = vec![0u32; a.len()];
        let mut rem = 0u64;
        for (i, &limb) in a.iter().enumerate().rev() {
            let cur = (rem << 32) | u64::from(limb);
            q[i] = (cur / d) as u32;
            rem = cur % d;
        }
        while q.last() == Some(&0) {
            q.pop();
        }
        let r = if rem == 0 { Vec::new() } else { vec![rem as u32] };
        return (q, r);
    }
    let total_bits = (a.len() - 1) * 32 + (32 - a[a.len() - 1].leading_zeros() as usize);
    let mut q = vec![0u32; a.len()];
    let mut rem: Vec<u32> = Vec::new();
    for bit_idx in (0..total_bits).rev() {
        rem = shl_mag(&rem, 1);
        let bit = (a[bit_idx / 32] >> (bit_idx % 32)) & 1;
        if bit != 0 {
            if rem.is_empty() {
                rem.push(1);
            } else {
                rem[0] |= 1;
            }
        }
        if cmp_mag(&rem, b) != Ordering::Less {
            rem = sub_mag(&rem, b);
            q[bit_idx / 32] |= 1u32 << (bit_idx % 32);
        }
    }
    while q.last() == Some(&0) {
        q.pop();
    }
    (q, rem)
}

fn to_twos_complement(x: &BigInt, n: usize) -> (Vec<u32>, u32) {
    if !x.neg {
        let mut out = vec![0u32; n];
        out[..x.digits.len()].copy_from_slice(&x.digits);
        return (out, 0);
    }
    let mut out = Vec::with_capacity(n);
    let mut carry = 1u64;
    for i in 0..n {
        let limb = x.digits.get(i).copied().unwrap_or(0);
        let v = u64::from(!limb) + carry;
        out.push(v as u32);
        carry = v >> 32;
    }
    (out, u32::MAX)
}

fn from_twos_complement(limbs: Vec<u32>, negative: bool) -> BigInt {
    if !negative {
        let mut res = BigInt { neg: false, digits: limbs };
        res.normalize();
        return res;
    }
    let mut mag = Vec::with_capacity(limbs.len() + 1);
    let mut carry = 1u64;
    for limb in limbs {
        let v = u64::from(!limb) + carry;
        mag.push(v as u32);
        carry = v >> 32;
    }
    if carry != 0 {
        mag.push(carry as u32);
    }
    let mut res = BigInt { neg: true, digits: mag };
    res.normalize();
    res
}
