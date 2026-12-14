//! Port of `internal/sonar/testing/expect_call_chain.go`.

use tsrs_ast::{Kind, Node};
use tsrs_core::P;

use crate::sonar_rules::shared as sonar;

pub fn unwrap_chain_expression(node: P<Node>) -> P<Node> {
    sonar::unparen(node)
}

pub fn unwrap_chain_expression_opt(node: Option<P<Node>>) -> Option<P<Node>> {
    sonar::unparen_opt(node)
}

#[derive(Clone, Debug)]
pub struct CallChainSegment {
    pub name: String,
    pub node: P<Node>,
}

#[derive(Clone, Debug)]
pub struct CallChain {
    pub segments: Vec<CallChainSegment>,
    pub complete: bool,
}

pub fn collect_call_chain(call: P<Node>) -> CallChain {
    let mut segments = Vec::new();
    let mut current = Some(call);

    while let Some(curr) = current {
        if is_call_node(Some(curr)) {
            current = unwrap_chain_expression_opt(sonar::callee(curr));
            continue;
        }
        if !sonar::is_member_expression(curr) {
            break;
        }
        let property = sonar::member_property(curr);
        if sonar::is_computed_member(curr) || !sonar::is_identifier(property, &[]) {
            return CallChain { segments, complete: false };
        }
        let prop_node = property.expect("checked identifier");
        segments.push(CallChainSegment { name: prop_node.text().to_owned(), node: prop_node });
        current = unwrap_chain_expression_opt(sonar::member_object(curr));
    }

    CallChain { segments, complete: true }
}

pub(crate) fn is_call_node(node: Option<P<Node>>) -> bool {
    let Some(node) = node else {
        return false;
    };
    node.kind() == Kind::CallExpression
        && node.expression().is_some_and(|e| e.kind() != Kind::ImportKeyword)
}

pub(crate) fn is_call_expression(child: Option<P<Node>>) -> bool {
    let Some(child) = child else {
        return false;
    };
    is_call_node(Some(child)) && !sonar::has_chain_expression_parent(child)
}

pub(crate) fn is_member_expression(child: Option<P<Node>>) -> bool {
    let Some(child) = child else {
        return false;
    };
    sonar::is_member_expression(child) && !sonar::has_chain_expression_parent(child)
}

pub(crate) fn get_argument_at_index(node: P<Node>, index: usize) -> Option<P<Node>> {
    let arguments = node.arguments();
    let argument = *arguments.get(index)?;
    if argument.kind() == Kind::SpreadElement {
        return None;
    }
    Some(sonar::unparen(argument))
}

pub(crate) fn part_at<'a>(parts: &[&'a str], index: usize) -> &'a str {
    parts.get(index).copied().unwrap_or("")
}
