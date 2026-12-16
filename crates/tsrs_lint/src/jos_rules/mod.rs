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
pub mod solid_components_return_once;
pub mod solid_no_destructure;
pub mod solid_no_innerhtml;
pub mod solid_prefer_for;
pub mod solid_prefer_show;
pub mod solid_reactivity;
pub mod solid_validate_jsx_nesting;
pub mod unicorn_consistent_boolean_name;
pub mod unicorn_name_replacements;
pub mod unicorn_no_break_in_nested_loop;
pub mod unicorn_no_declarations_before_early_exit;
pub mod unicorn_no_unreadable_for_of_expression;
pub mod unicorn_prefer_combined_guards;
pub mod unicorn_prefer_early_return;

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
    "solid-components-return-once",
    "solid-no-destructure",
    "solid-no-innerhtml",
    "solid-prefer-for",
    "solid-prefer-show",
    "solid-reactivity",
    "solid-validate-jsx-nesting",
    "unicorn-consistent-boolean-name",
    "unicorn-name-replacements",
    "unicorn-no-break-in-nested-loop",
    "unicorn-no-declarations-before-early-exit",
    "unicorn-no-unreadable-for-of-expression",
    "unicorn-prefer-combined-guards",
    "unicorn-prefer-early-return",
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
            | "solid-components-return-once"
            | "solid-no-destructure"
            | "solid-no-innerhtml"
            | "solid-prefer-for"
            | "solid-prefer-show"
            | "solid-reactivity"
            | "solid-validate-jsx-nesting"
            | "unicorn-consistent-boolean-name"
            | "unicorn-name-replacements"
            | "unicorn-no-break-in-nested-loop"
            | "unicorn-no-declarations-before-early-exit"
            | "unicorn-no-unreadable-for-of-expression"
            | "unicorn-prefer-combined-guards"
            | "unicorn-prefer-early-return"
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
        "require-disable-reason" => {
            Some(Ok(Box::new(require_disable_reason::RequireDisableReason)))
        }
        "solid-components-return-once" => {
            Some(Ok(Box::new(solid_components_return_once::SolidComponentsReturnOnce::default())))
        }
        "solid-no-destructure" => Some(
            solid_no_destructure::SolidNoDestructure::new(&config.options)
                .map(|rule| Box::new(rule) as Box<dyn Rule>),
        ),
        "solid-no-innerhtml" => Some(
            solid_no_innerhtml::SolidNoInnerhtml::new(&config.options)
                .map(|rule| Box::new(rule) as Box<dyn Rule>),
        ),
        "solid-prefer-for" => Some(
            solid_prefer_for::SolidPreferFor::new(&config.options)
                .map(|rule| Box::new(rule) as Box<dyn Rule>),
        ),
        "solid-prefer-show" => Some(Ok(Box::new(solid_prefer_show::SolidPreferShow))),
        "solid-reactivity" => Some(
            solid_reactivity::SolidReactivity::new(&config.options)
                .map(|rule| Box::new(rule) as Box<dyn Rule>),
        ),
        "solid-validate-jsx-nesting" => {
            Some(Ok(Box::new(solid_validate_jsx_nesting::SolidValidateJsxNesting)))
        }
        "unicorn-consistent-boolean-name" => Some(
            unicorn_consistent_boolean_name::UnicornConsistentBooleanName::new(&config.options)
                .map(|rule| Box::new(rule) as Box<dyn Rule>),
        ),
        "unicorn-name-replacements" => Some(
            unicorn_name_replacements::UnicornNameReplacements::new(&config.options)
                .map(|rule| Box::new(rule) as Box<dyn Rule>),
        ),
        "unicorn-no-break-in-nested-loop" => Some(
            unicorn_no_break_in_nested_loop::UnicornNoBreakInNestedLoop::new(&config.options)
                .map(|rule| Box::new(rule) as Box<dyn Rule>),
        ),
        "unicorn-no-declarations-before-early-exit" => Some(Ok(Box::new(
            unicorn_no_declarations_before_early_exit::UnicornNoDeclarationsBeforeEarlyExit,
        ))),
        "unicorn-no-unreadable-for-of-expression" => Some(Ok(Box::new(
            unicorn_no_unreadable_for_of_expression::UnicornNoUnreadableForOfExpression,
        ))),
        "unicorn-prefer-combined-guards" => Some(
            unicorn_prefer_combined_guards::UnicornPreferCombinedGuards::new(&config.options)
                .map(|rule| Box::new(rule) as Box<dyn Rule>),
        ),
        "unicorn-prefer-early-return" => Some(
            unicorn_prefer_early_return::UnicornPreferEarlyReturn::new(&config.options)
                .map(|rule| Box::new(rule) as Box<dyn Rule>),
        ),
        _ => None,
    }
}
