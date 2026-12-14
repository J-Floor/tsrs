//! J-OS custom rules ported from `J-Floor/tsgolint` (`cmd/tsgolint/jos_rules.go`).
//!
//! Kept isolated from upstream `crate::rules` and `crate::registry` so upstream merges stay
//! conflict-free.

pub mod shared;

pub mod ambient_in_dts;
pub mod boundaries_dependencies;
pub mod boundaries_no_unknown_files;
pub mod compat;
mod compat_table;
pub mod disable_enable_pair;
pub mod gated_endpoints;
pub mod must_use_result;
pub mod no_backend_id_access;
pub mod no_cast_to_object;
pub mod no_client_transactions;
pub mod no_collect_in_mutation;
pub mod no_data_morph_attribute;
pub mod no_domain_decisions;
pub mod no_inline_style;
pub mod no_promise_reject;
pub mod no_throw;
pub mod no_try;
pub mod require_disable_reason;

use crate::payload::ConfiguredRule;
use crate::rule::Rule;

pub const JOS_RULES: &[&str] = &[
    "ambient-in-dts",
    "boundaries-dependencies",
    "boundaries-no-unknown-files",
    "compat",
    "disable-enable-pair",
    "gated-endpoints",
    "must-use-result",
    "no-backend-id-access",
    "no-cast-to-object",
    "no-client-transactions",
    "no-collect-in-mutation",
    "no-data-morph-attribute",
    "no-domain-decisions",
    "no-inline-style",
    "no-promise-reject",
    "no-throw",
    "no-try",
    "require-disable-reason",
];

pub fn is_implemented(name: &str) -> bool {
    matches!(
        name,
        "ambient-in-dts"
            | "boundaries-dependencies"
            | "boundaries-no-unknown-files"
            | "compat"
            | "disable-enable-pair"
            | "gated-endpoints"
            | "must-use-result"
            | "no-backend-id-access"
            | "no-cast-to-object"
            | "no-client-transactions"
            | "no-collect-in-mutation"
            | "no-data-morph-attribute"
            | "no-domain-decisions"
            | "no-inline-style"
            | "no-promise-reject"
            | "no-throw"
            | "no-try"
            | "require-disable-reason"
    )
}

pub fn create_rule(config: &ConfiguredRule) -> Option<Result<Box<dyn Rule>, String>> {
    match config.name.as_str() {
        "ambient-in-dts" => Some(Ok(Box::new(ambient_in_dts::AmbientInDts::default()))),
        "boundaries-dependencies" => Some(
            boundaries_dependencies::BoundariesDependencies::new(&config.options)
                .map(|rule| Box::new(rule) as Box<dyn Rule>),
        ),
        "boundaries-no-unknown-files" => Some(
            boundaries_no_unknown_files::BoundariesNoUnknownFiles::new(&config.options)
                .map(|rule| Box::new(rule) as Box<dyn Rule>),
        ),
        "compat" => Some(Ok(Box::new(compat::Compat::new(&config.options)))),
        "disable-enable-pair" => Some(
            disable_enable_pair::DisableEnablePair::new(&config.options)
                .map(|rule| Box::new(rule) as Box<dyn Rule>),
        ),
        "gated-endpoints" => Some(
            gated_endpoints::GatedEndpoints::new(&config.options)
                .map(|rule| Box::new(rule) as Box<dyn Rule>),
        ),
        "must-use-result" => Some(
            must_use_result::MustUseResult::new(&config.options)
                .map(|rule| Box::new(rule) as Box<dyn Rule>),
        ),
        "no-backend-id-access" => Some(Ok(Box::new(no_backend_id_access::NoBackendIdAccess))),
        "no-cast-to-object" => Some(Ok(Box::new(no_cast_to_object::NoCastToObject))),
        "no-client-transactions" => Some(
            no_client_transactions::NoClientTransactions::new(&config.options)
                .map(|rule| Box::new(rule) as Box<dyn Rule>),
        ),
        "no-collect-in-mutation" => Some(
            no_collect_in_mutation::NoCollectInMutation::new(&config.options)
                .map(|rule| Box::new(rule) as Box<dyn Rule>),
        ),
        "no-data-morph-attribute" => {
            Some(Ok(Box::new(no_data_morph_attribute::NoDataMorphAttribute)))
        }
        "no-domain-decisions" => Some(
            no_domain_decisions::NoDomainDecisions::new(&config.options)
                .map(|rule| Box::new(rule) as Box<dyn Rule>),
        ),
        "no-inline-style" => Some(Ok(Box::new(no_inline_style::NoInlineStyle::default()))),
        "no-promise-reject" => Some(Ok(Box::new(no_promise_reject::NoPromiseReject))),
        "no-throw" => Some(Ok(Box::new(no_throw::NoThrow))),
        "no-try" => Some(Ok(Box::new(no_try::NoTry))),
        "require-disable-reason" => Some(Ok(Box::new(require_disable_reason::RequireDisableReason))),
        _ => None,
    }
}
