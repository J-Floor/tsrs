//! `SonarJS`-derived rules ported from `J-Floor/tsgolint` (`cmd/tsgolint/sonar_rules.go`).
//!
//! Kept isolated from upstream `crate::rules` and `crate::registry` so upstream merges stay
//! conflict-free. Populated by parallel Batches 3–6 (see `PORT_MANIFEST.md`).

pub mod shared;

pub mod anchor_precedence;
pub mod arguments_order;
pub mod array_callback_without_return;
pub mod class_name;
pub mod concise_regex;
pub mod disabled_resource_integrity;
pub mod duplicates_in_character_class;
pub mod empty_string_repetition;
pub mod encryption_secure_mode;
pub mod existing_groups;
pub mod file_permissions;
pub mod function_return_type;
pub mod hardcoded_secret_signatures;
pub mod hashing;
pub mod index_of_compare_to_positive_number;
pub mod jsx_no_leaked_render;
pub mod link_with_target_blank;
pub mod links_identical_texts_different_targets;
pub mod no_async_constructor;
pub mod no_clear_text_protocols;
pub mod no_collection_size_mischeck;
pub mod no_empty_after_reluctant;
pub mod no_empty_alternatives;
pub mod no_empty_collection;
pub mod no_empty_group;
pub mod no_hardcoded_ip;
pub mod no_hardcoded_passwords;
pub mod no_hardcoded_secrets;
pub mod no_ignored_return;
pub mod no_in_misuse;
pub mod no_invariant_returns;
pub mod no_inverted_boolean_check;
pub mod no_os_command_from_path;
pub mod no_redundant_optional;
pub mod no_selector_parameter;
pub mod no_table_as_layout;
pub mod no_unused_collection;
pub mod no_weak_cipher;
pub mod no_weak_keys;
pub mod post_message;
pub mod prefer_single_boolean_return;
pub mod prefer_while;
pub mod pseudo_random;
pub mod public_static_readonly;
pub mod publicly_writable_directories;
pub mod reduce_initial_value;
pub mod regex_complexity;
pub mod review_blockchain_mnemonic;
pub mod single_char_in_character_classes;
pub mod single_character_alternation;
pub mod slow_regex;
pub mod sql_queries;
pub mod stateful_regex;
pub mod super_linear_regex;
pub mod table_header;
pub mod table_header_reference;
pub mod unverified_certificate;
pub mod unverified_hostname;
pub mod unused_named_groups;
pub mod updated_loop_counter;
pub mod use_type_alias;
pub mod weak_ssl;

use crate::payload::ConfiguredRule;
use crate::rule::Rule;

pub const SONAR_RULES: &[&str] = &[
    "anchor-precedence",
    "arguments-order",
    "array-callback-without-return",
    "class-name",
    "concise-regex",
    "disabled-resource-integrity",
    "duplicates-in-character-class",
    "empty-string-repetition",
    "encryption-secure-mode",
    "existing-groups",
    "file-permissions",
    "function-return-type",
    "hardcoded-secret-signatures",
    "hashing",
    "index-of-compare-to-positive-number",
    "jsx-no-leaked-render",
    "link-with-target-blank",
    "links-identical-texts-different-targets",
    "no-async-constructor",
    "no-clear-text-protocols",
    "no-collection-size-mischeck",
    "no-empty-after-reluctant",
    "no-empty-alternatives",
    "no-empty-collection",
    "no-empty-group",
    "no-hardcoded-ip",
    "no-hardcoded-passwords",
    "no-hardcoded-secrets",
    "no-ignored-return",
    "no-in-misuse",
    "no-invariant-returns",
    "no-inverted-boolean-check",
    "no-os-command-from-path",
    "no-redundant-optional",
    "no-selector-parameter",
    "no-table-as-layout",
    "no-unused-collection",
    "no-weak-cipher",
    "no-weak-keys",
    "post-message",
    "prefer-single-boolean-return",
    "prefer-while",
    "pseudo-random",
    "public-static-readonly",
    "publicly-writable-directories",
    "reduce-initial-value",
    "regex-complexity",
    "review-blockchain-mnemonic",
    "single-char-in-character-classes",
    "single-character-alternation",
    "slow-regex",
    "sql-queries",
    "stateful-regex",
    "super-linear-regex",
    "table-header",
    "table-header-reference",
    "unverified-certificate",
    "unverified-hostname",
    "unused-named-groups",
    "updated-loop-counter",
    "use-type-alias",
    "weak-ssl",
];

