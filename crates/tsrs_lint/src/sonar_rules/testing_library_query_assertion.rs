//! Port of `SonarJS` rule `testing-library-query-assertion` (S9027) from
//! `internal/rules/testing_library_query_assertion`.

use tsrs_ast::{self as ast, Kind, Node};
use tsrs_core::{P, jsnum};

use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext, replace_node};
use crate::sonar_rules::shared as sonar;
use crate::sonar_rules::shared::testinglibrary::{self, DirectTestingLibraryBindingOptions};

const PRESENCE_MATCHERS: &[&str] = &["toBeInTheDocument", "toBeTruthy", "toBeDefined"];
const ABSENCE_MATCHERS: &[&str] = &["toBeNull", "toBeFalsy"];

fn build_presence_message() -> RuleMessage {
    RuleMessage {
        id: "presence".into(),
        description:
            "A presence assertion should use a `getBy*` query so a missing element produces Testing Library diagnostics."
                .into(),
        help: String::new(),
    }
}

fn build_absence_message() -> RuleMessage {
    RuleMessage {
        id: "absence".into(),
        description:
            "An absence assertion should use a `queryBy*` so it can observe a missing element."
                .into(),
        help: String::new(),
    }
}

fn is_query_method_name(name: &str) -> bool {
    let rest = name
        .strip_prefix("getAllBy")
        .or_else(|| name.strip_prefix("getBy"))
        .or_else(|| name.strip_prefix("queryAllBy"))
        .or_else(|| name.strip_prefix("queryBy"));
    rest.is_some_and(|r| r.as_bytes().first().is_some_and(u8::is_ascii_uppercase))
}

/// Returns the unparenthesised node, or `None` when it is a parenthesised optional chain
/// (an `ESTree` `ChainExpression`, which is neither a `CallExpression` nor a `MemberExpression`).
fn es_object(node: Option<P<Node>>) -> Option<P<Node>> {
    let node = node?;
    let unparenthesised = sonar::unparen(node);
    if unparenthesised != node && ast::is_optional_chain(unparenthesised) {
        return None;
    }
    Some(unparenthesised)
}

#[derive(Clone, Copy)]
struct Assertion {
    actual: P<Node>,
    presence: bool,
}

fn get_assertion(node: P<Node>) -> Option<Assertion> {
    let callee = sonar::callee(node)?;
    if !sonar::is_member_expression(callee)
        || sonar::is_computed_member(callee)
        || !node.arguments().is_empty()
    {
        return None;
    }
    let prop = sonar::member_property(callee)?;
    if !sonar::is_identifier(Some(prop), &[]) {
        return None;
    }

    let matcher = prop.text();
    let mut object = es_object(callee.expression());
    let mut negated = false;
    if let Some(obj) = object
        && sonar::is_member_expression(obj)
        && !sonar::is_computed_member(obj)
        && sonar::is_identifier(sonar::member_property(obj), &["not"])
    {
        negated = true;
        object = es_object(obj.expression());
    }

    let object = object?;
    if object.kind() != Kind::CallExpression
        || object.expression().is_some_and(|e| e.kind() == Kind::ImportKeyword)
        || object.arguments().len() != 1
        || !sonar::is_identifier(sonar::callee(object), &["expect"])
    {
        return None;
    }

    let actual = object.arguments()[0];
    if actual.kind() == Kind::SpreadElement {
        return None;
    }

    if PRESENCE_MATCHERS.contains(&matcher) {
        return Some(Assertion { actual, presence: !negated });
    }
    if ABSENCE_MATCHERS.contains(&matcher) {
        return Some(Assertion { actual, presence: negated });
    }
    None
}

fn is_non_negative_integer(literal: P<Node>) -> bool {
    let value = jsnum::from_string(literal.text()).0;
    #[expect(clippy::float_cmp, reason = "exact JS integer check on numeric literal")]
    let is_int = value == value.trunc();
    value.is_finite() && is_int && value >= 0.0
}

/// Returns the property identifier of `query.callee` when it is a
/// `getBy*` / `queryBy*` (optionally `All`) dot-notation call.
fn get_query_method(query: P<Node>) -> Option<P<Node>> {
    let callee = es_object(query.expression())?;
    if !sonar::is_dot_notation(callee) {
        return None;
    }
    let name = callee.name()?;
    is_query_method_name(name.text()).then_some(name)
}

