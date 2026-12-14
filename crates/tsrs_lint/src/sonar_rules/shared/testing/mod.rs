//! Port of `SonarJS` `internal/sonar/testing`.

pub mod assertion_detection;
pub mod assertion_frameworks;
pub mod assertions;
pub mod assertions_chai;
pub mod assertions_cypress;
pub mod ava;
pub mod expect_call_chain;
pub mod mocha;
pub mod mocha_style;
pub mod node_test;
pub mod other_frameworks;
pub mod supertest;
pub mod test_frameworks;

pub use assertion_detection::*;
pub use assertion_frameworks::*;
pub use assertions::*;
pub use ava::{
    ava_extract_test_case, ava_get_async_assertion_node, ava_get_test_declaration, ava_is_assertion,
    ava_is_enabled,
};
pub use expect_call_chain::{
    CallChain, CallChainSegment, collect_call_chain, unwrap_chain_expression,
    unwrap_chain_expression_opt,
};
pub use mocha::*;
pub use mocha_style::*;
pub use node_test::{node_test_get_skipped_tests, node_test_is_assertion};
pub use other_frameworks::{
    VITEST_TYPE_LEVEL_ROOTS, aws_cdk_is_assertion, chai_is_assertion, cypress_chain_starts_with_cy,
    cypress_is_assertion, playwright_is_describe, playwright_is_expect_fqn,
    playwright_is_skipped_test, sinon_is_assertion, uvu_is_assertion, vitest_is_assertion,
    vitest_is_skipped_test,
};
pub use supertest::supertest_is_assertion;
pub use test_frameworks::*;
