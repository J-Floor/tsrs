//! `SonarJS`-derived rules ported from `J-Floor/tsgolint` (`cmd/tsgolint/sonar_rules.go`).
//!
//! Kept isolated from upstream `crate::rules` and `crate::registry` so upstream merges stay
//! conflict-free. Populated by parallel Batches 3–6 (see `PORT_MANIFEST.md`).

pub mod shared;

pub mod arguments_order;
pub mod array_callback_without_return;
pub mod class_name;
pub mod function_return_type;
pub mod index_of_compare_to_positive_number;
pub mod jsx_no_leaked_render;
pub mod no_async_constructor;
pub mod no_collection_size_mischeck;
pub mod no_empty_collection;
pub mod no_ignored_return;
pub mod no_in_misuse;
pub mod no_invariant_returns;
pub mod no_inverted_boolean_check;
pub mod no_redundant_optional;
pub mod no_selector_parameter;
pub mod no_unused_collection;
pub mod prefer_single_boolean_return;
pub mod prefer_while;
pub mod public_static_readonly;
pub mod reduce_initial_value;
pub mod updated_loop_counter;
pub mod use_type_alias;

use crate::payload::ConfiguredRule;
use crate::rule::Rule;

pub const SONAR_RULES: &[&str] = &[
    "arguments-order",
    "array-callback-without-return",
    "class-name",
    "function-return-type",
    "index-of-compare-to-positive-number",
    "jsx-no-leaked-render",
    "no-async-constructor",
    "no-collection-size-mischeck",
    "no-empty-collection",
    "no-ignored-return",
    "no-in-misuse",
    "no-invariant-returns",
    "no-inverted-boolean-check",
    "no-redundant-optional",
    "no-selector-parameter",
    "no-unused-collection",
    "prefer-single-boolean-return",
    "prefer-while",
    "public-static-readonly",
    "reduce-initial-value",
    "updated-loop-counter",
    "use-type-alias",
];

pub fn is_implemented(name: &str) -> bool {
    matches!(
        name,
        "arguments-order"
            | "array-callback-without-return"
            | "class-name"
            | "function-return-type"
            | "index-of-compare-to-positive-number"
            | "jsx-no-leaked-render"
            | "no-async-constructor"
            | "no-collection-size-mischeck"
            | "no-empty-collection"
            | "no-ignored-return"
            | "no-in-misuse"
            | "no-invariant-returns"
            | "no-inverted-boolean-check"
            | "no-redundant-optional"
            | "no-selector-parameter"
            | "no-unused-collection"
            | "prefer-single-boolean-return"
            | "prefer-while"
            | "public-static-readonly"
            | "reduce-initial-value"
            | "updated-loop-counter"
            | "use-type-alias"
    )
}

pub fn create_rule(config: &ConfiguredRule) -> Option<Result<Box<dyn Rule>, String>> {
    match config.name.as_str() {
        "arguments-order" => Some(Ok(Box::new(arguments_order::ArgumentsOrder))),
        "array-callback-without-return" => {
            Some(Ok(Box::new(array_callback_without_return::ArrayCallbackWithoutReturn)))
        }
        "class-name" => Some(Ok(Box::new(class_name::ClassName::new(&config.options)))),
        "function-return-type" => {
            Some(Ok(Box::new(function_return_type::FunctionReturnType::default())))
        }
        "index-of-compare-to-positive-number" => Some(Ok(Box::new(
            index_of_compare_to_positive_number::IndexOfCompareToPositiveNumber,
        ))),
        "jsx-no-leaked-render" => {
            Some(Ok(Box::new(jsx_no_leaked_render::JsxNoLeakedRender::default())))
        }
        "no-async-constructor" => {
            Some(Ok(Box::new(no_async_constructor::NoAsyncConstructor::default())))
        }
        "no-collection-size-mischeck" => {
            Some(Ok(Box::new(no_collection_size_mischeck::NoCollectionSizeMischeck)))
        }
        "no-empty-collection" => Some(Ok(Box::new(no_empty_collection::NoEmptyCollection))),
        "no-ignored-return" => Some(Ok(Box::new(no_ignored_return::NoIgnoredReturn))),
        "no-in-misuse" => Some(Ok(Box::new(no_in_misuse::NoInMisuse))),
        "no-invariant-returns" => {
            Some(Ok(Box::new(no_invariant_returns::NoInvariantReturns::default())))
        }
        "no-inverted-boolean-check" => {
            Some(Ok(Box::new(no_inverted_boolean_check::NoInvertedBooleanCheck)))
        }
        "no-redundant-optional" => {
            Some(Ok(Box::new(no_redundant_optional::NoRedundantOptional)))
        }
        "no-selector-parameter" => {
            Some(Ok(Box::new(no_selector_parameter::NoSelectorParameter::default())))
        }
        "no-unused-collection" => Some(Ok(Box::new(no_unused_collection::NoUnusedCollection))),
        "prefer-single-boolean-return" => {
            Some(Ok(Box::new(prefer_single_boolean_return::PreferSingleBooleanReturn)))
        }
        "prefer-while" => Some(Ok(Box::new(prefer_while::PreferWhile))),
        "public-static-readonly" => {
            Some(Ok(Box::new(public_static_readonly::PublicStaticReadonly::default())))
        }
        "reduce-initial-value" => Some(Ok(Box::new(reduce_initial_value::ReduceInitialValue))),
        "updated-loop-counter" => Some(Ok(Box::new(updated_loop_counter::UpdatedLoopCounter))),
        "use-type-alias" => Some(Ok(Box::new(use_type_alias::UseTypeAlias::default()))),
        _ => None,
    }
}
