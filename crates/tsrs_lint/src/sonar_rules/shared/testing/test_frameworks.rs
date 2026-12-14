//! Port of `internal/sonar/testing/test_frameworks.go`.

use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use crate::rule::RuleContext;
use crate::sonar_rules::shared as sonar;

use super::ava::{ava_extract_test_case, ava_get_test_declaration, ava_is_enabled};
use super::expect_call_chain::{is_call_node, is_member_expression};
use super::mocha::TestCase;

#[derive(Clone, Copy, Debug)]
pub struct FrameworkTestCase {
    pub test_case: TestCase,
    pub framework: &'static str,
}

#[derive(Clone, Debug)]
pub struct TestDeclaration {
    pub runs: bool,
    pub modifier: String,
    pub framework: &'static str,
    pub call: P<Node>,
}

impl TestDeclaration {
    pub fn get_test_case(&self, ctx: &mut RuleContext<'_>) -> Option<FrameworkTestCase> {
        let test_case = match self.framework {
            "ava" => ava_extract_test_case(ctx, self.call)?,
            _ => return None,
        };
        Some(FrameworkTestCase { test_case, framework: self.framework })
    }
}

#[derive(Clone, Debug)]
pub struct TestDeclarationLookup {
    ava_enabled: bool,
}

impl TestDeclarationLookup {
    pub fn lookup(&self, ctx: &mut RuleContext<'_>, call: P<Node>) -> Option<TestDeclaration> {
        if self.ava_enabled
            && let Some((runs, modifier)) = ava_get_test_declaration(ctx, call)
        {
            return Some(TestDeclaration { runs, modifier, framework: "ava", call });
        }
        None
    }
}

pub fn get_test_declaration_lookup(ctx: &mut RuleContext<'_>) -> Option<TestDeclarationLookup> {
    let ava_enabled = ava_is_enabled(ctx);
    if !ava_enabled {
        return None;
    }
    Some(TestDeclarationLookup { ava_enabled })
}

#[derive(Clone, Copy, Debug)]
pub struct SkippedTest {
    pub node: P<Node>,
    pub has_reason: bool,
    pub comment_target: Option<P<Node>>,
}

pub const TEST_FRAMEWORK_STRUCTURE_FUNCTIONS: &[&str] = &[
    // Test suites
    "describe",
    "context",
    "suite",
    // Test cases
    "it",
    "test",
    "specify",
    // Lifecycle hooks
    "before",
    "after",
    "beforeEach",
    "afterEach",
    "beforeAll",
    "afterAll",
    // Skipped tests (Mocha, Jest, Jasmine)
    "xdescribe",
    "xcontext",
    "xit",
    "xtest",
    // Focused tests (Mocha, Jest, Jasmine)
    "fdescribe",
    "fcontext",
    "fit",
    "ftest",
];

pub fn is_test_framework_call(node: P<Node>) -> bool {
    if !is_call_node(Some(node)) {
        return false;
    }
    let Some(callee) = sonar::callee(node) else {
        return false;
    };
    if callee.kind() == Kind::Identifier {
        return TEST_FRAMEWORK_STRUCTURE_FUNCTIONS.contains(&callee.text());
    }
    if is_member_expression(Some(callee))
        && let Some(object) = sonar::member_object(callee)
        && object.kind() == Kind::Identifier
    {
        return TEST_FRAMEWORK_STRUCTURE_FUNCTIONS.contains(&object.text());
    }
    false
}
