//! Port of `SonarJS` rule `no-floating-point-equality` (S1244) from
//! `internal/rules/no_floating_point_equality`.

use std::sync::OnceLock;

use regex::Regex;
use rustc_hash::FxHashSet;
use tsrs_ast::{Kind, Node};
use tsrs_core::{P, jsnum};

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext, trim_node_range};
use crate::sonar_rules::shared as sonar;
use crate::sonar_rules::shared::equivalence;
use crate::sonar_rules::shared::testing;

const INDIRECT_EQUALITY_OPERATORS: &[Kind] =
    &[Kind::LessThanEqualsToken, Kind::GreaterThanEqualsToken];
const INDIRECT_INEQUALITY_OPERATORS: &[Kind] = &[Kind::LessThanToken, Kind::GreaterThanToken];

fn floating_point_raw_pattern() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"^[0-9]*(?:\.[0-9]*)?(?:e[+-]?[0-9]+)?$")
            .expect("valid floating point raw pattern")
    })
}

fn build_message() -> RuleMessage {
    RuleMessage {
        id: "noExactFloatEquality".into(),
        description:
            "Do not check floating point equality or inequality with exact values, use a range instead."
                .into(),
        help: String::new(),
    }
}

fn is_equality_operator(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::EqualsEqualsEqualsToken
            | Kind::ExclamationEqualsEqualsToken
            | Kind::EqualsEqualsToken
            | Kind::ExclamationEqualsToken
    )
}

fn is_arithmetic_operator(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::PlusToken
            | Kind::MinusToken
            | Kind::AsteriskToken
            | Kind::PercentToken
            | Kind::AsteriskAsteriskToken
    )
}

fn is_constant_arithmetic_operator(kind: Kind) -> bool {
    kind == Kind::SlashToken || is_arithmetic_operator(kind)
}

fn number_literal_value(node: P<Node>) -> f64 {
    jsnum::from_string(node.text()).0
}

fn is_integer(value: f64) -> bool {
    #[expect(clippy::float_cmp, reason = "exact JS Number.isInteger check")]
    let eq = value == value.trunc();
    value.is_finite() && eq
}

fn is_safe_integer(value: f64) -> bool {
    const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0; // 2^53 - 1
    is_integer(value) && value.abs() <= MAX_SAFE_INTEGER
}

#[derive(Default)]
pub struct NoFloatingPointEquality {
    cache: Option<equivalence::TokenCache>,
}

impl Rule for NoFloatingPointEquality {
    fn initialize(&mut self, ctx: &mut RuleContext<'_>) {
        self.cache = Some(equivalence::TokenCache::new(ctx.source_file));
    }

    fn listens_to(&self, listener: Listener) -> bool {
        matches!(
            listener,
            Listener::Enter(Kind::BinaryExpression | Kind::CallExpression | Kind::CaseClause)
        )
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        match listener {
            Listener::Enter(Kind::BinaryExpression) => {
                if sonar::is_logical_expression(node) {
                    let cache = self
                        .cache
                        .get_or_insert_with(|| equivalence::TokenCache::new(ctx.source_file));
                    if is_indirect_exact_comparison(ctx, cache, node) {
                        ctx.report_node(node, build_message());
                    }
                    return;
                }
                if !sonar::is_estree_binary_expression(node) {
                    return;
                }
                let binary = node.as_binary_expression();
                if is_equality_operator(binary.operator_token.kind())
                    && (is_floating_point_sensitive(ctx, binary.left)
                        || is_floating_point_sensitive(ctx, binary.right()))
                {
                    ctx.report_node(node, build_message());
                }
            }
            Listener::Enter(Kind::CallExpression) => {
                if node.expression().is_some_and(|e| e.kind() == Kind::ImportKeyword) {
                    return;
                }
                if let Some(assertion) = testing::extract_test_assertion(ctx, node)
                    && assertion.kind == testing::AssertionKind::Comparison
                    && (is_floating_point_sensitive(ctx, assertion.actual)
                        || assertion
                            .expected
                            .is_some_and(|exp| is_floating_point_sensitive(ctx, exp)))
                {
                    ctx.report_node(assertion.report_node, build_message());
                }
            }
            Listener::Enter(Kind::CaseClause) => {
                if let Some(test) = node.expression().map(sonar::unparen)
                    && is_floating_point_sensitive(ctx, test)
                {
                    ctx.report_node(test, build_message());
                }
            }
            _ => {}
        }
    }
}

