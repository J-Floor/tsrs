//! AWS CDK sub-rule for `no-clear-text-protocols` (S5332),
//! ported from `internal/rules/no_clear_text_protocols/no_clear_text_protocols_aws.go`
//! (`SonarJS` `rules/S5332/rule.aws.ts`).

use tsrs_ast::Node;
use tsrs_core::P;

use crate::protocol::RuleMessage;
use crate::rule::RuleContext;
use crate::sonar_rules::shared::aws::{
    self, AwsCdkTemplate, Consumer, ConsumerEntry, FqnValues, PrimitiveValue, PrimitiveValues,
    ValuesByType, check_arguments, new_consumer, static_template,
};

fn replication_group_message() -> RuleMessage {
    RuleMessage {
        id: "replicationGroup".to_owned(),
        description: "Make sure that disabling transit encryption is safe here.".to_owned(),
        help: String::new(),
    }
}

fn no_ssl_tls_message() -> RuleMessage {
    RuleMessage {
        id: "noSSLTLS".to_owned(),
        description:
            "Make sure that using network protocols without an SSL/TLS underlay is safe here."
                .to_owned(),
        help: String::new(),
    }
}

fn stream_encryption_disabled_message() -> RuleMessage {
    RuleMessage {
        id: "streamEncryptionDisabled".to_owned(),
        description: "Make sure that disabling stream encryption is safe here.".to_owned(),
        help: String::new(),
    }
}

fn sensitive_ports() -> Vec<PrimitiveValue> {
    vec![80.into(), 8080.into(), 8000.into(), 8008.into()]
}

fn load_balancing_protocols_invalid() -> Vec<String> {
    vec![
        "aws-cdk-lib.aws_elasticloadbalancing.LoadBalancingProtocol.TCP".to_owned(),
        "aws-cdk-lib.aws_elasticloadbalancing.LoadBalancingProtocol.HTTP".to_owned(),
    ]
}

fn check_http_or_sensitive_port(position: usize, ctx: &mut RuleContext<'_>, expr: P<Node>) {
    let http_protocol = check_arguments(
        vec![no_ssl_tls_message()],
        false,
        &["protocol"],
        Some(ValuesByType {
            fqns: Some(FqnValues {
                invalid: vec![
                    "aws-cdk-lib.aws_elasticloadbalancingv2.ApplicationProtocol.HTTP".to_owned(),
                ],
                valid: Vec::new(),
            }),
            ..Default::default()
        }),
    )
    .with_silent()
    .with_position(position);

    if let Some(node) = http_protocol.check(ctx, expr) {
        ctx.report_node(node, no_ssl_tls_message());
    } else {
        let missing_protocol =
            check_arguments(vec![no_ssl_tls_message()], true, &["protocol"], None)
                .with_silent()
                .with_position(position);
        if missing_protocol.check(ctx, expr).is_some() {
            let port_checker = check_arguments(
                vec![no_ssl_tls_message()],
                false,
                &["port"],
                Some(ValuesByType {
                    primitives: Some(PrimitiveValues {
                        invalid: sensitive_ports(),
                        valid: Vec::new(),
                        case_insensitive: false,
                    }),
                    ..Default::default()
                }),
            )
            .with_silent()
            .with_position(position);
            if let Some(port_node) = port_checker.check(ctx, expr) {
                ctx.report_node(port_node, no_ssl_tls_message());
            }
        }
    }
}

/// Shared body of the `NetworkLoadBalancer.addListener` and `NetworkListener` consumers.
/// `position: None` uses the default argument position (`OPTIONS_ARGUMENT_POSITION`, 2).
fn check_network_listener(
    invalid_protocols: &[&str],
    position: Option<usize>,
    ctx: &mut RuleContext<'_>,
    expr: P<Node>,
) {
    let apply_options = |checker: aws::Checker| {
        let checker = checker.with_silent();
        match position {
            Some(pos) => checker.with_position(pos),
            None => checker,
        }
    };

    let http_protocol = apply_options(check_arguments(
        vec![no_ssl_tls_message()],
        false,
        &["protocol"],
        Some(ValuesByType {
            fqns: Some(FqnValues {
                invalid: invalid_protocols.iter().copied().map(str::to_owned).collect(),
                valid: Vec::new(),
            }),
            ..Default::default()
        }),
    ));

    if let Some(node) = http_protocol.check(ctx, expr) {
        ctx.report_node(node, no_ssl_tls_message());
    } else {
        let missing_protocol =
            apply_options(check_arguments(vec![no_ssl_tls_message()], true, &["protocol"], None));
        if missing_protocol.check(ctx, expr).is_some() {
            let certificates_checker = apply_options(check_arguments(
                vec![no_ssl_tls_message()],
                true,
                &["certificates"],
                None,
            ));
            if let Some(cert_node) = certificates_checker.check(ctx, expr) {
                ctx.report_node(cert_node, no_ssl_tls_message());
            }
        }
    }
}

