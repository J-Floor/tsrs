//! Port of `J-Floor/tsgolint`'s `internal/rules/no_collect_in_mutation/no_collect_in_mutation.go`.
//!
//! Reports `.collect()` anywhere inside the handler of a Convex mutation builder.

use rustc_hash::FxHashMap;
use tsrs_ast::{Kind, Node};
use tsrs_core::P;
use tsrs_core::json::Value;

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};

const UNBOUNDED_MESSAGE: &str = "Never .collect() an unbounded table in a mutation: transactions have read limits. Read through an index with .take(N) and let a cron or cursor converge (convex/AGENTS.md).";

const MUTATION_BUILDERS: &[&str] = &["mutation", "internalMutation"];
const OTHER_BUILDERS: &[&str] =
    &["query", "internalQuery", "action", "internalAction", "httpAction"];
const DEFAULT_PERMISSION_BUILDER: &str = "can";
const DEFAULT_KIND_BUILDERS: &[&str] = &["gatedInHandler", "publicEndpoint"];
const CHAIN_KINDS: &[(&str, &str)] =
    &[("query", "asQuery"), ("mutation", "asMutation"), ("action", "asAction")];

struct Builders {
    permission: String,
    kinds: Vec<String>,
    kind_of: FxHashMap<String, &'static str>,
}

pub struct NoCollectInMutation {
    builders: Builders,
}

impl NoCollectInMutation {
    pub fn new(options: &Value) -> Result<Self, String> {
        let mut permission = String::new();
        let mut kinds: Option<Vec<String>> = None;
        let mut chain_overrides: FxHashMap<String, String> = FxHashMap::default();
        let mut unknown_kinds: Vec<String> = Vec::new();

        match options {
            Value::Null => {}
            Value::Object(map) => {
                if let Some(raw) = map.get("permissionBuilder") {
                    match raw {
                        Value::Null => {}
                        Value::String(s) => permission.clone_from(s),
                        _ => {
                            return Err(
                                "no-collect-in-mutation: permissionBuilder must be a string".into(),
                            );
                        }
                    }
                }
                if let Some(raw) = map.get("kindBuilders") {
                    match raw {
                        Value::Null => {}
                        Value::Array(items) => {
                            let mut parsed = Vec::with_capacity(items.len());
                            for item in items {
                                let Value::String(s) = item else {
                                    return Err(
                                        "no-collect-in-mutation: kindBuilders entries must be strings"
                                            .into(),
                                    );
                                };
                                parsed.push(s.clone());
                            }
                            kinds = Some(parsed);
                        }
                        _ => {
                            return Err(
                                "no-collect-in-mutation: kindBuilders must be an array".into(),
                            );
                        }
                    }
                }
                if let Some(raw) = map.get("chainMethods") {
                    match raw {
                        Value::Null => {}
                        Value::Object(cmap) => {
                            for (kind, val) in cmap {
                                let Value::String(method) = val else {
                                    return Err(format!(
                                        "no-collect-in-mutation: chainMethods[{kind:?}] must be a string"
                                    ));
                                };
                                if CHAIN_KINDS.iter().any(|(k, _)| *k == kind) {
                                    chain_overrides.insert(kind.to_owned(), method.clone());
                                } else {
                                    unknown_kinds.push(kind.to_owned());
                                }
                            }
                        }
                        _ => {
                            return Err(
                                "no-collect-in-mutation: chainMethods must be an object".into(),
                            );
                        }
                    }
                }
            }
            _ => return Err("no-collect-in-mutation: options must be an object".into()),
        }

        if !unknown_kinds.is_empty() {
            unknown_kinds.sort();
            return Err(format!(
                "no-collect-in-mutation: unknown chainMethods kind {:?}",
                unknown_kinds[0]
            ));
        }

        if permission.is_empty() {
            permission = DEFAULT_PERMISSION_BUILDER.into();
        }
        let kinds = kinds.unwrap_or_else(|| {
            DEFAULT_KIND_BUILDERS.iter().map(|&s| s.to_owned()).collect()
        });

        let mut kind_of: FxHashMap<String, &'static str> = FxHashMap::default();
        for &(kind, default_method) in CHAIN_KINDS {
            let method = match chain_overrides.get(kind) {
                Some(m) if m.is_empty() => {
                    return Err(format!(
                        "no-collect-in-mutation: chainMethods kind {kind:?} has an empty method"
                    ));
                }
                Some(m) => m.clone(),
                None => default_method.to_owned(),
            };
            if kind_of.contains_key(&method) {
                return Err(format!(
                    "no-collect-in-mutation: chainMethods maps {method:?} to two kinds"
                ));
            }
            kind_of.insert(method, kind);
        }

        Ok(Self { builders: Builders { permission, kinds, kind_of } })
    }
}