fn is_floating_point_literal(ctx: &RuleContext<'_>, node: P<Node>) -> bool {
    let text_range = trim_node_range(ctx.source_file, node);
    let raw = ctx.source_file.text()[text_range.pos as usize..text_range.end as usize]
        .replace('_', "")
        .to_ascii_lowercase();
    if !raw.contains('.') && !raw.contains('e') {
        return false;
    }
    if !floating_point_raw_pattern().is_match(&raw) {
        return false;
    }
    !sonar::is_exactly_representable_as_binary_fraction(&raw)
}

fn is_floating_point_sensitive(ctx: &mut RuleContext<'_>, node: P<Node>) -> bool {
    let mut visited = FxHashSet::default();
    is_floating_point_expression(ctx, node, &mut visited)
}

fn is_floating_point_const(
    ctx: &mut RuleContext<'_>,
    node: P<Node>,
    visited_variables: &mut FxHashSet<sonar::VariableId>,
) -> bool {
    let Some(var_id) = sonar::get_variable_from_name(ctx, node.text(), node) else {
        return false;
    };
    if !visited_variables.insert(var_id) {
        return false;
    }
    let initializer = {
        let sm_rc = sonar::get_scope_manager(ctx);
        let sm = sm_rc.borrow();
        let variable = sm.var(var_id);
        let Some(definition) = variable.defs.first() else {
            return false;
        };
        if definition.def_type != sonar::DefinitionType::Variable
            || definition.node.kind() != Kind::VariableDeclaration
        {
            return false;
        }
        let Some(declaration) = definition.parent else {
            return false;
        };
        if declaration.kind() != Kind::VariableDeclarationList
            || definition.kind != "const"
            || definition.node.name().is_none_or(|n| n.kind() != Kind::Identifier)
        {
            return false;
        }
        let Some(init) = definition.node.as_variable_declaration().initializer() else {
            return false;
        };
        init
    };
    is_floating_point_expression(ctx, initializer, visited_variables)
}

fn is_floating_point_expression(
    ctx: &mut RuleContext<'_>,
    node: P<Node>,
    visited_variables: &mut FxHashSet<sonar::VariableId>,
) -> bool {
    let node = sonar::unparen(node);
    if sonar::is_number_literal(node) {
        return is_floating_point_literal(ctx, node);
    }
    if node.kind() == Kind::PrefixUnaryExpression {
        let unary = node.as_prefix_unary_expression();
        return matches!(unary.operator, Kind::PlusToken | Kind::MinusToken)
            && is_floating_point_expression(ctx, unary.operand, visited_variables);
    }
    if sonar::is_estree_binary_expression(node) {
        let binary = node.as_binary_expression();
        let operator = binary.operator_token.kind();
        if let Some(numeric_value) = numeric_expression_value(node)
            && is_safe_integer(numeric_value)
        {
            return false;
        }
        if operator == Kind::SlashToken {
            return is_floating_point_expression(ctx, binary.left, visited_variables)
                || is_floating_point_expression(ctx, binary.right(), visited_variables)
                || is_fraction_producing_division(node);
        }
        return is_arithmetic_operator(operator)
            && (is_floating_point_expression(ctx, binary.left, visited_variables)
                || is_floating_point_expression(ctx, binary.right(), visited_variables));
    }
    sonar::is_identifier(Some(node), &[]) && is_floating_point_const(ctx, node, visited_variables)
}

fn is_indirect_exact_comparison(
    ctx: &mut RuleContext<'_>,
    cache: &mut equivalence::TokenCache,
    node: P<Node>,
) -> bool {
    let logical = node.as_binary_expression();
    let Some(accepted_operators) = accepted_indirect_operators(logical.operator_token.kind())
    else {
        return false;
    };
    let left_comparison = sonar::unparen(logical.left);
    let right_comparison = sonar::unparen(logical.right());
    if !is_accepted_comparison(left_comparison, accepted_operators)
        || !is_accepted_comparison(right_comparison, accepted_operators)
    {
        return false;
    }

    let Some(left_orientations) = comparison_orientations(left_comparison) else {
        return false;
    };
    let Some(right_orientations) = comparison_orientations(right_comparison) else {
        return false;
    };

    for left in left_orientations {
        for right in right_orientations {
            if left.is_above != right.is_above
                && cache.are_equivalent_default(Some(left.expression), Some(right.expression))
                && cache.are_equivalent_default(Some(left.threshold), Some(right.threshold))
                && (is_floating_point_sensitive(ctx, left.expression)
                    || is_floating_point_sensitive(ctx, left.threshold))
            {
                return true;
            }
        }
    }
    false
}

