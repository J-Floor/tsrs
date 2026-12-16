//! Port of `SonarJS` rule `no-weak-keys` (S4426) from `internal/rules/no_weak_keys`.

use tsrs_ast::{Kind, Node};
use tsrs_core::{P, jsnum};

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};
use crate::sonar_rules::shared as sonar;

const MINIMAL_MODULUS_LENGTH: f64 = 2048.0;
const MINIMAL_DIVISOR_LENGTH: f64 = 224.0;

const WEAK_CURVES: &[&str] = &[
    "secp112r1",
    "secp112r2",
    "secp128r1",
    "secp128r2",
    "secp160k1",
    "secp160r1",
    "secp160r2",
    "secp192k1",
    "secp192r1",
    "prime192v2",
    "prime192v3",
    "sect113r1",
    "sect113r2",
    "sect131r1",
    "sect131r2",
    "sect163k1",
    "sect163r1",
    "sect163r2",
    "sect193r1",
    "sect193r2",
    "c2tnb191v1",
    "c2tnb191v2",
    "c2tnb191v3",
];

fn build_modulus_length_message(algorithm: &str) -> RuleMessage {
    RuleMessage {
        id: "modulusLength".into(),
        description: format!(
            "Use a modulus length of at least 2048 bits for {algorithm} cipher algorithm."
        ),
        help: String::new(),
    }
}

fn build_divisor_length_message(algorithm: &str) -> RuleMessage {
    RuleMessage {
        id: "divisorLength".into(),
        description: format!(
            "Use a divisor length of at least 224 bits for {algorithm} cipher algorithm."
        ),
        help: String::new(),
    }
}

fn build_stronger_curve_message(curve: &str) -> RuleMessage {
    RuleMessage {
        id: "strongerCurve".into(),
        description: format!("{curve} doesn't provide enough security. Use a stronger curve."),
        help: String::new(),
    }
}

fn get_numeric_value(ctx: &mut RuleContext<'_>, node: P<Node>) -> Option<f64> {
    let literal = sonar::get_value_of_expression(ctx, node, &sonar::is_literal, false)?;
    (literal.kind() == Kind::NumericLiteral).then(|| jsnum::from_string(literal.text()).0)
}

fn check_rsa_and_dsa_options(ctx: &mut RuleContext<'_>, algorithm: &str, options: P<Node>) {
    if let (Some(modulus_property), _) = sonar::get_property(ctx, options, "modulusLength")
        && let Some(val_node) = sonar::property_value(modulus_property)
        && let Some(modulus_length) = get_numeric_value(ctx, val_node)
        && modulus_length != 0.0
        && !modulus_length.is_nan()
        && modulus_length < MINIMAL_MODULUS_LENGTH
    {
        ctx.report_node(modulus_property, build_modulus_length_message(algorithm));
    }

    if let (Some(divisor_property), _) = sonar::get_property(ctx, options, "divisorLength")
        && let Some(val_node) = sonar::property_value(divisor_property)
        && let Some(divisor_length) = get_numeric_value(ctx, val_node)
        && divisor_length != 0.0
        && !divisor_length.is_nan()
        && divisor_length < MINIMAL_DIVISOR_LENGTH
    {
        ctx.report_node(divisor_property, build_divisor_length_message(algorithm));
    }
}

fn check_ec_curve(ctx: &mut RuleContext<'_>, options: P<Node>) {
    if let (Some(named_curve_property), _) = sonar::get_property(ctx, options, "namedCurve")
        && let Some(val_node) = sonar::property_value(named_curve_property)
        && let Some(literal) =
            sonar::get_value_of_expression(ctx, val_node, &sonar::is_literal, false)
        && sonar::is_string_literal(literal)
    {
        let named_curve = literal.text();
        if !named_curve.is_empty() && WEAK_CURVES.contains(&named_curve) {
            ctx.report_node(named_curve_property, build_stronger_curve_message(named_curve));
        }
    }
}

#[derive(Default)]
pub struct NoWeakKeys;

impl Rule for NoWeakKeys {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(listener, Listener::Enter(Kind::CallExpression))
    }

    fn visit(&mut self, _listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        let Some(callee) = sonar::callee(node) else {
            return;
        };
        if !sonar::is_member_expression(callee)
            || sonar::has_chain_expression_parent(callee)
            || !sonar::is_identifier(
                sonar::member_property(callee),
                &["generateKeyPair", "generateKeyPairSync"],
            )
        {
            return;
        }
        let args = node.arguments();
        if args.len() < 2 {
            return;
        }
        let (algorithm_arg, options_node) = (args[0], args[1]);
        let Some(options_arg) =
            sonar::get_value_of_expression(ctx, options_node, &sonar::is_object_expression, false)
        else {
            return;
        };
        let Some(algorithm_literal) =
            sonar::get_value_of_expression(ctx, algorithm_arg, &sonar::is_literal, false)
        else {
            return;
        };
        if sonar::is_string_literal(algorithm_literal) {
            match algorithm_literal.text() {
                algorithm @ ("rsa" | "dsa") => {
                    check_rsa_and_dsa_options(ctx, algorithm, options_arg);
                }
                "ec" => check_ec_curve(ctx, options_arg),
                _ => {}
            }
        }
    }
}
