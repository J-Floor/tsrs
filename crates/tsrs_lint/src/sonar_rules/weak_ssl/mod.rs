//! Port of `SonarJS` rule `weak-ssl` (S4423) from `internal/rules/weak_ssl`.
//!
//! Merges the Node.js TLS/HTTPS library sub-rule (`lib_rule`) and the AWS CDK
//! sub-rule (`aws`).

mod aws;
mod lib_rule;

use tsrs_ast::Node;
use tsrs_core::P;

use crate::rule::{Listener, Rule, RuleContext};
use crate::sonar_rules::shared::aws::{MergedRule, merge_two_rules};

/// `SonarJS` `weak-ssl` (S4423) rule.
pub struct WeakSsl {
    inner: MergedRule,
}

impl WeakSsl {
    pub fn new() -> Self {
        Self { inner: merge_two_rules(lib_rule::WeakSslLib, aws::aws_rule()) }
    }
}

impl Default for WeakSsl {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WeakSsl {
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