fn is_fraction_producing_division(node: P<Node>) -> bool {
    let binary = node.as_binary_expression();
    let (Some(left_value), Some(right_value)) =
        (numeric_literal_value(binary.left), numeric_literal_value(binary.right()))
    else {
        return false;
    };
    if right_value == 0.0 {
        return false;
    }
    let result = left_value / right_value;
    is_integer(left_value)
        && !is_integer(result)
        && !sonar::is_exactly_representable_integer_division(left_value, right_value)
}

fn numeric_literal_value(node: P<Node>) -> Option<f64> {
    let node = sonar::unparen(node);
    if sonar::is_number_literal(node) {
        return Some(number_literal_value(node));
    }
    if node.kind() == Kind::PrefixUnaryExpression {
        let unary = node.as_prefix_unary_expression();
        let argument = sonar::unparen(unary.operand);
        if matches!(unary.operator, Kind::PlusToken | Kind::MinusToken)
            && sonar::is_number_literal(argument)
        {
            let val = number_literal_value(argument);
            return Some(if unary.operator == Kind::MinusToken { -val } else { val });
        }
    }
    None
}

fn numeric_expression_value(node: P<Node>) -> Option<f64> {
    let node = sonar::unparen(node);
    if let Some(literal_value) = numeric_literal_value(node) {
        return Some(literal_value);
    }
    if !sonar::is_estree_binary_expression(node) {
        return None;
    }
    let binary = node.as_binary_expression();
    let operator = binary.operator_token.kind();
    if !is_constant_arithmetic_operator(operator) {
        return None;
    }

    let left_value = numeric_expression_value(binary.left)?;
    let right_value = numeric_expression_value(binary.right())?;

    match operator {
        Kind::PlusToken => Some(left_value + right_value),
        Kind::MinusToken => Some(left_value - right_value),
        Kind::AsteriskToken => Some(left_value * right_value),
        Kind::SlashToken => {
            if right_value == 0.0 {
                None
            } else {
                Some(left_value / right_value)
            }
        }
        Kind::PercentToken => {
            if right_value == 0.0 {
                None
            } else {
                Some(jsnum::Number(left_value).remainder(jsnum::Number(right_value)).0)
            }
        }
        Kind::AsteriskAsteriskToken => {
            Some(jsnum::Number(left_value).exponentiate(jsnum::Number(right_value)).0)
        }
        _ => None,
    }
}

fn accepted_indirect_operators(operator: Kind) -> Option<&'static [Kind]> {
    match operator {
        Kind::AmpersandAmpersandToken => Some(INDIRECT_EQUALITY_OPERATORS),
        Kind::BarBarToken => Some(INDIRECT_INEQUALITY_OPERATORS),
        _ => None,
    }
}

fn is_accepted_comparison(node: P<Node>, accepted_operators: &[Kind]) -> bool {
    sonar::is_estree_binary_expression(node)
        && accepted_operators.contains(&node.as_binary_expression().operator_token.kind())
}

#[derive(Clone, Copy)]
struct ComparisonOrientation {
    expression: P<Node>,
    threshold: P<Node>,
    is_above: bool,
}

fn comparison_orientations(node: P<Node>) -> Option<[ComparisonOrientation; 2]> {
    let binary = node.as_binary_expression();
    let left = sonar::unparen(binary.left);
    let right = sonar::unparen(binary.right());
    match binary.operator_token.kind() {
        Kind::LessThanToken | Kind::LessThanEqualsToken => Some([
            ComparisonOrientation { expression: left, threshold: right, is_above: false },
            ComparisonOrientation { expression: right, threshold: left, is_above: true },
        ]),
        Kind::GreaterThanToken | Kind::GreaterThanEqualsToken => Some([
            ComparisonOrientation { expression: left, threshold: right, is_above: true },
            ComparisonOrientation { expression: right, threshold: left, is_above: false },
        ]),
        _ => None,
    }
}
