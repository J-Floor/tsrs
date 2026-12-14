//! J-OS custom rules ported from `J-Floor/tsgolint` (`cmd/tsgolint/jos_rules.go`).
//!
//! Kept isolated from upstream `crate::rules` and `crate::registry` so upstream merges stay
//! conflict-free.

pub mod must_use_result;
pub mod no_throw;
pub mod no_try;

use crate::payload::ConfiguredRule;
use crate::rule::Rule;

pub const JOS_RULES: &[&str] = &["must-use-result", "no-throw", "no-try"];

pub fn is_implemented(name: &str) -> bool {
    matches!(name, "must-use-result" | "no-throw" | "no-try")
}

pub fn create_rule(config: &ConfiguredRule) -> Option<Result<Box<dyn Rule>, String>> {
    match config.name.as_str() {
        "must-use-result" => Some(
            must_use_result::MustUseResult::new(&config.options)
                .map(|rule| Box::new(rule) as Box<dyn Rule>),
        ),
        "no-throw" => Some(Ok(Box::new(no_throw::NoThrow))),
        "no-try" => Some(Ok(Box::new(no_try::NoTry))),
        _ => None,
    }
}