pub fn aws_rule() -> AwsCdkTemplate {
    static_template(vec![
        ConsumerEntry::new(
            "aws-cdk-lib.aws_elasticache.CfnReplicationGroup",
            new_consumer(
                check_arguments(
                    vec![replication_group_message()],
                    true,
                    &["transitEncryptionEnabled"],
                    Some(ValuesByType {
                        primitives: Some(PrimitiveValues {
                            invalid: vec![false.into()],
                            valid: Vec::new(),
                            case_insensitive: false,
                        }),
                        ..Default::default()
                    }),
                )
                .consumer(),
            ),
        ),
        ConsumerEntry::new(
            "aws-cdk-lib.aws_kinesis.Stream",
            new_consumer(
                check_arguments(
                    vec![stream_encryption_disabled_message()],
                    false,
                    &["encryption"],
                    Some(ValuesByType {
                        fqns: Some(FqnValues {
                            invalid: vec![
                                "aws_cdk_lib.aws_kinesis.StreamEncryption.UNENCRYPTED".to_owned(),
                            ],
                            valid: Vec::new(),
                        }),
                        ..Default::default()
                    }),
                )
                .consumer(),
            ),
        ),
        ConsumerEntry::new(
            "aws-cdk-lib.aws_kinesis.CfnStream",
            new_consumer(
                check_arguments(
                    vec![stream_encryption_disabled_message()],
                    true,
                    &["streamEncryption"],
                    None,
                )
                .consumer(),
            ),
        ),
        ConsumerEntry::new(
            "aws-cdk-lib.aws_elasticloadbalancing.LoadBalancer",
            Consumer {
                function_name: Some("addListener".to_owned()),
                methods: None,
                call_expression: Some(
                    check_arguments(
                        vec![no_ssl_tls_message()],
                        false,
                        &["externalProtocol"],
                        Some(ValuesByType {
                            fqns: Some(FqnValues {
                                invalid: load_balancing_protocols_invalid(),
                                valid: Vec::new(),
                            }),
                            ..Default::default()
                        }),
                    )
                    .with_position(0)
                    .call_consumer(),
                ),
                new_expression: Some(
                    check_arguments(
                        vec![no_ssl_tls_message()],
                        false,
                        &["listeners", "externalProtocol"],
                        Some(ValuesByType {
                            fqns: Some(FqnValues {
                                invalid: load_balancing_protocols_invalid(),
                                valid: Vec::new(),
                            }),
                            ..Default::default()
                        }),
                    )
                    .consumer(),
                ),
            },
        ),
        ConsumerEntry::new(
            "aws-cdk-lib.aws_elasticloadbalancing.CfnLoadBalancer",
            new_consumer(
                check_arguments(
                    vec![no_ssl_tls_message()],
                    false,
                    &["listeners", "protocol"],
                    Some(ValuesByType {
                        primitives: Some(PrimitiveValues {
                            invalid: vec!["tcp".into(), "http".into()],
                            valid: Vec::new(),
                            case_insensitive: true,
                        }),
                        ..Default::default()
                    }),
                )
                .consumer(),
            ),
        ),
        ConsumerEntry::new(
            "aws-cdk-lib.aws_elasticloadbalancingv2.ApplicationLoadBalancer",
            Consumer {
                function_name: Some("addListener".to_owned()),
                methods: None,
                call_expression: Some(Box::new(|ctx, expr, _| {
                    check_http_or_sensitive_port(1, ctx, expr);
                })),
                new_expression: None,
            },
        ),
        ConsumerEntry::new(
            "aws-cdk-lib.aws_elasticloadbalancingv2.ApplicationListener",
            new_consumer(|ctx, expr| check_http_or_sensitive_port(2, ctx, expr)),
        ),
        ConsumerEntry::new(
            "aws-cdk-lib.aws_elasticloadbalancingv2.NetworkLoadBalancer",
            Consumer {
                function_name: Some("addListener".to_owned()),
                methods: None,
                call_expression: Some(Box::new(|ctx, expr, _| {
                    check_network_listener(
                        &[
                            "aws-cdk-lib.aws_elasticloadbalancingv2.Protocol.HTTP",
                            "aws-cdk-lib.aws_elasticloadbalancingv2.Protocol.TCP",
                            "aws-cdk-lib.aws_elasticloadbalancingv2.Protocol.UDP",
                            "aws-cdk-lib.aws_elasticloadbalancingv2.Protocol.TCP_UDP",
                        ],
                        Some(1),
                        ctx,
                        expr,
                    );
                })),
                new_expression: None,
            },
        ),
        ConsumerEntry::new(
            "aws-cdk-lib.aws_elasticloadbalancingv2.NetworkListener",
            new_consumer(|ctx, expr| {
                check_network_listener(
                    &[
                        "aws-cdk-lib.aws_elasticloadbalancingv2.Protocol.TCP",
                        "aws-cdk-lib.aws_elasticloadbalancingv2.Protocol.UDP",
                        "aws-cdk-lib.aws_elasticloadbalancingv2.Protocol.TCP_UDP",
                    ],
                    None,
                    ctx,
                    expr,
                );
            }),
        ),
        ConsumerEntry::new(
            "aws-cdk-lib.aws_elasticloadbalancingv2.CfnListener",
            new_consumer(
                check_arguments(
                    vec![no_ssl_tls_message()],
                    false,
                    &["protocol"],
                    Some(ValuesByType {
                        primitives: Some(PrimitiveValues {
                            invalid: vec![
                                "HTTP".into(),
                                "TCP".into(),
                                "UDP".into(),
                                "TCP_UDP".into(),
                            ],
                            valid: Vec::new(),
                            case_insensitive: true,
                        }),
                        ..Default::default()
                    }),
                )
                .consumer(),
            ),
        ),
    ])
}
