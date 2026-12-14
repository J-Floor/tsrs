//! Port of `J-Floor/tsgolint`'s `internal/rules/solid_prefer_for/solid_prefer_for.go`.
//!
//! Enforce using Solid's `<For />` component for mapping an array to JSX elements.
//! The Solid version, which `ESLint` reads from `settings.solid.version`, comes in
//! as the `solidVersion` option.

use tsrs_ast::{Kind, Node};
use tsrs_core::P;
use tsrs_core::json::Value;

use super::shared::solid_shared::{self, SolidVersion};
use crate::protocol::{Fix, Range, RuleMessage};
use crate::rule::{Listener, Rule, RuleContext};

const PREFER_FOR_MESSAGE: &str = "Use Solid's `<For />` component for efficiently rendering lists. Array#map causes DOM elements to be recreated.";
const PREFER_FOR_OR_INDEX_MESSAGE: &str = "Use Solid's `<For />` component or `<Index />` component for rendering lists. Array#map causes DOM elements to be recreated.";
const PREFER_FOR_OR_FOR_UNKEYED_MESSAGE: &str = "Use Solid's `<For />` component, or `<For keyed={false} />` for index-keyed lists, for rendering lists. Array#map causes DOM elements to be recreated.";

pub struct SolidPreferFor {
    solid_version: SolidVersion,
}

impl SolidPreferFor {
    pub fn new(options: &Value) -> Result<Self, String> {
        let obj = match options {
            Value::Null => None,
            Value::Object(map) => Some(map),
            Value::Array(items) => match items.first() {
                None | Some(Value::Null) => None,
                Some(Value::Object(map)) => Some(map),
                Some(_) => return Err("solid-prefer-for: options must be an object".into()),
            },
            _ => return Err("solid-prefer-for: options must be an object".into()),
        };
        let solid_version = SolidVersion::parse(obj.and_then(|map| map.get("solidVersion")))?;
        Ok(Self { solid_version })
    }
}

impl Rule for SolidPreferFor {
    fn listens_to(&self, listener: Listener) -> bool {
        listener == Listener::Enter(Kind::CallExpression)
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, context: &mut RuleContext<'_>) {
        if listener != Listener::Enter(Kind::CallExpression) {
            return;
        }
        let call = node;
        // The ESTree parent of a call in `a?.map()` is a ChainExpression,
        // which spans the whole chain; the call itself is that span here.
        let chained = in_optional_chain(call);
        let Some(container) = solid_shared::es_parent(call) else {
            return;
        };
        if container.kind() != Kind::JsxExpression {
            return;
        }
        if !solid_shared::es_parent(container).is_some_and(solid_shared::is_jsx_element) {
            return;
        }
        // Parentheses around a chain make ESTree wrap it in a ChainExpression,
        // which is not a MemberExpression callee, so there is no map to find.
        let raw_callee = call.as_call_expression().expression;
        if raw_callee.kind() == Kind::ParenthesizedExpression
            && in_optional_chain(solid_shared::unparen(raw_callee))
        {
            return;
        }
        let callee = solid_shared::unparen(raw_callee);
        if !is_member_named(callee, "map") {
            return;
        }
        let args = call.as_call_expression().arguments.nodes();
        if args.len() != 1 {
            return;
        }
        let map_fn = solid_shared::unparen(args[0]);
        if !is_function(map_fn) {
            return;
        }

        if !has_only_plain_param(map_fn) {
            let (message_id, message) = if self.solid_version >= SolidVersion(2) {
                ("preferForOrForUnkeyed", PREFER_FOR_OR_FOR_UNKEYED_MESSAGE)
            } else {
                ("preferForOrIndex", PREFER_FOR_OR_INDEX_MESSAGE)
            };
            context.report_node(
                call,
                RuleMessage {
                    id: message_id.into(),
                    description: message.into(),
                    help: String::new(),
                },
            );
            return;
        }

        // The map fn takes no index, so it cannot be an index-keyed list.
        // The fix wraps the array in <For each={...}>, moving the map
        // callback into the children.
        let file = context.source_file;
        let boundary = if chained {
            solid_shared::range(file, call)
        } else {
            solid_shared::range(file, container)
        };
        let array = solid_shared::range(file, solid_shared::unparen(member_object(callee)));
        let map_range = solid_shared::range(file, map_fn);
        context.report_node_with_fixes(
            call,
            RuleMessage {
                id: "preferFor".into(),
                description: PREFER_FOR_MESSAGE.into(),
                help: String::new(),
            },
            || {
                vec![
                    Fix {
                        range: Range { pos: boundary.pos, end: array.pos },
                        text: "<For each={".into(),
                    },
                    Fix {
                        range: Range { pos: array.end, end: map_range.pos },
                        text: "}>{".into(),
                    },
                    Fix {
                        range: Range { pos: map_range.end, end: boundary.end },
                        text: "}</For>".into(),
                    },
                ]
            },
        );
    }
}

/// Reports whether the call sits in a chain with an optional link (`?.`),
/// the case `ESTree` wraps in a `ChainExpression`.
fn in_optional_chain(mut node: P<Node>) -> bool {
    loop {
        match node.kind() {
            Kind::CallExpression => {
                let call = node.as_call_expression();
                if call.question_dot_token().is_some() {
                    return true;
                }
                node = call.expression;
            }
            Kind::PropertyAccessExpression => {
                let access = node.as_property_access_expression();
                if access.question_dot_token().is_some() {
                    return true;
                }
                node = access.expression;
            }
            Kind::ElementAccessExpression => {
                let access = node.as_element_access_expression();
                if access.question_dot_token().is_some() {
                    return true;
                }
                node = access.expression;
            }
            Kind::NonNullExpression => {
                node = node.as_non_null_expression().expression();
            }
            _ => return false,
        }
    }
}

/// Matches `getPropertyName(callee) === name`: a property access, or an element access
/// whose key is a static string, as in `["map"]`, ``[`map`]`` or `["m" + "ap"]`.
fn is_member_named(node: P<Node>, name: &str) -> bool {
    match node.kind() {
        Kind::PropertyAccessExpression => node.as_property_access_expression().name().text() == name,
        Kind::ElementAccessExpression => {
            solid_shared::static_string(node.as_element_access_expression().argument_expression)
                .is_some_and(|key| key == name)
        }
        _ => false,
    }
}

/// The object of a property or element access.
fn member_object(member: P<Node>) -> P<Node> {
    if member.kind() == Kind::ElementAccessExpression {
        member.as_element_access_expression().expression
    } else {
        member.as_property_access_expression().expression
    }
}

/// Matches `isFunctionNode`: an arrow or a function expression.
fn is_function(node: P<Node>) -> bool {
    matches!(node.kind(), Kind::ArrowFunction | Kind::FunctionExpression)
}

/// Test for a map callback that cannot read an index: one parameter, and not a rest parameter.
fn has_only_plain_param(fn_node: P<Node>) -> bool {
    let params = fn_node.parameters();
    params.len() == 1 && params[0].as_parameter_declaration().dot_dot_dot_token().is_none()
}