pub fn is_implemented(name: &str) -> bool {
    matches!(
        name,
        "anchor-precedence"
            | "arguments-order"
            | "array-callback-without-return"
            | "class-name"
            | "concise-regex"
            | "disabled-resource-integrity"
            | "duplicates-in-character-class"
            | "empty-string-repetition"
            | "encryption-secure-mode"
            | "existing-groups"
            | "file-permissions"
            | "function-return-type"
            | "hardcoded-secret-signatures"
            | "hashing"
            | "index-of-compare-to-positive-number"
            | "jsx-no-leaked-render"
            | "link-with-target-blank"
            | "links-identical-texts-different-targets"
            | "no-async-constructor"
            | "no-clear-text-protocols"
            | "no-collection-size-mischeck"
            | "no-empty-after-reluctant"
            | "no-empty-alternatives"
            | "no-empty-collection"
            | "no-empty-group"
            | "no-hardcoded-ip"
            | "no-hardcoded-passwords"
            | "no-hardcoded-secrets"
            | "no-ignored-return"
            | "no-in-misuse"
            | "no-invariant-returns"
            | "no-inverted-boolean-check"
            | "no-os-command-from-path"
            | "no-redundant-optional"
            | "no-selector-parameter"
            | "no-table-as-layout"
            | "no-unused-collection"
            | "no-weak-cipher"
            | "no-weak-keys"
            | "post-message"
            | "prefer-single-boolean-return"
            | "prefer-while"
            | "pseudo-random"
            | "public-static-readonly"
            | "publicly-writable-directories"
            | "reduce-initial-value"
            | "regex-complexity"
            | "review-blockchain-mnemonic"
            | "single-char-in-character-classes"
            | "single-character-alternation"
            | "slow-regex"
            | "sql-queries"
            | "stateful-regex"
            | "super-linear-regex"
            | "table-header"
            | "table-header-reference"
            | "unverified-certificate"
            | "unverified-hostname"
            | "unused-named-groups"
            | "updated-loop-counter"
            | "use-type-alias"
            | "weak-ssl"
    )
}

