//! SonarJS-derived rules ported from `J-Floor/tsgolint` (`cmd/tsgolint/sonar_rules.go`).
//!
//! Kept isolated from upstream `crate::rules` and `crate::registry` so upstream merges stay
//! conflict-free. Populated by parallel Batches 3–6 (see `PORT_MANIFEST.md`).

use crate::payload::ConfiguredRule;
use crate::rule::Rule;

pub const SONAR_RULES: &[&str] = &[];

pub fn is_implemented(name: &str) -> bool {
    let _ = name;
    false
}

pub fn create_rule(config: &ConfiguredRule) -> Option<Result<Box<dyn Rule>, String>> {
    let _ = config;
    None
}
