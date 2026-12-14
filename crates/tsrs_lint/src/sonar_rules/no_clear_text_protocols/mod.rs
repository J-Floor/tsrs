//! Port of `SonarJS` rule `no-clear-text-protocols` (S5332) from
//! `internal/rules/no_clear_text_protocols`.
//!
//! Merges the network-protocol library sub-rule (`lib_rule`) and the AWS CDK
//! sub-rule (`aws`).

mod aws;
pub mod exclusions;
mod lib_rule;

use tsrs_ast::Node;
use tsrs_core::P;

use crate::rule::{Listener, Rule, RuleContext};
use crate::sonar_rules::shared::aws::{MergedRule, merge_two_rules};

/// `SonarJS` `no-clear-text-protocols` (S5332) rule.
pub struct NoClearTextProtocols {
    inner: MergedRule,
}

impl NoClearTextProtocols {
    pub fn new() -> Self {
        Self { inner: merge_two_rules(lib_rule::NoClearTextProtocolsLib, aws::aws_rule()) }
    }
}

impl Default for NoClearTextProtocols {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NoClearTextProtocols {
    fn initialize(&mut self, context: &mut RuleContext<'_>) {
        self.inner.initialize(context);
    }

    fn listens_to(&self, listener: Listener) -> bool {
        self.inner.listens_to(listener)
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, context: &mut RuleContext<'_>) {
        self.inner.visit(listener, node, context);
    }
}