pub fn create_rule(config: &ConfiguredRule) -> Option<Result<Box<dyn Rule>, String>> {
    match config.name.as_str() {
        "anchor-precedence" => Some(Ok(Box::new(anchor_precedence::AnchorPrecedence))),
        "arguments-order" => Some(Ok(Box::new(arguments_order::ArgumentsOrder))),
        "array-callback-without-return" => {
            Some(Ok(Box::new(array_callback_without_return::ArrayCallbackWithoutReturn)))
        }
        "class-name" => Some(Ok(Box::new(class_name::ClassName::new(&config.options)))),
        "concise-regex" => Some(Ok(Box::new(concise_regex::ConciseRegex))),
        "disabled-resource-integrity" => {
            Some(Ok(Box::new(disabled_resource_integrity::DisabledResourceIntegrity)))
        }
        "duplicates-in-character-class" => {
            Some(Ok(Box::new(duplicates_in_character_class::DuplicatesInCharacterClass)))
        }
        "empty-string-repetition" => {
            Some(Ok(Box::new(empty_string_repetition::EmptyStringRepetition)))
        }
        "encryption-secure-mode" => {
            Some(Ok(Box::new(encryption_secure_mode::EncryptionSecureMode)))
        }
        "existing-groups" => Some(Ok(Box::new(existing_groups::ExistingGroups))),
        "file-permissions" => Some(Ok(Box::new(file_permissions::FilePermissions))),
        "function-return-type" => {
            Some(Ok(Box::new(function_return_type::FunctionReturnType::default())))
        }
        "hardcoded-secret-signatures" => {
            Some(Ok(Box::new(hardcoded_secret_signatures::HardcodedSecretSignatures)))
        }
        "hashing" => Some(Ok(Box::new(hashing::Hashing))),
        "index-of-compare-to-positive-number" => Some(Ok(Box::new(
            index_of_compare_to_positive_number::IndexOfCompareToPositiveNumber,
        ))),
        "jsx-no-leaked-render" => {
            Some(Ok(Box::new(jsx_no_leaked_render::JsxNoLeakedRender::default())))
        }
        "link-with-target-blank" => {
            Some(Ok(Box::new(link_with_target_blank::LinkWithTargetBlank)))
        }
        "links-identical-texts-different-targets" => Some(Ok(Box::new(
            links_identical_texts_different_targets::LinksIdenticalTextsDifferentTargets::default(),
        ))),
        "no-async-constructor" => {
            Some(Ok(Box::new(no_async_constructor::NoAsyncConstructor::default())))
        }
        "no-clear-text-protocols" => {
            Some(Ok(Box::new(no_clear_text_protocols::NoClearTextProtocols::default())))
        }
        "no-collection-size-mischeck" => {
            Some(Ok(Box::new(no_collection_size_mischeck::NoCollectionSizeMischeck)))
        }
        "no-empty-after-reluctant" => {
            Some(Ok(Box::new(no_empty_after_reluctant::NoEmptyAfterReluctant)))
        }
        "no-empty-alternatives" => Some(Ok(Box::new(no_empty_alternatives::NoEmptyAlternatives))),
        "no-empty-collection" => Some(Ok(Box::new(no_empty_collection::NoEmptyCollection))),
        "no-empty-group" => Some(Ok(Box::new(no_empty_group::NoEmptyGroup))),
        "no-hardcoded-ip" => Some(Ok(Box::new(no_hardcoded_ip::NoHardcodedIp))),
        "no-hardcoded-passwords" => {
            Some(Ok(Box::new(no_hardcoded_passwords::NoHardcodedPasswords::new(&config.options))))
        }
        "no-hardcoded-secrets" => {
            Some(Ok(Box::new(no_hardcoded_secrets::NoHardcodedSecrets::new(&config.options))))
        }
        "no-ignored-return" => Some(Ok(Box::new(no_ignored_return::NoIgnoredReturn))),
        "no-in-misuse" => Some(Ok(Box::new(no_in_misuse::NoInMisuse))),
        "no-invariant-returns" => {
            Some(Ok(Box::new(no_invariant_returns::NoInvariantReturns::default())))
        }
        "no-inverted-boolean-check" => {
            Some(Ok(Box::new(no_inverted_boolean_check::NoInvertedBooleanCheck)))
        }
        "no-os-command-from-path" => {
            Some(Ok(Box::new(no_os_command_from_path::NoOsCommandFromPath)))
        }
        "no-redundant-optional" => {
            Some(Ok(Box::new(no_redundant_optional::NoRedundantOptional)))
        }
        "no-selector-parameter" => {
            Some(Ok(Box::new(no_selector_parameter::NoSelectorParameter::default())))
        }
        "no-table-as-layout" => Some(Ok(Box::new(no_table_as_layout::NoTableAsLayout))),
        "no-unused-collection" => Some(Ok(Box::new(no_unused_collection::NoUnusedCollection))),
        "no-weak-cipher" => Some(Ok(Box::new(no_weak_cipher::NoWeakCipher))),
        "no-weak-keys" => Some(Ok(Box::new(no_weak_keys::NoWeakKeys))),
        "post-message" => Some(Ok(Box::new(post_message::PostMessage))),
        "prefer-single-boolean-return" => {
            Some(Ok(Box::new(prefer_single_boolean_return::PreferSingleBooleanReturn)))
        }
        "prefer-while" => Some(Ok(Box::new(prefer_while::PreferWhile))),
        "pseudo-random" => Some(Ok(Box::new(pseudo_random::PseudoRandom::default()))),
        "public-static-readonly" => {
            Some(Ok(Box::new(public_static_readonly::PublicStaticReadonly::default())))
        }
        "publicly-writable-directories" => {
            Some(Ok(Box::new(publicly_writable_directories::PubliclyWritableDirectories)))
        }
        "reduce-initial-value" => Some(Ok(Box::new(reduce_initial_value::ReduceInitialValue))),
        "regex-complexity" => {
            Some(Ok(Box::new(regex_complexity::RegexComplexity::new(&config.options))))
        }
        "review-blockchain-mnemonic" => {
            Some(Ok(Box::new(review_blockchain_mnemonic::ReviewBlockchainMnemonic::default())))
        }
        "single-char-in-character-classes" => {
            Some(Ok(Box::new(single_char_in_character_classes::SingleCharInCharacterClasses)))
        }
        "single-character-alternation" => {
            Some(Ok(Box::new(single_character_alternation::SingleCharacterAlternation)))
        }
        "slow-regex" => Some(Ok(Box::new(slow_regex::SlowRegex))),
        "sql-queries" => Some(Ok(Box::new(sql_queries::SqlQueries))),
        "stateful-regex" => Some(Ok(Box::new(stateful_regex::StatefulRegex::default()))),
        "super-linear-regex" => Some(Ok(Box::new(super_linear_regex::SuperLinearRegex))),
        "table-header" => Some(Ok(Box::new(table_header::TableHeader))),
        "table-header-reference" => {
            Some(Ok(Box::new(table_header_reference::TableHeaderReference)))
        }
        "unverified-certificate" => {
            Some(Ok(Box::new(unverified_certificate::UnverifiedCertificate)))
        }
        "unverified-hostname" => Some(Ok(Box::new(unverified_hostname::UnverifiedHostname))),
        "unused-named-groups" => {
            Some(Ok(Box::new(unused_named_groups::UnusedNamedGroups::default())))
        }
        "updated-loop-counter" => Some(Ok(Box::new(updated_loop_counter::UpdatedLoopCounter))),
        "use-type-alias" => Some(Ok(Box::new(use_type_alias::UseTypeAlias::default()))),
        "weak-ssl" => Some(Ok(Box::new(weak_ssl::WeakSsl::default()))),
        _ => None,
    }
}
