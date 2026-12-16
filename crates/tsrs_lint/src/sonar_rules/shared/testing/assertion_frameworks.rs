//! Port of `internal/sonar/testing/assertion_frameworks.go`.

use rustc_hash::FxHashSet;
use tsrs_ast::Node;
use tsrs_core::P;

use crate::rule::RuleContext;
use crate::sonar_rules::shared as sonar;

use super::assertion_detection::{is_global_expect_assertion, is_node_assert_assertion};
use super::ava::ava_is_assertion;
use super::expect_call_chain::is_call_node;
use super::node_test::node_test_is_assertion;
use super::other_frameworks::{
    aws_cdk_is_assertion, chai_is_assertion, cypress_is_assertion, sinon_is_assertion,
    uvu_is_assertion, vitest_is_assertion,
};
use super::supertest::supertest_is_assertion;
use super::test_frameworks::FrameworkTestCase;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AssertionFramework {
    Ava,
    Angular,
    Chai,
    Sinon,
    Supertest,
    NodeAssert,
    NodeTest,
    Uvu,
    Vitest,
    Cypress,
    GlobalExpect,
    AwsCdk,
}

struct AssertionFrameworkDefinition {
    key: AssertionFramework,
    imports: &'static [&'static str],
    dependencies: &'static [&'static str],
    is_assertion: fn(&mut RuleContext<'_>, P<Node>, Option<&FrameworkTestCase>) -> bool,
}

fn check_angular(_: &mut RuleContext<'_>, _: P<Node>, _: Option<&FrameworkTestCase>) -> bool {
    false
}
fn check_chai(ctx: &mut RuleContext<'_>, node: P<Node>, _: Option<&FrameworkTestCase>) -> bool {
    chai_is_assertion(ctx, node)
}
fn check_sinon(ctx: &mut RuleContext<'_>, node: P<Node>, _: Option<&FrameworkTestCase>) -> bool {
    sinon_is_assertion(ctx, node)
}
fn check_supertest(
    ctx: &mut RuleContext<'_>,
    node: P<Node>,
    _: Option<&FrameworkTestCase>,
) -> bool {
    supertest_is_assertion(ctx, node)
}
fn check_node_assert(
    ctx: &mut RuleContext<'_>,
    node: P<Node>,
    _: Option<&FrameworkTestCase>,
) -> bool {
    is_node_assert_assertion(ctx, node)
}
fn check_node_test(
    ctx: &mut RuleContext<'_>,
    node: P<Node>,
    _: Option<&FrameworkTestCase>,
) -> bool {
    node_test_is_assertion(ctx, node)
}
fn check_uvu(ctx: &mut RuleContext<'_>, node: P<Node>, _: Option<&FrameworkTestCase>) -> bool {
    uvu_is_assertion(ctx, node)
}
fn check_vitest(ctx: &mut RuleContext<'_>, node: P<Node>, _: Option<&FrameworkTestCase>) -> bool {
    vitest_is_assertion(ctx, node)
}
fn check_cypress(ctx: &mut RuleContext<'_>, node: P<Node>, _: Option<&FrameworkTestCase>) -> bool {
    cypress_is_assertion(ctx, node)
}
fn check_global_expect(
    ctx: &mut RuleContext<'_>,
    node: P<Node>,
    _: Option<&FrameworkTestCase>,
) -> bool {
    is_call_node(Some(node)) && is_global_expect_assertion(ctx, node)
}
fn check_aws_cdk(ctx: &mut RuleContext<'_>, node: P<Node>, _: Option<&FrameworkTestCase>) -> bool {
    aws_cdk_is_assertion(ctx, node)
}

const ASSERTION_FRAMEWORKS: &[AssertionFrameworkDefinition] = &[
    AssertionFrameworkDefinition {
        key: AssertionFramework::Ava,
        imports: &[],
        dependencies: &[],
        is_assertion: ava_is_assertion,
    },
    AssertionFrameworkDefinition {
        key: AssertionFramework::Angular,
        imports: &["@angular/common/http/testing"],
        dependencies: &[],
        is_assertion: check_angular,
    },
    AssertionFrameworkDefinition {
        key: AssertionFramework::Chai,
        imports: &["chai"],
        dependencies: &[],
        is_assertion: check_chai,
    },
    AssertionFrameworkDefinition {
        key: AssertionFramework::Sinon,
        imports: &["sinon"],
        dependencies: &[],
        is_assertion: check_sinon,
    },
    AssertionFrameworkDefinition {
        key: AssertionFramework::Supertest,
        imports: &["supertest"],
        dependencies: &[],
        is_assertion: check_supertest,
    },
    AssertionFrameworkDefinition {
        key: AssertionFramework::NodeAssert,
        imports: &["assert", "assert/strict", "node:assert", "node:assert/strict"],
        dependencies: &[],
        is_assertion: check_node_assert,
    },
    AssertionFrameworkDefinition {
        key: AssertionFramework::NodeTest,
        imports: &[],
        dependencies: &[],
        is_assertion: check_node_test,
    },
    AssertionFrameworkDefinition {
        key: AssertionFramework::Uvu,
        imports: &["uvu/assert"],
        dependencies: &[],
        is_assertion: check_uvu,
    },
    AssertionFrameworkDefinition {
        key: AssertionFramework::Vitest,
        imports: &["vitest", "vitest/node"],
        dependencies: &[],
        is_assertion: check_vitest,
    },
    AssertionFrameworkDefinition {
        key: AssertionFramework::Cypress,
        imports: &[],
        dependencies: &["cypress"],
        is_assertion: check_cypress,
    },
    AssertionFrameworkDefinition {
        key: AssertionFramework::GlobalExpect,
        imports: &["bun:test", "@playwright/test"],
        dependencies: &["jasmine", "jest", "cypress", "@playwright/test"],
        is_assertion: check_global_expect,
    },
    AssertionFrameworkDefinition {
        key: AssertionFramework::AwsCdk,
        imports: &["aws-cdk-lib/assertions"],
        dependencies: &[],
        is_assertion: check_aws_cdk,
    },
];

pub type AssertionEvidenceProfile = FxHashSet<AssertionFramework>;

pub fn all_assertion_frameworks() -> AssertionEvidenceProfile {
    ASSERTION_FRAMEWORKS.iter().map(|f| f.key).collect()
}

pub fn has_assertion_evidence_source(
    ctx: &mut RuleContext<'_>,
    profile: &AssertionEvidenceProfile,
) -> bool {
    let mut imports = Vec::new();
    let mut dependencies = Vec::new();
    for framework in ASSERTION_FRAMEWORKS {
        if profile.contains(&framework.key) {
            imports.extend_from_slice(framework.imports);
            dependencies.extend_from_slice(framework.dependencies);
        }
    }
    sonar::imports_or_depends_on_module(ctx, &imports, &dependencies)
}

pub fn is_assertion_evidence(
    ctx: &mut RuleContext<'_>,
    node: P<Node>,
    profile: &AssertionEvidenceProfile,
    test_case: Option<&FrameworkTestCase>,
) -> bool {
    for framework in ASSERTION_FRAMEWORKS {
        if profile.contains(&framework.key) && (framework.is_assertion)(ctx, node, test_case) {
            return true;
        }
    }
    false
}
