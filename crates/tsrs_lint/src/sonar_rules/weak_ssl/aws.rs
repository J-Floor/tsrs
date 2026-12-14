//! AWS CDK sub-rule for `weak-ssl` (S4423),
//! ported from `internal/rules/weak_ssl/rule_aws.go`
//! (`SonarJS` `rules/S4423/rule.aws.ts`).

use crate::protocol::RuleMessage;
use crate::sonar_rules::shared::aws::{
    AwsCdkTemplate, Consumer, ConsumerEntry, FqnValues, PrimitiveValues, ValuesByType,
    check_arguments, static_template,
};

fn enforce_tls12_message() -> RuleMessage {
    RuleMessage {
        id: "enforceTLS12".to_owned(),
        description: "Change this code to enforce TLS 1.2 or above.".to_owned(),
        help: String::new(),
    }
}

fn aws_api_gateway_message() -> RuleMessage {
    RuleMessage {
        id: "AWSApiGateway".to_owned(),
        description: "Change this code to enforce TLS 1.2 or above.".to_owned(),
        help: String::new(),
    }
}

fn aws_open_elastic_search_message() -> RuleMessage {
    RuleMessage {
        id: "AWSOpenElasticSearch".to_owned(),
        description: r#"Omitting "tlsSecurityPolicy" enables a deprecated version of TLS. Set it to enforce TLS 1.2 or above."#.to_owned(),
        help: String::new(),
    }
}

pub fn aws_rule() -> AwsCdkTemplate {
    static_template(vec![
        ConsumerEntry::new(
            "aws_cdk_lib.aws_apigateway.CfnDomainName",
            Consumer {
                new_expression: Some(
                    check_arguments(
                        vec![aws_api_gateway_message()],
                        true,
                        &["securityPolicy"],
                        Some(ValuesByType {
                            primitives: Some(PrimitiveValues {
                                valid: vec!["TLS_1_2".into()],
                                ..Default::default()
                            }),
                            ..Default::default()
                        }),
                    )
                    .consumer(),
                ),
                ..Default::default()
            },
        ),
        ConsumerEntry::new(
            "aws_cdk_lib.aws_apigateway.DomainName",
            Consumer {
                new_expression: Some(
                    check_arguments(
                        vec![aws_api_gateway_message()],
                        false,
                        &["securityPolicy"],
                        Some(ValuesByType {
                            fqns: Some(FqnValues {
                                valid: vec![
                                    "aws_cdk_lib.aws_apigateway.SecurityPolicy.TLS_1_2".to_owned(),
                                ],
                                invalid: Vec::new(),
                            }),
                            ..Default::default()
                        }),
                    )
                    .consumer(),
                ),
                ..Default::default()
            },
        ),
        ConsumerEntry::new(
            "aws_cdk_lib.aws_elasticsearch.CfnDomain",
            Consumer {
                new_expression: Some(
                    check_arguments(
                        vec![aws_open_elastic_search_message(), enforce_tls12_message()],
                        true,
                        &["domainEndpointOptions", "tlsSecurityPolicy"],
                        Some(ValuesByType {
                            primitives: Some(PrimitiveValues {
                                valid: vec![
                                    "Policy-Min-TLS-1-2-2019-07".into(),
                                    "Policy-Min-TLS-1-2-PFS-2023-10".into(),
                                ],
                                ..Default::default()
                            }),
                            ..Default::default()
                        }),
                    )
                    .consumer(),
                ),
                ..Default::default()
            },
        ),
        ConsumerEntry::new(
            "aws_cdk_lib.aws_opensearchservice.Domain",
            Consumer {
                new_expression: Some(
                    check_arguments(
                        vec![aws_open_elastic_search_message(), enforce_tls12_message()],
                        true,
                        &["tlsSecurityPolicy"],
                        Some(ValuesByType {
                            fqns: Some(FqnValues {
                                valid: vec![
                                    "aws_cdk_lib.aws_opensearchservice.TLSSecurityPolicy.TLS_1_2"
                                        .to_owned(),
                                    "aws_cdk_lib.aws_opensearchservice.TLSSecurityPolicy.TLS_1_2_PFS"
                                        .to_owned(),
                                ],
                                invalid: Vec::new(),
                            }),
                            ..Default::default()
                        }),
                    )
                    .consumer(),
                ),
                ..Default::default()
            },
        ),
        ConsumerEntry::new(
            "aws_cdk_lib.aws_opensearchservice.CfnDomain",
            Consumer {
                new_expression: Some(
                    check_arguments(
                        vec![aws_open_elastic_search_message(), enforce_tls12_message()],
                        true,
                        &["domainEndpointOptions", "tlsSecurityPolicy"],
                        Some(ValuesByType {
                            primitives: Some(PrimitiveValues {
                                valid: vec![
                                    "Policy-Min-TLS-1-2-2019-07".into(),
                                    "Policy-Min-TLS-1-2-PFS-2023-10".into(),
                                ],
                                ..Default::default()
                            }),
                            ..Default::default()
                        }),
                    )
                    .consumer(),
                ),
                ..Default::default()
            },
        ),
        ConsumerEntry::new(
            "aws_cdk_lib.aws_elasticsearch.Domain",
            Consumer {
                new_expression: Some(
                    check_arguments(
                        vec![aws_open_elastic_search_message(), enforce_tls12_message()],
                        true,
                        &["tlsSecurityPolicy"],
                        Some(ValuesByType {
                            fqns: Some(FqnValues {
                                valid: vec![
                                    "aws_cdk_lib.aws_elasticsearch.TLSSecurityPolicy.TLS_1_2"
                                        .to_owned(),
                                    "aws_cdk_lib.aws_elasticsearch.TLSSecurityPolicy.TLS_1_2_PFS"
                                        .to_owned(),
                                ],
                                invalid: Vec::new(),
                            }),
                            ..Default::default()
                        }),
                    )
                    .consumer(),
                ),
                ..Default::default()
            },
        ),
    ])
}