fn get_query_call(actual: P<Node>) -> Option<P<Node>> {
    let actual = sonar::unwrap_typescript_expression(actual);
    // An expression ending an optional chain is an ESTree ChainExpression.
    if ast::is_optional_chain(actual) {
        return None;
    }
    if actual.kind() == Kind::CallExpression {
        if actual.expression().is_some_and(|e| e.kind() == Kind::ImportKeyword) {
            return None;
        }
        return Some(actual);
    }
    if !sonar::is_member_expression(actual) {
        return None;
    }
    let object = es_object(actual.expression())?;
    if object.kind() != Kind::CallExpression
        || object.expression().is_some_and(|e| e.kind() == Kind::ImportKeyword)
    {
        return None;
    }

    let query_method = get_query_method(object)?;
    if !query_method.text().contains("AllBy") {
        return None;
    }

    let property = sonar::member_property(actual)?;
    let is_array_index = sonar::is_computed_member(actual)
        && (sonar::is_identifier(Some(property), &[])
            || (property.kind() == Kind::NumericLiteral && is_non_negative_integer(property)));
    let is_length =
        !sonar::is_computed_member(actual) && sonar::is_identifier(Some(property), &["length"]);

    (is_array_index || is_length).then_some(object)
}

fn is_direct_testing_library_screen(ctx: &mut RuleContext<'_>, receiver: P<Node>) -> bool {
    testinglibrary::is_direct_testing_library_binding(
        ctx,
        receiver,
        "screen",
        DirectTestingLibraryBindingOptions {
            allow_namespace_import: false,
            allow_subpath_import: false,
        },
    )
}

fn is_testing_library_wait_for(ctx: &mut RuleContext<'_>, node: P<Node>) -> bool {
    let Some(callee) = sonar::callee(node) else {
        return false;
    };
    let Some(fqn) = sonar::get_fully_qualified_name(ctx, callee) else {
        return false;
    };
    testinglibrary::TESTING_LIBRARY_MODULES.iter().any(|&module| {
        let mut expected = module.replacen('/', ".", 1);
        expected.push_str(".waitFor");
        fqn == expected
    })
}

fn is_in_testing_library_wait_for(ctx: &mut RuleContext<'_>, node: P<Node>) -> bool {
    let mut current = node;
    while let Some(parent) = sonar::estree_parent(current) {
        if matches!(current.kind(), Kind::ArrowFunction | Kind::FunctionExpression)
            && parent.kind() == Kind::CallExpression
            && parent.expression().is_some_and(|e| e.kind() != Kind::ImportKeyword)
            && parent.arguments().iter().any(|&arg| sonar::unparen(arg) == current)
            && is_testing_library_wait_for(ctx, parent)
        {
            return true;
        }
        current = parent;
    }
    false
}

#[derive(Default)]
pub struct TestingLibraryQueryAssertion;

impl Rule for TestingLibraryQueryAssertion {
    fn listens_to(&self, listener: Listener) -> bool {
        matches!(listener, Listener::Enter(Kind::CallExpression))
    }

    fn visit(&mut self, _listener: Listener, node: P<Node>, ctx: &mut RuleContext<'_>) {
        if node.expression().is_some_and(|e| e.kind() == Kind::ImportKeyword) {
            return;
        }

        let Some(assertion) = get_assertion(node) else {
            return;
        };

        let Some(query) = get_query_call(assertion.actual) else {
            return;
        };
        if is_in_testing_library_wait_for(ctx, node) {
            return;
        }

        let Some(query_method) = get_query_method(query) else {
            return;
        };
        let Some(callee) = es_object(query.expression()) else {
            return;
        };
        if !sonar::is_member_expression(callee) {
            return;
        }
        let Some(receiver) = sonar::member_object(callee) else {
            return;
        };
        if receiver.kind() == Kind::SuperKeyword
            || !is_direct_testing_library_screen(ctx, receiver)
        {
            return;
        }

        let name = query_method.text();
        let is_get_query = name.starts_with("get");
        if assertion.presence == is_get_query {
            return;
        }

        let replacement = if let Some(rest) = name.strip_prefix("get") {
            format!("query{rest}")
        } else if let Some(rest) = name.strip_prefix("query") {
            format!("get{rest}")
        } else {
            return;
        };

        let message =
            if assertion.presence { build_presence_message() } else { build_absence_message() };
        let file = ctx.source_file;
        ctx.report_node_with_fixes(query_method, message, || {
            vec![replace_node(file, query_method, replacement)]
        });
    }
}
