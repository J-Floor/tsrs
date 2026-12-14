//! Port of `internal/sonar/testing/mocha.go`.

use tsrs_ast::Node;
use tsrs_core::P;

use crate::sonar_rules::shared as sonar;

use super::expect_call_chain::{is_call_node, is_member_expression};

const LIFECYCLE_HOOK_CONSTRUCTS: &[&str] =
    &["before", "after", "beforeAll", "afterAll", "beforeEach", "afterEach"];

const TEST_CONSTRUCTS: &[&str] = &[
    "describe",
    "context",
    "it",
    "specify",
    "before",
    "after",
    "beforeAll",
    "afterAll",
    "beforeEach",
    "afterEach",
];

const TEST_CASE_CONSTRUCTS: &[&str] = &["it", "specify", "test"];

#[derive(Clone, Copy, Debug)]
pub struct TestCase {
    pub node: P<Node>,
    pub callback: P<Node>,
}

pub fn is_test_construct(node: P<Node>, constructs: Option<&[&str]>) -> bool {
    let constructs = constructs.unwrap_or(TEST_CONSTRUCTS);
    if !is_call_node(Some(node)) {
        return false;
    }
    let callee = sonar::callee(node);
    constructs.iter().any(|&construct| {
        sonar::is_identifier(callee, &[construct])
            || (is_member_expression(callee)
                && callee.is_some_and(|c| {
                    sonar::is_identifier(sonar::member_object(c), &[construct])
                        && sonar::is_identifier(sonar::member_property(c), &["only", "skip"])
                }))
    })
}

pub fn extract_test_case(node: P<Node>) -> Option<TestCase> {
    if !is_test_case(node) {
        return None;
    }
    let arguments = node.arguments();
    if arguments.len() < 2 {
        return None;
    }
    let callback = sonar::unparen(arguments[1]);
    if sonar::is_function_node(callback) {
        return Some(TestCase { node: sonar::callee(node)?, callback });
    }
    None
}

pub fn is_test_case(node: P<Node>) -> bool {
    is_test_construct(node, Some(TEST_CASE_CONSTRUCTS))
}

pub fn is_describe_case(node: P<Node>) -> bool {
    is_test_construct(node, Some(&["describe", "context"]))
}

pub fn is_lifecycle_hook(node: P<Node>) -> bool {
    is_test_construct(node, Some(LIFECYCLE_HOOK_CONSTRUCTS))
}
