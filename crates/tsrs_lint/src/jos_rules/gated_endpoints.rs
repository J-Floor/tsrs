//! Port of `J-Floor/tsgolint`'s `internal/rules/gated_endpoints/gated_endpoints.go`.
//!
//! Every endpoint a backend file exports must come from an allowed builder.

use rustc_hash::FxHashSet;
use tsrs_ast::{self as ast, Kind, ModifierFlags, Node};
use tsrs_core::P;
use tsrs_core::json::Value;

use super::shared::thin_view_scope::Scope;
use crate::protocol::RuleMessage;
use crate::rule::{Listener, Rule, RuleContext};

pub struct GatedEndpoints {
    scope: Scope,
    backend_files: Vec<String>,
    accepted: FxHashSet<String>,
    description: String,
    skip: bool,
}

impl GatedEndpoints {
    pub fn new(options: &Value) -> Result<Self, String> {
        let Value::Object(map) = options else {
            return Err("gated-endpoints: root is required".into());
        };
        let root = match map.get("root") {
            Some(Value::String(s)) if !s.is_empty() => s.as_str(),
            _ => return Err("gated-endpoints: root is required".into()),
        };
        let backend_files = parse_required_string_array(map.get("backendFiles"))?;
        let allowed_builders = parse_required_string_array(map.get("allowedBuilders"))?;
        let ignore_callees = parse_required_string_array(map.get("ignoreCallees"))?;
        let scope = Scope::new(root)?;

        let mut accepted = FxHashSet::default();
        for name in &allowed_builders {
            accepted.insert(name.clone());
        }
        for name in &ignore_callees {
            accepted.insert(name.clone());
        }
        let description = format!(
            "Export endpoints only from an allowed builder ({}), so every endpoint states who may call it.",
            allowed_builders.join(", ")
        );
        Ok(Self { scope, backend_files, accepted, description, skip: false })
    }

    fn check(&self, context: &mut RuleContext<'_>, value: Option<P<Node>>, report: P<Node>) {
        let Some(call) = value.map(unwrap) else {
            return;
        };
        if call.kind() != Kind::CallExpression {
            return;
        }
        let root = root_name(call.as_call_expression().expression);
        if root.is_none_or(|name| !self.accepted.contains(name)) {
            context.report_node(
                report,
                RuleMessage {
                    id: "useAllowedBuilder".into(),
                    description: self.description.clone(),
                    help: String::new(),
                },
            );
        }
    }
}

fn parse_required_string_array(value: Option<&Value>) -> Result<Vec<String>, String> {
    let Some(Value::Array(items)) = value else {
        return Err(
            "gated-endpoints: backendFiles, allowedBuilders and ignoreCallees are required".into(),
        );
    };
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        let Value::String(s) = item else {
            return Err(
                "gated-endpoints: backendFiles, allowedBuilders and ignoreCallees entries must be strings"
                    .into(),
            );
        };
        out.push(s.clone());
    }
    Ok(out)
}

impl Rule for GatedEndpoints {
    fn initialize(&mut self, context: &mut RuleContext<'_>) {
        self.skip = !self.scope.matches(context.source_file.file_name(), &self.backend_files);
    }

    fn listens_to(&self, listener: Listener) -> bool {
        !self.skip
            && matches!(
                listener,
                Listener::Enter(Kind::VariableStatement | Kind::ExportAssignment)
            )
    }

    fn visit(&mut self, listener: Listener, node: P<Node>, context: &mut RuleContext<'_>) {
        if self.skip {
            return;
        }
        match listener {
            Listener::Enter(Kind::VariableStatement) => {
                if node.parent().is_none_or(|p| p.kind() != Kind::SourceFile)
                    || !ast::has_syntactic_modifier(node, ModifierFlags::Export)
                {
                    return;
                }
                let list = node.as_variable_statement().declaration_list;
                for &declaration in list.as_variable_declaration_list().declarations.nodes() {
                    self.check(
                        context,
                        declaration.as_variable_declaration().initializer(),
                        declaration,
                    );
                }
            }
            Listener::Enter(Kind::ExportAssignment) => {
                let assignment = node.as_export_assignment();
                if assignment.is_export_equals {
                    return;
                }
                let expr = assignment.expression();
                self.check(context, Some(expr), unparen(expr));
            }
            _ => {}
        }
    }
}

fn unparen(mut node: P<Node>) -> P<Node> {
    while node.kind() == Kind::ParenthesizedExpression {
        node = node.as_parenthesized_expression().expression();
    }
    node
}

fn unwrap(mut current: P<Node>) -> P<Node> {
    loop {
        match current.kind() {
            Kind::ParenthesizedExpression => {
                current = current.as_parenthesized_expression().expression();
            }
            Kind::AsExpression => current = current.as_as_expression().expression,
            Kind::SatisfiesExpression => current = current.as_satisfies_expression().expression,
            Kind::NonNullExpression => current = current.as_non_null_expression().expression(),
            Kind::AwaitExpression => current = current.as_await_expression().expression,
            _ => return current,
        }
    }
}

fn root_name(node: P<Node>) -> Option<&'static str> {
    let current = unwrap(node);
    match current.kind() {
        Kind::Identifier => Some(current.text()),
        Kind::CallExpression => root_name(current.as_call_expression().expression),
        Kind::PropertyAccessExpression => {
            root_name(current.as_property_access_expression().expression)
        }
        Kind::ElementAccessExpression => {
            root_name(current.as_element_access_expression().expression)
        }
        _ => None,
    }
}