impl Rule for NoCollectInMutation {
    fn listens_to(&self, listener: Listener) -> bool {
        listener == Listener::Enter(Kind::CallExpression)
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, context: &mut RuleContext<'_>) {
        if listener != Listener::Enter(Kind::CallExpression) {
            return;
        }
        let callee = unparen(node.as_call_expression().expression);
        if callee.kind() != Kind::PropertyAccessExpression {
            return;
        }
        if identifier_text(callee.as_property_access_expression().name()) != Some("collect") {
            return;
        }
        if is_in_mutation_handler(node, &self.builders) {
            context.report_node(
                node,
                RuleMessage {
                    id: "unbounded".into(),
                    description: UNBOUNDED_MESSAGE.into(),
                    help: String::new(),
                },
            );
        }
    }
}

fn unparen(mut node: P<Node>) -> P<Node> {
    while node.kind() == Kind::ParenthesizedExpression {
        node = node.as_parenthesized_expression().expression();
    }
    node
}

fn es_parent(node: P<Node>) -> Option<P<Node>> {
    let mut parent = node.parent();
    while let Some(p) = parent {
        if p.kind() != Kind::ParenthesizedExpression {
            return Some(p);
        }
        parent = p.parent();
    }
    None
}

fn identifier_text(node: P<Node>) -> Option<&'static str> {
    (node.kind() == Kind::Identifier).then(|| node.text())
}

const fn is_function_like(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::ArrowFunction
            | Kind::FunctionExpression
            | Kind::FunctionDeclaration
            | Kind::MethodDeclaration
            | Kind::Constructor
            | Kind::GetAccessor
            | Kind::SetAccessor
    )
}

fn is_can_chain(node: P<Node>, permission: &str) -> bool {
    if node.kind() != Kind::CallExpression {
        return false;
    }
    let callee = unparen(node.as_call_expression().expression);
    if callee.kind() != Kind::PropertyAccessExpression {
        return false;
    }
    let access = callee.as_property_access_expression();
    if identifier_text(access.name()) != Some("the") {
        return false;
    }
    let head = unparen(access.expression);
    if head.kind() != Kind::CallExpression {
        return false;
    }
    identifier_text(unparen(head.as_call_expression().expression)) == Some(permission)
}

fn chain_builder_name(callee: P<Node>, b: &Builders) -> Option<&str> {
    let access = callee.as_property_access_expression();
    let method = identifier_text(access.name())?;
    let &kind = b.kind_of.get(method)?;
    let object = unparen(access.expression);
    if let Some(name) = identifier_text(object)
        && b.kinds.iter().any(|k| k == name)
    {
        return Some(kind);
    }
    if is_can_chain(object, &b.permission) {
        return Some(kind);
    }
    None
}

fn callee_name(call: P<Node>, b: &Builders) -> Option<&str> {
    if call.kind() != Kind::CallExpression {
        return None;
    }
    let callee = unparen(call.as_call_expression().expression);
    if callee.kind() == Kind::Identifier {
        return Some(callee.text());
    }
    if callee.kind() != Kind::PropertyAccessExpression {
        return None;
    }
    chain_builder_name(callee, b)
}

fn first_argument_is(call: P<Node>, node: P<Node>) -> bool {
    if call.kind() != Kind::CallExpression {
        return false;
    }
    call.as_call_expression()
        .arguments
        .nodes()
        .first()
        .is_some_and(|&arg| unparen(arg) == node)
}

fn handler_of(fn_node: P<Node>) -> Option<P<Node>> {
    let property = match fn_node.kind() {
        Kind::MethodDeclaration | Kind::GetAccessor | Kind::SetAccessor => fn_node,
        _ => {
            let candidate = es_parent(fn_node)?;
            if candidate.kind() != Kind::PropertyAssignment
                || unparen(candidate.as_property_assignment().initializer()) != fn_node
            {
                return None;
            }
            candidate
        }
    };
    if property_key_name(property) != Some("handler") {
        return None;
    }
    let object = property.parent()?;
    (object.kind() == Kind::ObjectLiteralExpression).then_some(object)
}

fn property_key_name(member: P<Node>) -> Option<&'static str> {
    let mut name = member.name()?;
    if name.kind() == Kind::ComputedPropertyName {
        name = name.as_computed_property_name().expression;
    }
    match name.kind() {
        Kind::Identifier | Kind::StringLiteral => Some(name.text()),
        _ => None,
    }
}

fn builder_of(fn_node: P<Node>, b: &Builders) -> Option<&str> {
    if let Some(call) = es_parent(fn_node)
        && call.kind() == Kind::CallExpression
        && first_argument_is(call, fn_node)
        && callee_name(call, b) == Some("httpAction")
    {
        return Some("httpAction");
    }
    let options = handler_of(fn_node)?;
    if options.kind() != Kind::ObjectLiteralExpression {
        return None;
    }
    let call = es_parent(options)?;
    if !first_argument_is(call, options) {
        return None;
    }
    callee_name(call, b)
}

fn is_in_mutation_handler(node: P<Node>, b: &Builders) -> bool {
    let mut current = node.parent();
    while let Some(curr) = current {
        if is_function_like(curr.kind())
            && let Some(builder) = builder_of(curr, b)
        {
            if MUTATION_BUILDERS.contains(&builder) {
                return true;
            }
            if OTHER_BUILDERS.contains(&builder) {
                return false;
            }
        }
        current = curr.parent();
    }
    false
}
